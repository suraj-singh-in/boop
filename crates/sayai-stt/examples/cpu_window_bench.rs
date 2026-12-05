//! CPU speed of Whisper with the full 30 s window vs. a window sized to the clip
//! (`audio_ctx`, see `sayai_stt::tuning`). Prints time and text for each clip.
//!
//!   cargo run --release -p sayai-stt --features whisper --example cpu_window_bench -- \
//!       <model.bin> <clip.wav> [clip.wav ...]

// A hand-run benchmark: failing loudly with a message is the point.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Instant;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

fn to_16k_mono(path: &str) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("read wav");
    let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(&bytes).expect("decode wav");
    let ch = usize::from(channels.max(1));
    let mono: Vec<f32> = samples
        .chunks(ch)
        .map(|f| f.iter().sum::<f32>() / f.len() as f32)
        .collect();
    // Linear resample to 16 kHz (good enough for timing; the app uses rubato).
    let ratio = f64::from(rate) / 16_000.0;
    let n = (mono.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos as usize;
            let frac = (pos - j as f64) as f32;
            let a = mono[j.min(mono.len() - 1)];
            let b = mono[(j + 1).min(mono.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

fn transcribe(ctx: &WhisperContext, audio: &[f32], threads: i32, audio_ctx: Option<i32>) -> String {
    let mut state = ctx.create_state().expect("state");
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some("en"));
    p.set_no_context(true);
    p.set_n_threads(threads);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    if let Some(f) = audio_ctx {
        p.set_audio_ctx(f);
    }
    state.full(p, audio).expect("full");
    let mut text = String::new();
    for seg in state.as_iter() {
        text.push_str(&seg.to_string());
    }
    text.trim().to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (model, clips) = args
        .split_first()
        .expect("usage: <model.bin> <clip.wav>...");
    let mut cp = WhisperContextParameters::default();
    cp.use_gpu(false);
    let ctx = WhisperContext::new_with_params(model, cp).expect("load model");
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = ((logical / 2).max(2) - 1) as i32; // same as the app
    println!("CPU, {threads} threads");
    for clip in clips {
        let audio = to_16k_mono(clip);
        let secs = audio.len() as f64 / 16_000.0;
        let window = sayai_stt::tuning::audio_ctx_for(audio.len(), 16_000);
        // Warm-up once so the first timing isn't paying for page faults.
        let _ = transcribe(&ctx, &audio, threads, None);
        for (label, ac) in [("full window", None), ("sized window", window)] {
            let t = Instant::now();
            let text = transcribe(&ctx, &audio, threads, ac);
            println!(
                "{:>16} {secs:5.1}s {label:>12} ({:>4}) {:>6} ms  {text}",
                std::path::Path::new(clip)
                    .file_name()
                    .unwrap()
                    .to_string_lossy(),
                ac.map_or("1500".into(), |f| f.to_string()),
                t.elapsed().as_millis()
            );
        }
    }
}
