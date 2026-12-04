//! Cold vs warm latency of the local whisper provider (perf-log, T-058).
//!
//!     cargo run -p sayai-stt --features whisper --example stt_bench -- <model.bin> [wav] [runs] [auto|cpu]
//!     scripts\vulkan-env.bat cargo run -p sayai-stt --features vulkan --release --example stt_bench -- …
//!
//! The first run includes model load (and GPU init); later runs reuse the warm model,
//! which is what each dictation costs after the first.

#[cfg(feature = "whisper")]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use sayai_stt::whisper_local::{Backend, WhisperConfig, WhisperLocalProvider, WHISPER_RATE_HZ};
    use sayai_stt::{SpeechProvider, TranscribeRequest};
    use tokio_util::sync::CancellationToken;

    let mut args = std::env::args().skip(1);
    let model = PathBuf::from(
        args.next()
            .ok_or("usage: stt_bench <model.bin> [wav] [runs]")?,
    );
    let wav = args.next().unwrap_or_else(|| {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/hello_en_3s.wav"
        )
        .into()
    });
    let runs: usize = args.next().and_then(|r| r.parse().ok()).unwrap_or(5);
    let backend = match args.next().as_deref() {
        Some("cpu") => Backend::Cpu,
        _ => Backend::Auto,
    };

    let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(&std::fs::read(&wav)?)?;
    let mono: Vec<f32> = samples
        .chunks(usize::from(channels))
        .map(|f| f.iter().sum::<f32>() / f32::from(channels))
        .collect();
    let audio = sayai_audio::resample_to_16k(&mono, rate)?;
    let audio_s = audio.len() as f64 / f64::from(WHISPER_RATE_HZ);

    let p = WhisperLocalProvider::new(WhisperConfig {
        id: "whisper-local".into(),
        model_path: model.clone(),
        backend,
        device: sayai_core::settings::ComputeDevice::Auto,
        threads: None,
        unload_after: Duration::from_secs(600),
    })?;
    let mut times = Vec::new();
    let mut text = String::new();
    for _ in 0..runs.max(2) {
        let req = TranscribeRequest {
            session_id: "bench".into(),
            audio: audio.clone(),
            sample_rate_hz: WHISPER_RATE_HZ,
            language: Some("en".into()),
            prompt: None,
            offset_ms: 0,
        };
        let t = Instant::now();
        let segs = p.transcribe(req, CancellationToken::new()).await?;
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        text = segs
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut warm = times[1..].to_vec();
    warm.sort_by(f64::total_cmp);
    let pct = |q: f64| warm[((warm.len() - 1) as f64 * q).round() as usize];
    println!("model    {}", model.display());
    println!("backend  {:?}", p.loaded_backend());
    println!("audio    {audio_s:.2} s");
    println!("cold     {:.0} ms (load + first run)", times[0]);
    println!(
        "warm     p50 {:.0} ms, p90 {:.0} ms over {} runs (RTF p50 {:.3})",
        pct(0.5),
        pct(0.9),
        warm.len(),
        pct(0.5) / 1000.0 / audio_s
    );
    println!("text     {text}");
    Ok(())
}

#[cfg(not(feature = "whisper"))]
fn main() {
    eprintln!("stt_bench needs --features whisper (or vulkan)");
}
