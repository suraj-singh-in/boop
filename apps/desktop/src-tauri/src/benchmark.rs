//! Model speed test (T-074): transcribe a fixed 10 s English clip with an installed
//! model and store its real-time factor (MODEL_STRATEGY §5). Results show on the Models
//! page and feed the recommendations.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::models_api::{InstalledBenchmark, InstalledModelStatus};
use sayai_store::repo::models::{self, BenchmarkRow};
use sayai_stt::{SpeechProvider, TranscribeRequest};
use tauri::{State, Wry};
use tokio_util::sync::CancellationToken;

use crate::app_db::Db;
use crate::model_manager::ModelManager;
use crate::session::coordinator::Coordinator;
use crate::session::wiring::AppProviders;

/// The benchmark clip, shipped inside the app (MODEL_STRATEGY §5: same audio everywhere).
const BENCH_WAV: &[u8] = include_bytes!("../../../../tests/fixtures/bench_en_10s.wav");

/// The clip as 16 kHz mono samples.
pub fn bench_audio() -> Result<Vec<f32>, SayAIError> {
    let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(BENCH_WAV)?;
    let ch = usize::from(channels.max(1));
    let mono: Vec<f32> = samples
        .chunks(ch)
        .map(|f| f.iter().sum::<f32>() / f.len() as f32)
        .collect();
    sayai_audio::resample_to_16k(&mono, rate)
}

/// Timings of one benchmark: the first run includes loading the model (when it was not
/// loaded yet); the second is the warm cost every dictation pays.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    pub audio_ms: u64,
    pub load_ms: u64,
    pub process_ms: u64,
    pub backend: String,
}

impl Measured {
    pub fn rtf(&self) -> f64 {
        if self.audio_ms == 0 {
            return f64::INFINITY;
        }
        self.process_ms as f64 / self.audio_ms as f64
    }
}

fn request(audio: &[f32]) -> TranscribeRequest {
    TranscribeRequest {
        session_id: "benchmark".into(),
        audio: audio.to_vec(),
        sample_rate_hz: sayai_audio::STT_SAMPLE_RATE_HZ,
        language: Some("en".into()),
        prompt: None,
        offset_ms: 0,
    }
}

/// Runs the clip twice and reports load and warm processing time.
pub async fn measure(provider: &dyn SpeechProvider, audio: &[f32]) -> Result<Measured, SayAIError> {
    let audio_ms = (audio.len() as u64 * 1000) / u64::from(sayai_audio::STT_SAMPLE_RATE_HZ);
    let t0 = Instant::now();
    provider
        .transcribe(request(audio), CancellationToken::new())
        .await?;
    let first_ms = t0.elapsed().as_millis() as u64;
    let t1 = Instant::now();
    provider
        .transcribe(request(audio), CancellationToken::new())
        .await?;
    let process_ms = t1.elapsed().as_millis() as u64;
    Ok(Measured {
        audio_ms,
        load_ms: first_ms.saturating_sub(process_ms),
        process_ms,
        backend: provider.runtime_backend().unwrap_or("cpu").to_string(),
    })
}

fn installed_path(models: &ModelManager, artifact_id: &str) -> Result<(PathBuf, bool), SayAIError> {
    let m = models
        .list()?
        .into_iter()
        .find(|m| m.artifact_id == artifact_id)
        .ok_or_else(|| {
            SayAIError::new(ErrorCode::ModelNotInstalled, "That model is not installed.")
        })?;
    if m.status != InstalledModelStatus::Installed {
        return Err(SayAIError::new(
            ErrorCode::ModelFileMissing,
            "The model file is missing. Download it again first.",
        ));
    }
    Ok((PathBuf::from(m.file_path), m.is_active))
}

