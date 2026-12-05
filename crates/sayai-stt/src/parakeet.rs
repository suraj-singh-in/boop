//! Parakeet TDT (NVIDIA, CC-BY-4.0) on the CPU through sherpa-onnx (T-108, ADR-019).
//!
//! ~4× faster than Whisper base on CPU with better accuracy, punctuated output; English and
//! 24 other European languages (no Hindi — the recommender keeps Hindi on Whisper).
//! The model loads on first use (8–10 s, so the app warms it up at start) and is released
//! after `unload_after` without use.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use sayai_core::domain::{ProcessingLocation, TranscriptSegment};
use sayai_core::error::{ErrorCode, SayAIError};
use sherpa_rs::transducer::{TransducerConfig, TransducerRecognizer};
use tokio_util::sync::CancellationToken;

use crate::provider::{SpeechCapabilities, SpeechProvider, TranscribeRequest};

/// Files that make up a Parakeet model folder.
pub const MODEL_FILES: [&str; 4] = [
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
];

/// Languages Parakeet v3 understands (ISO 639-1).
pub const LANGUAGES: [&str; 25] = [
    "bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt",
    "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk",
];

#[derive(Debug, Clone)]
pub struct ParakeetConfig {
    pub id: String,
    /// Folder holding [`MODEL_FILES`].
    pub model_dir: PathBuf,
    /// `None` = physical cores − 1 (at least 1), capped at 8 (no gain beyond, measured).
    pub threads: Option<u32>,
    pub unload_after: Duration,
}

struct Loaded {
    recognizer: TransducerRecognizer,
    last_used: Instant,
}

pub struct ParakeetProvider {
    config: ParakeetConfig,
    state: Arc<Mutex<Option<Loaded>>>,
}

fn missing(dir: &Path) -> SayAIError {
    SayAIError::new(
        ErrorCode::ModelFileMissing,
        format!("the Parakeet model files are missing in {}", dir.display()),
    )
}

/// Every model file is present.
pub fn model_present(dir: &Path) -> bool {
    MODEL_FILES.iter().all(|f| dir.join(f).is_file())
}

fn threads(cfg: &ParakeetConfig) -> i32 {
    let n = cfg.threads.unwrap_or_else(|| {
        let logical = std::thread::available_parallelism().map_or(4, |n| n.get() as u32);
        (logical / 2).saturating_sub(1).max(1)
    });
    i32::try_from(n.clamp(1, 8)).unwrap_or(4)
}

fn load(cfg: &ParakeetConfig) -> Result<TransducerRecognizer, SayAIError> {
    if !model_present(&cfg.model_dir) {
        return Err(missing(&cfg.model_dir));
    }
    let file = |name: &str| cfg.model_dir.join(name).to_string_lossy().into_owned();
    TransducerRecognizer::new(TransducerConfig {
        encoder: file("encoder.int8.onnx"),
        decoder: file("decoder.int8.onnx"),
        joiner: file("joiner.int8.onnx"),
        tokens: file("tokens.txt"),
        num_threads: threads(cfg),
        sample_rate: 16_000,
        feature_dim: 80,
        decoding_method: "greedy_search".into(),
        model_type: "nemo_transducer".into(),
        ..Default::default()
    })
    .map_err(|e| {
        SayAIError::new(
            ErrorCode::ModelLoadFailed,
            format!("cannot load Parakeet: {e}"),
        )
    })
}

impl ParakeetProvider {
    pub fn new(config: ParakeetConfig) -> Result<Self, SayAIError> {
        if !model_present(&config.model_dir) {
            return Err(missing(&config.model_dir));
        }
        let state: Arc<Mutex<Option<Loaded>>> = Arc::new(Mutex::new(None));
        // Unloader: frees ~1 GB of RAM after the idle period.
        let weak = Arc::downgrade(&state);
        let idle = config.unload_after;
        let _ = std::thread::Builder::new()
            .name("sayai-parakeet-idle".into())
            .spawn(move || loop {
                std::thread::sleep(
                    idle.min(Duration::from_secs(30))
                        .max(Duration::from_secs(1)),
                );
                let Some(state) = weak.upgrade() else { return };
                let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
                if guard
                    .as_ref()
                    .is_some_and(|l| l.last_used.elapsed() >= idle)
                {
                    *guard = None;
                }
            });
        Ok(Self { config, state })
    }

