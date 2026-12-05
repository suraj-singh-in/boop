//! Speech detection for the transcription gate (T-103): a neural voice detector
//! (Earshot, pure Rust, ~Silero accuracy, any language) on top of the energy check.
//! Loud non-speech (fan, music, keyboard) is no longer sent to the model.

use crate::resample::STT_SAMPLE_RATE_HZ;

/// Earshot frame: 256 samples = 16 ms at 16 kHz.
const FRAME: usize = 256;
const FRAME_MS: u32 = 16;
/// At least this much detected voice before a clip is transcribed.
pub const MIN_VOICE_MS: u32 = 128;

/// A fresh detector reports "voice" for the first ~240 ms of any loud sound while it
/// adapts, so those frames never count. A dictation starts with the key press, before
/// the first word.
const WARM_UP_FRAMES: usize = 16;

/// Milliseconds of 16 kHz audio the voice detector classifies as speech.
pub fn voice_ms(audio_16k: &[f32]) -> u32 {
    let mut detector = earshot::Detector::default();
    let frames = audio_16k
        .as_chunks::<FRAME>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, f)| detector.predict(&f[..]).is_voice() && *i >= WARM_UP_FRAMES)
        .count();
    u32::try_from(frames)
        .unwrap_or(u32::MAX)
        .saturating_mul(FRAME_MS)
}

/// Longest stretch of consecutive voice frames, in ms. Speech comes in runs; false hits
/// on noise are scattered single frames.
pub fn longest_voice_run_ms(audio_16k: &[f32]) -> u32 {
    let mut detector = earshot::Detector::default();
    let (mut best, mut run) = (0_u32, 0_u32);
    for (i, f) in audio_16k.as_chunks::<FRAME>().0.iter().enumerate() {
        if detector.predict(&f[..]).is_voice() && i >= WARM_UP_FRAMES {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best.saturating_mul(FRAME_MS)
}

/// True when a 16 kHz clip is loud enough *and* has a sustained stretch of voice.
pub fn has_speech(audio_16k: &[f32]) -> bool {
    sayai_core::vad::has_speech(audio_16k, STT_SAMPLE_RATE_HZ)
        && longest_voice_run_ms(audio_16k) >= MIN_VOICE_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<f32> {
        let p = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        crate::decode::decode_file(std::path::Path::new(&p)).unwrap()
    }

    fn lcg_noise(n: usize, amp: f32) -> Vec<f32> {
        let mut x: u32 = 12_345;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                ((x >> 16) as f32 / 32_768.0 - 1.0) * amp
            })
            .collect()
    }

    #[test]
    fn measured_on_fixtures() {
        let hello = fixture("hello_en_3s.wav");
        let silence = fixture("silence_2s.wav");
        let noise = lcg_noise(48_000, 0.2);
        let hum: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.04).sin() * 0.4).collect();
        println!(
            "voice ms: hello {} / silence {} / noise {} / hum {}",
            voice_ms(&hello),
            voice_ms(&silence),
            voice_ms(&noise),
            voice_ms(&hum)
        );
        println!(
            "longest run ms: hello {} / noise {} / hum {} / long noise {}",
            longest_voice_run_ms(&hello),
            longest_voice_run_ms(&noise),
            longest_voice_run_ms(&hum),
            longest_voice_run_ms(&lcg_noise(16_000 * 30, 0.2))
        );
        assert!(has_speech(&hello));
        // Quiet speaker (-26 dB) and a long real recording still count.
        let quiet: Vec<f32> = hello.iter().map(|v| v * 0.05).collect();
        assert!(
            has_speech(&quiet),
            "quiet run {}",
            longest_voice_run_ms(&quiet)
        );
        assert!(has_speech(&fixture("sample-speech-1m.mp3")));
        assert!(!has_speech(&silence));
        assert!(!has_speech(&noise), "loud white noise is not speech");
        assert!(!has_speech(&hum), "a steady tone is not speech");
        // A short word right after the key press: 100 ms quiet, then 300 ms of voice.
        let word_start = 16_000 * 72 / 100;
        let mut short = vec![0.0; 1_600];
        short.extend_from_slice(&hello[word_start..word_start + 4_800]);
        assert!(
            has_speech(&short),
            "short word run {}",
            longest_voice_run_ms(&short)
        );
    }
}
