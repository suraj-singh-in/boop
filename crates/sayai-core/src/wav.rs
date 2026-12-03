//! Minimal 16-bit PCM WAV encoder (mono) and reader (tests and fixtures).

use crate::error::{ErrorCode, SayAIError};

const HEADER_LEN: usize = 44;

/// 16-bit PCM mono WAV. Samples are clamped to [-1, 1]; NaN becomes 0.
///
/// The data chunk size is a u32; at 16 kHz that allows ~74 hours, far beyond
/// our 120 s limit. If it were ever exceeded the input is truncated (saturated)
/// to the largest whole number of samples that fits, never panicking.
pub fn encode_wav_mono16(samples: &[f32], sample_rate_hz: u32) -> Vec<u8> {
    // Keep riff size (36 + data_len) within u32 as well.
    let max_samples = ((u32::MAX - 36) / 2) as usize;
    let samples = &samples[..samples.len().min(max_samples)];
    let data_len = (samples.len() * 2) as u32;

    let mut out = Vec::with_capacity(HEADER_LEN + 2 * samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.saturating_mul(2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let s = if s.is_nan() { 0.0 } else { s.clamp(-1.0, 1.0) };
        let v = (s * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn bad(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::AudioStreamFailed, msg)
}

fn u16_at(b: &[u8], off: usize) -> Option<u16> {
    let s = b.get(off..off.checked_add(2)?)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    let s = b.get(off..off.checked_add(4)?)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Minimal reader for tests and fixtures: returns (sample_rate_hz, channels, samples as f32) for
/// PCM 16-bit WAVs; walks chunks (skips LIST/JUNK etc.); errors on anything else.
pub fn decode_wav_pcm16(bytes: &[u8]) -> Result<(u32, u16, Vec<f32>), SayAIError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(bad("not a RIFF/WAVE file"));
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(bytes, pos + 4).ok_or_else(|| bad("truncated chunk"))? as usize;
        let body = pos + 8;
        let end = body
            .checked_add(size)
            .filter(|&e| e <= bytes.len())
            .ok_or_else(|| bad("chunk size exceeds file"))?;
        if id == b"fmt " {
            if size < 16 {
                return Err(bad("fmt chunk too small"));
            }
            let format = u16_at(bytes, body).ok_or_else(|| bad("truncated fmt"))?;
            let channels = u16_at(bytes, body + 2).ok_or_else(|| bad("truncated fmt"))?;
            let rate = u32_at(bytes, body + 4).ok_or_else(|| bad("truncated fmt"))?;
            let bits = u16_at(bytes, body + 14).ok_or_else(|| bad("truncated fmt"))?;
            if format != 1 || bits != 16 {
                return Err(bad("only 16-bit PCM WAV is supported"));
            }
            if channels == 0 {
                return Err(bad("zero channels"));
            }
            fmt = Some((rate, channels));
        } else if id == b"data" {
            let (rate, channels) = fmt.ok_or_else(|| bad("data chunk before fmt chunk"))?;
            let samples = bytes[body..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
                .collect();
            return Ok((rate, channels, samples));
        }
        pos = end.saturating_add(size & 1);
    }
    Err(bad("no data chunk found"))
}

#[cfg(test)]
mod wav_tests {
    use super::*;

    #[test]
    fn header_bytes_exact() {
        let got = encode_wav_mono16(&[0.0, 1.0, -1.0], 16_000);
        let mut want: Vec<u8> = Vec::new();
        want.extend_from_slice(b"RIFF");
        want.extend_from_slice(&42u32.to_le_bytes());
        want.extend_from_slice(b"WAVEfmt ");
        want.extend_from_slice(&16u32.to_le_bytes());
        want.extend_from_slice(&1u16.to_le_bytes());
        want.extend_from_slice(&1u16.to_le_bytes());
        want.extend_from_slice(&16_000u32.to_le_bytes());
        want.extend_from_slice(&32_000u32.to_le_bytes());
        want.extend_from_slice(&2u16.to_le_bytes());
        want.extend_from_slice(&16u16.to_le_bytes());
        want.extend_from_slice(b"data");
        want.extend_from_slice(&6u32.to_le_bytes());
        want.extend_from_slice(&0i16.to_le_bytes());
        want.extend_from_slice(&32767i16.to_le_bytes());
        want.extend_from_slice(&(-32767i16).to_le_bytes());
        assert_eq!(want.len(), 50);
        assert_eq!(got, want);
    }

    #[test]
    fn sine_round_trip() {
        let src: Vec<f32> = (0..16_000)
            .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 16_000.0).sin() * 0.8)
            .collect();
        let (rate, ch, out) = decode_wav_pcm16(&encode_wav_mono16(&src, 16_000)).unwrap();
        assert_eq!((rate, ch, out.len()), (16_000, 1, src.len()));
        for (a, b) in src.iter().zip(out.iter()) {
            let b = b * 32768.0 / 32767.0; // decoder scales by 32768
            assert!((a - b).abs() <= 1.0 / 32767.0, "{a} vs {b}");
        }
    }

    #[test]
    fn clamps_and_nan() {
        let (_, _, out) =
            decode_wav_pcm16(&encode_wav_mono16(&[2.0, -2.0, f32::NAN], 8_000)).unwrap();
        assert!((out[0] - 32767.0 / 32768.0).abs() < 1e-6);
        assert!((out[1] + 32767.0 / 32768.0).abs() < 1e-6);
        assert_eq!(out[2], 0.0);
    }

    #[test]
    fn empty_input_is_valid() {
        let bytes = encode_wav_mono16(&[], 16_000);
        assert_eq!(bytes.len(), 44);
        let (rate, ch, out) = decode_wav_pcm16(&bytes).unwrap();
        assert_eq!((rate, ch), (16_000, 1));
        assert!(out.is_empty());
    }

    #[test]
    fn decodes_fixture_with_junk_chunk() {
        let bytes = include_bytes!("../../../tests/fixtures/hello_en_3s.wav");
        let (rate, ch, out) = decode_wav_pcm16(bytes).unwrap();
        assert_eq!((rate, ch), (48_000, 2));
        let secs = out.len() as f32 / 2.0 / 48_000.0;
        assert!((secs - 3.16).abs() < 0.1, "secs = {secs}");
    }

    #[test]
    fn malformed_inputs_error() {
        let good = encode_wav_mono16(&[0.1, 0.2, 0.3], 16_000);
        assert!(decode_wav_pcm16(&good[..10]).is_err());
        assert!(decode_wav_pcm16(&[]).is_err());
        let mut wrong = good.clone();
        wrong[0..4].copy_from_slice(b"RIFX");
        assert!(decode_wav_pcm16(&wrong).is_err());
        let mut big = good.clone();
        big[40..44].copy_from_slice(&1000u32.to_le_bytes());
        assert!(decode_wav_pcm16(&big).is_err());
        assert!(decode_wav_pcm16(&good[..30]).is_err());
        for n in 0..good.len() {
            let _ = decode_wav_pcm16(&good[..n]);
        }
    }
}
