//! Hinglish accuracy benchmark (T-171). Runs a Whisper model through the app's own
//! provider and language/prompt mapping over a test set, and scores the output with
//! `sayai_core::asr_score` in Devanagari or Roman script.
//!
//!   cargo run --release -p sayai-stt --features whisper --example hinglish_bench -- \
//!       <model.bin> <test-set dir> [--language hinglish|hi|en|auto] [--script roman|devanagari]
//!       [--limit N] [--cpu] [--show N]
//!
//! The test-set dir holds `manifest.json`: `[{ "file", "reference", "reference_roman" }]`
//! (see docs/HINGLISH_PLAN.md §1). Prints corpus WER, how much of the output came out in
//! each script, speed, and the worst clips.

// A hand-run benchmark: failing loudly with a message is the point.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sayai_core::asr_score::{word_errors, Script, WordErrors};
use sayai_core::settings::ComputeDevice;
use sayai_stt::provider::{speech_prompt, SpeechProvider, TranscribeRequest};
use sayai_stt::whisper_local::{Backend, WhisperConfig, WhisperLocalProvider};
use tokio_util::sync::CancellationToken;

struct Args {
    model: PathBuf,
    dir: PathBuf,
    language: String,
    script: Script,
    limit: usize,
    cpu: bool,
    show: usize,
    /// Replaces the app's initial prompt, to test spelling steering.
    prompt: Option<String>,
}

fn parse_args() -> Args {
    let usage = "usage: <model.bin> <test-set dir> [--language L] [--script roman|devanagari] [--limit N] [--cpu] [--show N] [--prompt TEXT]";
    let mut it = std::env::args().skip(1);
    let model = PathBuf::from(it.next().expect(usage));
    let dir = PathBuf::from(it.next().expect(usage));
    let mut a = Args {
        model,
        dir,
        language: "hinglish".into(),
        script: Script::Roman,
        limit: usize::MAX,
        cpu: false,
        show: 8,
        prompt: None,
    };
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--language" => a.language = it.next().expect(usage),
            "--script" => {
                a.script = match it.next().expect(usage).as_str() {
                    "roman" => Script::Roman,
                    "devanagari" => Script::Devanagari,
                    _ => panic!("{usage}"),
                }
            }
            "--limit" => a.limit = it.next().expect(usage).parse().expect("--limit N"),
            "--show" => a.show = it.next().expect(usage).parse().expect("--show N"),
            "--cpu" => a.cpu = true,
            "--prompt" => a.prompt = Some(it.next().expect(usage)),
            _ => panic!("{usage}"),
        }
    }
    a
}

fn load_16k_mono(path: &Path) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("read wav");
    let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(&bytes).expect("decode wav");
    let ch = usize::from(channels.max(1));
    let mono: Vec<f32> = samples
        .chunks(ch)
        .map(|f| f.iter().sum::<f32>() / f.len() as f32)
        .collect();
    sayai_audio::resample_to_16k(&mono, rate).expect("resample")
}

/// Share of letters in Devanagari vs Latin, to see whether a model flips scripts.
fn script_mix(text: &str) -> (usize, usize) {
    text.chars().fold((0, 0), |(dev, lat), c| {
        if ('\u{0900}'..='\u{097F}').contains(&c) {
            (dev + 1, lat)
        } else if c.is_ascii_alphabetic() {
            (dev, lat + 1)
        } else {
            (dev, lat)
        }
    })
}

#[tokio::main]
async fn main() {
    let a = parse_args();
    let manifest: Vec<serde_json::Value> = serde_json::from_slice(
        &std::fs::read(a.dir.join("manifest.json")).expect("read manifest.json"),
    )
    .expect("parse manifest.json");
    let ref_key = match a.script {
        Script::Roman | Script::RomanLoose => "reference_roman",
        Script::Devanagari => "reference",
    };

    let provider = WhisperLocalProvider::new(WhisperConfig {
        id: "bench".into(),
        model_path: a.model.clone(),
        backend: if a.cpu { Backend::Cpu } else { Backend::Auto },
        device: ComputeDevice::Auto,
        threads: None,
        unload_after: Duration::from_secs(600),
    })
    .expect("start whisper");
    let (language, app_prompt) = speech_prompt(Some(&a.language), &[]);
    let prompt = a.prompt.clone().or(app_prompt);

    let mut total = WordErrors::default();
    let mut loose = WordErrors::default();
    let (mut dev, mut lat) = (0usize, 0usize);
    let (mut audio_secs, mut busy) = (0f64, Duration::ZERO);
    let mut rows: Vec<(f64, String, String, String)> = Vec::new();
    for clip in manifest.iter().take(a.limit) {
        let file = clip["file"].as_str().expect("file");
        let reference = clip[ref_key]
            .as_str()
            .unwrap_or_else(|| panic!("{file}: no {ref_key} in manifest"));
        let audio = load_16k_mono(&a.dir.join(file));
        audio_secs += audio.len() as f64 / 16_000.0;
        let req = TranscribeRequest {
            session_id: "bench".into(),
            audio,
            sample_rate_hz: 16_000,
            language: language.clone(),
            prompt: prompt.clone(),
            offset_ms: 0,
        };
        let started = Instant::now();
        let segs = provider
            .transcribe(req, CancellationToken::new())
            .await
            .expect("transcribe");
        // The first clip pays for loading the model; keep it out of the speed figure.
        if !rows.is_empty() {
            busy += started.elapsed();
        }
        let text = segs
            .iter()
            .map(|s| s.text.trim())
            .collect::<Vec<_>>()
            .join(" ");
        let (d, l) = script_mix(&text);
        dev += d;
        lat += l;
        let score = word_errors(reference, &text, a.script);
        total = total.add(score);
        if a.script == Script::Roman {
            loose = loose.add(word_errors(reference, &text, Script::RomanLoose));
        }
        rows.push((score.rate(), file.to_string(), reference.to_string(), text));
    }

    let first = rows.first().map_or(0.0, |_| {
        manifest[0]["file"].as_str().map_or(0.0, |f| {
            load_16k_mono(&a.dir.join(f)).len() as f64 / 16_000.0
        })
    });
    let timed_audio = (audio_secs - first).max(0.001);
    println!(
        "model {} | language {} | script {:?} | backend {:?}",
        a.model.file_name().unwrap().to_string_lossy(),
        a.language,
        a.script,
        provider.loaded_backend()
    );
    println!(
        "clips {} | audio {:.1} min | WER {:.1}% ({} errors / {} words)",
        rows.len(),
        audio_secs / 60.0,
        total.rate() * 100.0,
        total.errors,
        total.reference_words
    );
    if a.script == Script::Roman {
        println!(
            "loose WER {:.1}% (romanisation styles forgiven: ham = hum, karen = karein)",
            loose.rate() * 100.0
        );
    }
    let letters = (dev + lat).max(1) as f64;
    println!(
        "output script: {:.0}% Devanagari, {:.0}% Latin | speed {:.2}x real time ({:.0} ms per s of audio)",
        dev as f64 / letters * 100.0,
        lat as f64 / letters * 100.0,
        timed_audio / busy.as_secs_f64().max(0.001),
        busy.as_secs_f64() * 1000.0 / timed_audio
    );
    rows.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (rate, file, reference, text) in rows.iter().take(a.show) {
        println!(
            "\n{file}  WER {:.0}%\n  ref: {reference}\n  got: {text}",
            rate * 100.0
        );
    }
}
