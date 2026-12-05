//! Local speech-to-text with whisper.cpp (feature `whisper`; ARCHITECTURE §6.1).
//!
//! One worker thread owns the model: it loads lazily on the first request, stays warm
//! between dictations, and unloads after `unload_after` idle to give RAM/VRAM back.
//! Loading tries the GPU first (when built with `vulkan`) and falls back to the CPU.
//! Cancellation sets a flag that whisper.cpp polls through its abort callback.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::hardware::GpuDevice;
use sayai_core::settings::ComputeDevice;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::device::{plan, GpuPlan};
use crate::provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};

/// whisper.cpp only accepts 16 kHz mono f32.
pub const WHISPER_RATE_HZ: u32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// GPU if this build has one and it initialises, else CPU.
    Auto,
    Cpu,
}

#[derive(Debug, Clone)]
pub struct WhisperConfig {
    pub id: String,
    pub model_path: PathBuf,
    pub backend: Backend,
    /// The user's processor choice (`whisper.device`); `Backend::Cpu` overrides it.
    pub device: ComputeDevice,
    /// `None` = physical cores − 1 (estimated), at least 1.
    pub threads: Option<u32>,
    pub unload_after: Duration,
}

/// Physical cores are about half the logical ones on SMT CPUs; leave one free so the
/// UI and audio threads stay responsive.
fn default_threads() -> i32 {
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    ((logical / 2).max(2) - 1) as i32
}

struct Job {
    req: TranscribeRequest,
    abort: Arc<AtomicBool>,
    reply: oneshot::Sender<Result<Vec<TranscriptSegment>, SayAIError>>,
}

pub struct WhisperLocalProvider {
    config: WhisperConfig,
    jobs: Mutex<mpsc::Sender<Job>>,
    /// Which backend the last load ended up on (`"vulkan"`/`"cpu"`), for diagnostics.
    loaded_backend: Arc<Mutex<Option<&'static str>>>,
}

impl WhisperLocalProvider {
    /// Starts the worker thread. The model is not loaded until the first request.
    pub fn new(config: WhisperConfig) -> Result<Self, SayAIError> {
        let (tx, rx) = mpsc::channel::<Job>();
        let loaded_backend = Arc::new(Mutex::new(None));
        let worker_cfg = config.clone();
        let backend_slot = Arc::clone(&loaded_backend);
        std::thread::Builder::new()
            .name("sayai-whisper".into())
            .spawn(move || worker(&worker_cfg, &rx, &backend_slot))
            .map_err(|_| SayAIError::new(ErrorCode::Internal, "cannot start the whisper thread"))?;
        Ok(Self {
            config,
            jobs: Mutex::new(tx),
            loaded_backend,
        })
    }

    pub fn loaded_backend(&self) -> Option<&'static str> {
        *self
            .loaded_backend
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }
}

/// A GPU as whisper.cpp counts them (dedicated and integrated, in ggml's order).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuCandidate {
    pub dedicated: bool,
    pub total_memory: usize,
}

/// Which `gpu_device` index to use: a dedicated GPU beats an integrated one (on hybrid
/// laptops the iGPU is often listed first and is several times slower), then the one
/// with the most memory, then the earliest.
pub fn pick_gpu(candidates: &[GpuCandidate]) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .max_by(|(ia, a), (ib, b)| {
            (a.dedicated, a.total_memory)
                .cmp(&(b.dedicated, b.total_memory))
                .then(ib.cmp(ia))
        })
        .map(|(i, _)| i)
}

/// GPUs as whisper.cpp numbers them, with names for the Settings picker (T-109).
/// The index is the one `gpu_device` takes. It follows ggml's registry order, which can
/// differ from the Windows (DXGI) adapter order, so names come from ggml itself.
pub fn list_gpu_devices() -> Vec<GpuDevice> {
    use whisper_rs::whisper_rs_sys as sys;
    let mut out = Vec::new();
    // SAFETY: read-only queries of ggml's device registry; the description pointer is a
    // NUL-terminated string owned by ggml, copied before returning.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            if dev.is_null() {
                continue;
            }
            let kind = sys::ggml_backend_dev_type(dev);
            if kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU
                && kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU
            {
                continue;
            }
            let desc = sys::ggml_backend_dev_description(dev);
            let name = if desc.is_null() {
                "Graphics card".to_string()
            } else {
                std::ffi::CStr::from_ptr(desc)
                    .to_string_lossy()
                    .into_owned()
            };
            let (mut free, mut total) = (0_usize, 0_usize);
            sys::ggml_backend_dev_memory(dev, &mut free, &mut total);
            out.push(GpuDevice {
                index: out.len() as u32,
                name,
                vram_mb: (total > 0).then_some((total / (1024 * 1024)) as u64),
            });
        }
    }
    out
}

