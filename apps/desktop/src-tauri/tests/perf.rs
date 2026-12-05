//! Performance measurement (T-094, TEST_PLAN §5): key release → text inserted, through
//! the real coordinator and the real local Whisper model, 20 dictations of a recorded
//! clip. Needs the whisper build and a model file:
//!
//!   set SAYAI_PERF_MODEL=D:\SayAI\models\whisper\ggml-base.en.bin
//!   scripts\vulkan-env.bat cargo test -p sayai-desktop --features vulkan --release --test perf -- --ignored --nocapture
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code
#![cfg(feature = "whisper")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sayai_core::domain::CaptureStatus;
use sayai_core::events::{AudioLevel, CaptureState, InsertionResultEvent, TranscriptCompleted};
use sayai_core::settings::HotkeyMode;
use sayai_core::trigger::TriggerSignal;
use sayai_desktop_lib::policy::PolicyGate;
use sayai_desktop_lib::session::coordinator::{
    Coordinator, CoordinatorDeps, EventSink, FixedProvider, SourceFactory,
};
use sayai_platform::insertion::MockInserter;
use sayai_stt::whisper_local::{Backend, WhisperConfig, WhisperLocalProvider};
use sayai_stt::SpeechProvider;

/// Records when the insertion result arrives.
#[derive(Default)]
struct Clock(Mutex<Option<Instant>>);

impl EventSink for Clock {
    fn capture_state(&self, _: &CaptureState) {}
    fn audio_level(&self, _: &AudioLevel) {}
    fn insertion_result(&self, _: &InsertionResultEvent) {
        *self.0.lock().unwrap() = Some(Instant::now());
    }
    fn transcript_completed(&self, _: &TranscriptCompleted) {}
}

fn percentile(sorted: &[u128], p: f64) -> u128 {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i]
}

#[test]
#[ignore = "needs SAYAI_PERF_MODEL and the whisper build"]
fn perf_release_to_insert_p50_p90() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("perf=debug"))
        .with_writer(std::io::stderr)
        .try_init();
    let model = PathBuf::from(std::env::var("SAYAI_PERF_MODEL").expect("set SAYAI_PERF_MODEL"));
    let wav = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/hello_en_3s.wav"
    );
    let source_audio = sayai_audio::MockAudioSource::from_wav(std::path::Path::new(wav)).unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let provider: Arc<dyn SpeechProvider> = Arc::new(
        WhisperLocalProvider::new(WhisperConfig {
            id: "whisper-local".into(),
            model_path: model,
            backend: Backend::Auto,
            threads: None,
            unload_after: Duration::from_secs(600),
        })
        .unwrap(),
    );
    // Same provider, same clip, called directly: separates model time from app time.
    {
        let bytes = std::fs::read(wav).unwrap();
        let (rate, ch, samples) = sayai_core::wav::decode_wav_pcm16(&bytes).unwrap();
        let mono: Vec<f32> = samples
            .chunks(usize::from(ch))
            .map(|f| f.iter().sum::<f32>() / f32::from(ch))
            .collect();
        let audio = sayai_audio::resample_to_16k(&mono, rate).unwrap();
        for i in 0..6 {
            if i >= 3 {
                std::thread::sleep(Duration::from_secs(3));
            }
            let t = Instant::now();
            rt.block_on(provider.transcribe(
                sayai_stt::TranscribeRequest {
                    session_id: format!("direct-{i}"),
                    audio: audio.clone(),
                    sample_rate_hz: 16_000,
                    language: Some("en".into()),
                    prompt: None,
                    offset_ms: 0,
                },
                tokio_util::sync::CancellationToken::new(),
            ))
            .unwrap();
            println!(
                "direct transcribe {i}: {} ms ({} samples)",
                t.elapsed().as_millis(),
                audio.len()
            );
        }
    }
    let clock = Arc::new(Clock::default());
    let source: SourceFactory = Arc::new(move || {
        Box::new(source_audio.clone().realtime(true)) as Box<dyn sayai_audio::AudioSource>
    });
    let c = Coordinator::new(CoordinatorDeps {
        source,
        providers: Arc::new(FixedProvider(provider)),
        inserter: Arc::new(Mutex::new(MockInserter::default())),
        events: clock.clone(),
        runtime: rt.handle().clone(),
        policy: Arc::new(PolicyGate::new(true)),
        history: None,
        polisher: None,
        commander: None,
        control: None,
    });
    let mut times = Vec::new();
    for run in 0..21 {
        *clock.0.lock().unwrap() = None;
        c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Pressed);
        // Hold for the length of the clip.
        std::thread::sleep(Duration::from_millis(3_200));
        let released = Instant::now();
        tracing::debug!(target: "perf", "released");
        c.handle_trigger(HotkeyMode::Hold, TriggerSignal::Released);
        let deadline = Instant::now() + Duration::from_secs(30);
        while clock.0.lock().unwrap().is_none() {
            assert!(Instant::now() < deadline, "no insertion in run {run}");
            std::thread::sleep(Duration::from_millis(2));
        }
        let done = clock.0.lock().unwrap().unwrap();
        while c.status() != CaptureStatus::Completed {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Run 0 includes loading the model; report it separately.
        let ms = done.duration_since(released).as_millis();
        if run == 0 {
            println!("first dictation (includes model load): {ms} ms");
        } else {
            times.push(ms);
        }
    }
    times.sort_unstable();
    println!(
        "release→insert over {} warm runs: p50 {} ms, p90 {} ms, max {} ms",
        times.len(),
        percentile(&times, 0.5),
        percentile(&times, 0.9),
        times[times.len() - 1]
    );
    assert!(percentile(&times, 0.9) < 2_000, "p90 must stay under 2 s");
}