    /// Loads the model now (start-up warm-up), so the first dictation is fast.
    pub fn warm_up(&self) -> Result<(), SayAIError> {
        let mut guard = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            *guard = Some(Loaded {
                recognizer: load(&self.config)?,
                last_used: Instant::now(),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl SpeechProvider for ParakeetProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn runtime_backend(&self) -> Option<&'static str> {
        Some("cpu")
    }

    /// Never blocks: the engine lock is held for seconds while loading or decoding,
    /// and this runs on the hotkey thread. Busy counts as loaded (nothing to warm).
    fn is_loaded(&self) -> bool {
        match self.state.try_lock() {
            Ok(g) => g.is_some(),
            Err(std::sync::TryLockError::WouldBlock) => true,
            Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner().is_some(),
        }
    }

    fn display_name(&self) -> &str {
        "On this computer (Parakeet)"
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
        let (state, cfg) = (Arc::clone(&self.state), self.config.clone());
        let rate = req.sample_rate_hz;
        let duration_ms = req.audio.len() as u64 * 1000 / u64::from(rate.max(1));
        let (offset_ms, session) = (req.offset_ms, req.session_id.clone());
        let audio = req.audio;
        let work = tokio::task::spawn_blocking(move || {
            let mut guard = state.lock().unwrap_or_else(|p| p.into_inner());
            if guard.is_none() {
                *guard = Some(Loaded {
                    recognizer: load(&cfg)?,
                    last_used: Instant::now(),
                });
            }
            let loaded = guard
                .as_mut()
                .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "model not loaded"))?;
            let text = loaded.recognizer.transcribe(rate, &audio);
            loaded.last_used = Instant::now();
            Ok::<_, SayAIError>(text)
        });
        // The decode can't be interrupted; a cancel just stops waiting for it.
        let text = tokio::select! {
            r = work => r.map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??,
            () = cancel.cancelled() => {
                return Err(SayAIError::new(ErrorCode::Internal, "transcription cancelled"));
            }
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![TranscriptSegment {
            id: format!("{session}-0"),
            session_id: session,
            sequence: 0,
            text,
            start_ms: Some(offset_ms),
            end_ms: Some(offset_ms + duration_ms),
            speaker_id: None,
            confidence: None,
            is_final: true,
        }])
    }

    /// "Test" for a local model: the files exist and load.
    async fn health_check(&self) -> Result<(), SayAIError> {
        let cfg = self.config.clone();
        tokio::task::spawn_blocking(move || load(&cfg).map(|_| ()))
            .await
            .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_model_is_a_clear_error() {
        let cfg = ParakeetConfig {
            id: "parakeet".into(),
            model_dir: std::env::temp_dir().join("sayai-no-parakeet"),
            threads: None,
            unload_after: Duration::from_secs(60),
        };
        let err = ParakeetProvider::new(cfg).err().unwrap();
        assert_eq!(err.code, ErrorCode::ModelFileMissing);
        assert!(LANGUAGES.contains(&"en") && !LANGUAGES.contains(&"hi"));
    }

    /// Real model check: set SAYAI_PARAKEET_DIR to an extracted model folder.
    #[tokio::test]
    #[ignore = "needs SAYAI_PARAKEET_DIR"]
    async fn transcribes_the_hello_fixture() {
        let dir = PathBuf::from(std::env::var("SAYAI_PARAKEET_DIR").unwrap());
        let p = ParakeetProvider::new(ParakeetConfig {
            id: "parakeet".into(),
            model_dir: dir,
            threads: None,
            unload_after: Duration::from_secs(60),
        })
        .unwrap();
        let wav = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/hello_en_3s.wav"
        );
        let (rate, ch, s) =
            sayai_core::wav::decode_wav_pcm16(&std::fs::read(wav).unwrap()).unwrap();
        let mono: Vec<f32> = s
            .chunks(usize::from(ch))
            .map(|f| f.iter().sum::<f32>() / f.len() as f32)
            .collect();
        let req = TranscribeRequest {
            session_id: "s".into(),
            audio: mono,
            sample_rate_hz: rate,
            language: None,
            prompt: None,
            offset_ms: 0,
        };
        let segs = p.transcribe(req, CancellationToken::new()).await.unwrap();
        let text = segs[0].text.to_lowercase();
        assert!(text.contains("hello") && text.contains("test"), "{text}");
    }
}