/// whisper.cpp's GPU list from the ggml backend registry.
fn gpu_candidates() -> Vec<GpuCandidate> {
    use whisper_rs::whisper_rs_sys as sys;
    let mut out = Vec::new();
    // SAFETY: read-only queries of ggml's static device registry; handles come from
    // `ggml_backend_dev_get` for indices below `ggml_backend_dev_count`.
    unsafe {
        for i in 0..sys::ggml_backend_dev_count() {
            let dev = sys::ggml_backend_dev_get(i);
            if dev.is_null() {
                continue;
            }
            let kind = sys::ggml_backend_dev_type(dev);
            let dedicated = kind == sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU;
            if !dedicated && kind != sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU {
                continue;
            }
            let (mut free, mut total) = (0_usize, 0_usize);
            sys::ggml_backend_dev_memory(dev, &mut free, &mut total);
            out.push(GpuCandidate {
                dedicated,
                total_memory: total,
            });
        }
    }
    out
}

fn load(cfg: &WhisperConfig) -> Result<(WhisperContext, &'static str), SayAIError> {
    if !cfg.model_path.is_file() {
        return Err(SayAIError::new(
            ErrorCode::ModelFileMissing,
            "the model file is missing; download it again in Models",
        )
        .with_action(sayai_core::error::ErrorAction::InstallModel));
    }
    let path = cfg.model_path.to_string_lossy().into_owned();
    let try_load = |gpu: bool| {
        let mut p = WhisperContextParameters::default();
        p.use_gpu(gpu);
        if gpu {
            let found = gpu_candidates();
            let chosen = match plan(cfg.device, found.len()) {
                GpuPlan::Gpu(Some(i)) => Some(i),
                _ => pick_gpu(&found),
            };
            if let Some(i) = chosen {
                p.gpu_device(i as i32);
            }
        }
        WhisperContext::new_with_params(&path, p)
    };
    let gpu_built = cfg!(feature = "vulkan");
    let gpu_wanted = cfg.backend == Backend::Auto && cfg.device != ComputeDevice::Cpu;
    if gpu_wanted && gpu_built {
        if let Ok(ctx) = try_load(true) {
            return Ok((ctx, "vulkan"));
        }
        // GPU init failed (driver, VRAM): the CPU always works.
    }
    try_load(false).map(|ctx| (ctx, "cpu")).map_err(|e| {
        SayAIError::new(
            ErrorCode::ModelLoadFailed,
            format!("the model could not be loaded ({e}); try another model"),
        )
    })
}

/// Language for whisper.cpp. English-only models (`*.en`) always get `en`: asking them
/// to detect the language costs an extra pass (~300 ms per dictation on the RTX 3050,
/// T-094) and can only answer English anyway. `auto`/none lets multilingual models detect.
pub fn effective_language(requested: Option<&str>, multilingual: bool) -> Option<&str> {
    if !multilingual {
        return Some("en");
    }
    requested.filter(|l| *l != "auto" && !l.is_empty())
}

/// whisper.cpp's abort hook: `data` points at the job's `AtomicBool`.
unsafe extern "C" fn abort_trampoline(data: *mut std::ffi::c_void) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: set from `Arc::as_ptr` of a live `Arc<AtomicBool>` (see `run`).
    unsafe { (*data.cast::<AtomicBool>()).load(Ordering::Relaxed) }
}

fn run(
    ctx: &WhisperContext,
    threads: i32,
    on_cpu: bool,
    job: &Job,
) -> Result<Vec<TranscriptSegment>, SayAIError> {
    let failed = |e: whisper_rs::WhisperError| {
        SayAIError::new(
            ErrorCode::ModelLoadFailed,
            format!("transcription failed: {e}"),
        )
    };
    let mut state = ctx.create_state().map_err(failed)?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let language = effective_language(job.req.language.as_deref(), ctx.is_multilingual());
    params.set_language(language);
    params.set_translate(false);
    params.set_no_context(true);
    params.set_single_segment(false);
    params.set_n_threads(threads);
    // CPU only: on a GPU the full window is already fast, and it is the most accurate.
    if on_cpu {
        if let Some(ctx_frames) =
            crate::tuning::audio_ctx_for(job.req.audio.len(), job.req.sample_rate_hz)
        {
            params.set_audio_ctx(ctx_frames);
        }
    }
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    if let Some(prompt) = job.req.prompt.as_deref() {
        params.set_initial_prompt(prompt);
    }
    // whisper-rs 0.16's `set_abort_callback_safe` double-boxes the closure but its
    // trampoline reads a plain `F`, so the callback reads garbage and aborts at once
    // (whisper_full error -6). Register a plain C callback on the flag instead.
    // SAFETY: `job.abort` is an Arc kept alive by `job` for the whole `state.full` call
    // below; the callback only reads the AtomicBool through a shared pointer.
    unsafe {
        params.set_abort_callback(Some(abort_trampoline));
        params.set_abort_callback_user_data(Arc::as_ptr(&job.abort).cast_mut().cast());
    }

    let result = state.full(params, &job.req.audio);
    if job.abort.load(Ordering::Relaxed) {
        return Err(SayAIError::new(
            ErrorCode::Internal,
            "transcription cancelled",
        ));
    }
    result.map_err(failed)?;

    let mut out = Vec::new();
    for seg in state.as_iter() {
        let text = seg
            .to_str_lossy()
            .map(|t| t.trim().to_string())
            .unwrap_or_default();
        if text.is_empty() {
            continue;
        }
        // whisper timestamps are centiseconds from the chunk start.
        let ms = |cs: i64| job.req.offset_ms + (cs.max(0) as u64) * 10;
        out.push(TranscriptSegment {
            id: format!("{}-{}", job.req.session_id, out.len()),
            session_id: job.req.session_id.clone(),
            sequence: out.len() as u32,
            text,
            start_ms: Some(ms(seg.start_timestamp())),
            end_ms: Some(ms(seg.end_timestamp())),
            speaker_id: None,
            confidence: None,
            is_final: true,
        });
    }
    Ok(out)
}