/// Saves a measurement and returns it as the Models page shows it.
pub fn store(
    conn: &sayai_store::Connection,
    artifact_id: &str,
    m: &Measured,
) -> Result<InstalledBenchmark, SayAIError> {
    let to_i64 = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
    models::insert_benchmark(
        conn,
        &BenchmarkRow {
            id: uuid::Uuid::new_v4().to_string(),
            artifact_id: artifact_id.to_string(),
            backend: m.backend.clone(),
            audio_ms: to_i64(m.audio_ms),
            load_ms: to_i64(m.load_ms),
            process_ms: to_i64(m.process_ms),
            rtf: m.rtf(),
            peak_rss_bytes: None,
            measured_at: String::new(),
        },
    )?;
    let b = models::latest_benchmark(conn, artifact_id)?
        .ok_or_else(|| SayAIError::new(ErrorCode::DbError, "benchmark was not saved"))?;
    Ok(InstalledBenchmark {
        rtf: b.rtf,
        backend: b.backend,
        load_ms: u64::try_from(b.load_ms).unwrap_or(0),
        measured_at: b.measured_at,
    })
}

/// Measures an installed model's speed on this computer. Refused while dictating.
#[tauri::command]
pub async fn run_benchmark(
    models: State<'_, Arc<ModelManager>>,
    providers: State<'_, Arc<AppProviders<Wry>>>,
    coordinator: State<'_, Arc<Coordinator>>,
    db: State<'_, Db>,
    artifact_id: String,
) -> Result<InstalledBenchmark, SayAIError> {
    if coordinator.is_busy() {
        return Err(SayAIError::new(
            ErrorCode::CaptureAlreadyActive,
            "Finish the current dictation before testing speed.",
        ));
    }
    let (path, is_active) = installed_path(&models, &artifact_id)?;
    let audio = tauri::async_runtime::spawn_blocking(bench_audio)
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))??;
    let provider = providers.local_provider(path)?;
    let measured = measure(provider.as_ref(), &audio).await;
    drop(provider);
    if !is_active {
        // The test loaded another model; load the one in use again so the next
        // dictation stays fast.
        let p = Arc::clone(&providers);
        tauri::async_runtime::spawn(async move { p.warm_up().await });
    }
    let measured = measured?;
    let conn = db.lock().unwrap_or_else(|p| p.into_inner());
    store(&conn, &artifact_id, &measured)
}

#[cfg(test)]
mod benchmark_tests {
    use super::*;
    use sayai_stt::MockSttProvider;

    #[test]
    fn bench_clip_is_ten_odd_seconds_of_16k_mono() {
        let audio = bench_audio().unwrap();
        let secs = audio.len() as f64 / 16_000.0;
        assert!((8.0..=13.0).contains(&secs), "clip is {secs:.2} s");
        assert!(audio.iter().any(|s| s.abs() > 0.01), "clip has sound");
    }

    #[tokio::test]
    async fn measure_reports_audio_length_and_a_backend() {
        let audio = vec![0.0_f32; 16_000 * 2];
        let m = measure(&MockSttProvider::new("hi"), &audio).await.unwrap();
        assert_eq!(m.audio_ms, 2_000);
        assert_eq!(m.backend, "cpu");
        assert!(m.rtf() < 1.0);
    }

    #[test]
    fn rtf_of_empty_audio_is_infinite() {
        let m = Measured {
            audio_ms: 0,
            load_ms: 0,
            process_ms: 5,
            backend: "cpu".into(),
        };
        assert!(m.rtf().is_infinite());
    }

    #[test]
    fn store_saves_and_returns_the_latest_measurement() {
        let mut c = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut c, sayai_store::migrate::MIGRATIONS).unwrap();
        models::insert(
            &c,
            &models::InstalledModelRow {
                artifact_id: "base-en".into(),
                catalogue_version: "t".into(),
                runtime_id: "whisper".into(),
                file_path: "D:/m/base.bin".into(),
                size_bytes: 1,
                sha256: "x".into(),
                status: "installed".into(),
                installed_at: "2026-12-04T00:00:00Z".into(),
                last_verified_at: None,
            },
        )
        .unwrap();
        let m = Measured {
            audio_ms: 10_000,
            load_ms: 900,
            process_ms: 810,
            backend: "vulkan".into(),
        };
        let b = store(&c, "base-en", &m).unwrap();
        assert!((b.rtf - 0.081).abs() < 1e-9);
        assert_eq!(b.backend, "vulkan");
        assert_eq!(b.load_ms, 900);
        assert!(!b.measured_at.is_empty());
    }
}
