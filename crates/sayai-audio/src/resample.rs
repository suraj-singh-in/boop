//! Offline resampling of a finished capture to the 16 kHz mono that STT expects.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use sayai_core::error::{ErrorCode, SayAIError};

/// Sample rate every speech provider receives.
pub const STT_SAMPLE_RATE_HZ: u32 = 16_000;

const CHUNK_FRAMES: usize = 1024;

/// Resamples mono `samples` from `from_hz` to 16 kHz.
pub fn resample_to_16k(samples: &[f32], from_hz: u32) -> Result<Vec<f32>, SayAIError> {
    resample_mono(samples, from_hz, STT_SAMPLE_RATE_HZ)
}

/// Resamples mono `samples` between two rates; returns a copy when they match.
pub fn resample_mono(samples: &[f32], from_hz: u32, to_hz: u32) -> Result<Vec<f32>, SayAIError> {
    let fail = |what: &str, e: &dyn std::fmt::Display| {
        SayAIError::new(
            ErrorCode::AudioStreamFailed,
            format!("resampling {what}: {e}"),
        )
    };
    if from_hz == 0 || to_hz == 0 {
        return Err(SayAIError::new(
            ErrorCode::AudioStreamFailed,
            "resampling needs a non-zero sample rate",
        ));
    }
    if from_hz == to_hz || samples.is_empty() {
        return Ok(samples.to_vec());
    }

    let mut resampler = Fft::<f32>::new(
        from_hz as usize,
        to_hz as usize,
        CHUNK_FRAMES,
        1,
        FixedSync::Input,
    )
    .map_err(|e| fail("setup failed", &e))?;

    let input = InterleavedSlice::new(samples, 1, samples.len()).map_err(|e| fail("input", &e))?;
    let mut out = vec![0.0_f32; resampler.process_all_needed_output_len(samples.len())];
    let out_len = out.len();
    let mut output =
        InterleavedSlice::new_mut(&mut out, 1, out_len).map_err(|e| fail("output", &e))?;
    let (_, produced) = resampler
        .process_all_into_buffer(&input, &mut output, samples.len(), None)
        .map_err(|e| fail("failed", &e))?;
    out.truncate(produced);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        let n = (rate as f32 * secs) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    /// Rising zero crossings per second ≈ frequency.
    fn estimate_freq(s: &[f32], rate: u32) -> f32 {
        let rising = s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        rising as f32 * rate as f32 / s.len() as f32
    }

    #[test]
    fn same_rate_is_a_copy() {
        let s = vec![0.1, 0.2, 0.3];
        assert_eq!(resample_to_16k(&s, 16_000).unwrap(), s);
    }

    #[test]
    fn empty_input_is_empty_output() {
        assert!(resample_to_16k(&[], 48_000).unwrap().is_empty());
    }

    #[test]
    fn zero_rate_is_an_error() {
        let err = resample_to_16k(&[0.0], 0).unwrap_err();
        assert_eq!(err.code, ErrorCode::AudioStreamFailed);
    }

    #[test]
    fn downsamples_48k_keeping_length_and_pitch() {
        let input = sine(440.0, 48_000, 1.0);
        let out = resample_to_16k(&input, 48_000).unwrap();
        assert!((out.len() as i64 - 16_000).abs() <= 16, "len {}", out.len());
        let f = estimate_freq(&out[1600..out.len() - 1600], 16_000);
        assert!((f - 440.0).abs() < 5.0, "freq {f}");
    }

    #[test]
    fn upsamples_8k() {
        let input = sine(300.0, 8_000, 0.5);
        let out = resample_to_16k(&input, 8_000).unwrap();
        assert!((out.len() as i64 - 8_000).abs() <= 16, "len {}", out.len());
    }

    #[test]
    fn odd_rate_44_1k() {
        let input = sine(1_000.0, 44_100, 1.0);
        let out = resample_to_16k(&input, 44_100).unwrap();
        assert!((out.len() as i64 - 16_000).abs() <= 16, "len {}", out.len());
        let f = estimate_freq(&out[1600..out.len() - 1600], 16_000);
        assert!((f - 1_000.0).abs() < 10.0, "freq {f}");
    }
}