fn worker(
    cfg: &WhisperConfig,
    rx: &mpsc::Receiver<Job>,
    backend_slot: &Mutex<Option<&'static str>>,
) {
    let threads = cfg
        .threads
        .map_or_else(default_threads, |t| t.max(1) as i32);
    let mut ctx: Option<WhisperContext> = None;
    let mut on_cpu = true;
    loop {
        // While loaded, wake up after the idle period to unload; otherwise just wait.
        let next = if ctx.is_some() {
            rx.recv_timeout(cfg.unload_after)
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        let job = match next {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => {
                ctx = None;
                *backend_slot.lock().unwrap_or_else(|p| p.into_inner()) = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if job.abort.load(Ordering::Relaxed) {
            let _ = job.reply.send(Err(SayAIError::new(
                ErrorCode::Internal,
                "transcription cancelled",
            )));
            continue;
        }
        if ctx.is_none() {
            match load(cfg) {
                Ok((c, backend)) => {
                    on_cpu = backend == "cpu";
                    *backend_slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(backend);
                    ctx = Some(c);
                }
                Err(e) => {
                    let _ = job.reply.send(Err(e));
                    continue;
                }
            }
        }
        let result = match &ctx {
            Some(c) => run(c, threads, on_cpu, &job),
            None => Err(SayAIError::new(ErrorCode::Internal, "model not loaded")),
        };
        // The requester may have gone away (cancelled); nothing to do then.
        let _ = job.reply.send(result);
    }
}

#[async_trait]
impl SpeechProvider for WhisperLocalProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn runtime_backend(&self) -> Option<&'static str> {
        self.loaded_backend()
    }

    fn is_loaded(&self) -> bool {
        self.loaded_backend().is_some()
    }

    fn display_name(&self) -> &str {
        "On this computer (Whisper)"
    }

    fn location(&self) -> ProcessingLocation {
        ProcessingLocation::Local
    }

    fn capabilities(&self) -> SpeechCapabilities {
        SpeechCapabilities {
            streaming: false,
            partial_results: false,
            word_timestamps: false,
            language_detection: true,
            diarization: false,
            offline: true,
            cancellation: true,
        }
    }

    async fn transcribe(
        &self,
        req: TranscribeRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<TranscriptSegment>, SayAIError> {
        if req.audio.is_empty() {
            return Ok(Vec::new());
        }
        if req.sample_rate_hz != WHISPER_RATE_HZ {
            return Err(SayAIError::new(
                ErrorCode::Internal,
                "whisper needs 16 kHz audio; resample before calling",
            ));
        }
        let abort = Arc::new(AtomicBool::new(cancel.is_cancelled()));
        let (reply, answer) = oneshot::channel();
        self.jobs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .send(Job {
                req,
                abort: Arc::clone(&abort),
                reply,
            })
            .map_err(|_| SayAIError::new(ErrorCode::Internal, "the whisper thread stopped"))?;
        tokio::select! {
            r = answer => r.unwrap_or_else(|_| Err(SayAIError::new(ErrorCode::Internal, "the whisper thread stopped"))),
            () = cancel.cancelled() => {
                // whisper.cpp polls this between steps and stops; we don't wait for it.
                abort.store(true, Ordering::Relaxed);
                Err(SayAIError::new(ErrorCode::Internal, "transcription cancelled"))
            }
        }
    }

    /// "Test" for a local model: it exists and loads.
    async fn health_check(&self) -> Result<(), SayAIError> {
        let cfg = self.config.clone();
        tokio::task::spawn_blocking(move || load(&cfg).map(|_| ()))
            .await
            .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
    }
}

#[cfg(test)]
mod whisper_tests {
    use super::*;

    #[test]
    fn english_only_models_never_detect_language() {
        assert_eq!(effective_language(None, false), Some("en"));
        assert_eq!(effective_language(Some("auto"), false), Some("en"));
        assert_eq!(effective_language(Some("hi"), false), Some("en"));
        assert_eq!(effective_language(None, true), None);
        assert_eq!(effective_language(Some("auto"), true), None);
        assert_eq!(effective_language(Some("hi"), true), Some("hi"));
    }

    fn missing() -> WhisperLocalProvider {
        WhisperLocalProvider::new(WhisperConfig {
            id: "whisper-local".into(),
            model_path: std::env::temp_dir().join("sayai-no-such-model.bin"),
            backend: Backend::Cpu,
            device: ComputeDevice::Auto,
            threads: Some(1),
            unload_after: Duration::from_secs(1),
        })
        .unwrap()
    }

    crate::speech_provider_contract!(whisper_contract, missing);

    #[test]
    fn gpu_choice_prefers_dedicated_then_memory() {
        let igpu = GpuCandidate {
            dedicated: false,
            total_memory: 8 << 30, // shared RAM can look large
        };
        let rtx = GpuCandidate {
            dedicated: true,
            total_memory: 4 << 30,
        };
        let big = GpuCandidate {
            dedicated: true,
            total_memory: 12 << 30,
        };
        // This laptop: Radeon iGPU listed first, RTX 3050 second → 1.
        assert_eq!(pick_gpu(&[igpu, rtx]), Some(1));
        assert_eq!(pick_gpu(&[rtx, big]), Some(1));
        assert_eq!(pick_gpu(&[igpu]), Some(0), "an iGPU still beats the CPU");
        assert_eq!(
            pick_gpu(&[rtx, rtx]),
            Some(0),
            "ties keep whisper's default"
        );
        assert_eq!(pick_gpu(&[]), None);
    }

    #[tokio::test]
    async fn missing_model_is_reported_with_install_action() {
        let p = missing();
        let req = crate::contract_tests::silence_request(1.0);
        let e = p
            .transcribe(req, CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::ModelFileMissing);
        assert_eq!(e.action, Some(sayai_core::error::ErrorAction::InstallModel));
    }

    #[tokio::test]
    async fn wrong_sample_rate_is_rejected_before_inference() {
        let p = missing();
        let mut req = crate::contract_tests::silence_request(1.0);
        req.sample_rate_hz = 48_000;
        assert!(p.transcribe(req, CancellationToken::new()).await.is_err());
    }

    /// Real model + real fixture. `SAYAI_TEST_MODEL_DIR` must contain `ggml-tiny.en.bin`
    /// or `ggml-base.en.bin` (`bash scripts/check.sh --whisper`).
    #[tokio::test]
    #[ignore = "needs a model file (SAYAI_TEST_MODEL_DIR)"]
    async fn transcribes_hello_fixture() {
        let dir =
            PathBuf::from(std::env::var("SAYAI_TEST_MODEL_DIR").expect("SAYAI_TEST_MODEL_DIR"));
        let model = ["ggml-tiny.en.bin", "ggml-base.en.bin"]
            .iter()
            .map(|f| dir.join(f))
            .find(|p| p.is_file())
            .expect("no tiny.en/base.en model in SAYAI_TEST_MODEL_DIR");
        let bytes = include_bytes!("../../../tests/fixtures/hello_en_3s.wav");
        let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(bytes).unwrap();
        let mono: Vec<f32> = samples
            .chunks(channels as usize)
            .map(|f| f.iter().sum::<f32>() / f32::from(channels))
            .collect();
        let audio = sayai_audio::resample_to_16k(&mono, rate).unwrap();

        let p = WhisperLocalProvider::new(WhisperConfig {
            id: "whisper-local".into(),
            model_path: model,
            backend: Backend::Auto,
            device: ComputeDevice::Auto,
            threads: None,
            unload_after: Duration::from_secs(60),
        })
        .unwrap();
        let req = TranscribeRequest {
            session_id: "s".into(),
            audio,
            sample_rate_hz: WHISPER_RATE_HZ,
            language: Some("en".into()),
            prompt: None,
            offset_ms: 1_000,
        };
        let started = std::time::Instant::now();
        let segs = p.transcribe(req, CancellationToken::new()).await.unwrap();
        let text: String = segs
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "backend {:?}, {} ms: {text}",
            p.loaded_backend(),
            started.elapsed().as_millis()
        );
        assert!(text.to_lowercase().contains("test"), "{text}");
        assert!(segs[0].start_ms.unwrap() >= 1_000, "offset applied");
    }
}
