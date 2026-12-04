//! Short sound playback for the start/stop/error cues (T-104).
//!
//! Each cue plays on its own short-lived thread with its own output stream, so a cue never
//! blocks capture and a missing speaker never matters: errors are returned, not shown.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use sayai_core::error::{ErrorCode, SayAIError};

/// Decoded mono audio, ready to play.
#[derive(Debug, Clone)]
pub struct Sound {
    pub sample_rate_hz: u32,
    pub samples: Arc<[f32]>,
}

impl Sound {
    /// Decodes 16-bit PCM WAV (any channel count; mixed to mono).
    pub fn from_wav(bytes: &[u8]) -> Result<Self, SayAIError> {
        let (rate, channels, samples) = sayai_core::wav::decode_wav_pcm16(bytes)?;
        let ch = usize::from(channels.max(1));
        let mono: Vec<f32> = samples
            .chunks(ch)
            .map(|f| f.iter().sum::<f32>() / f.len() as f32)
            .collect();
        Ok(Self {
            sample_rate_hz: rate,
            samples: mono.into(),
        })
    }

    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.samples.len() as f64 / f64::from(self.sample_rate_hz.max(1)))
    }
}

/// Linear resampling; good enough for short cues.
pub fn resample_linear(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32> {
    if input.is_empty() || from_hz == 0 || to_hz == 0 || from_hz == to_hz {
        return input.to_vec();
    }
    let ratio = f64::from(from_hz) / f64::from(to_hz);
    let len = ((input.len() as f64) / ratio).round() as usize;
    (0..len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos.floor() as usize;
            let frac = (pos - j as f64) as f32;
            let a = input[j.min(input.len() - 1)];
            let b = input[(j + 1).min(input.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Volume 0–100 → gain, on a perceptual (squared) curve.
pub fn gain_for_volume(volume: u8) -> f32 {
    let v = f32::from(volume.min(100)) / 100.0;
    v * v
}

fn failed(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(
        ErrorCode::AudioStreamFailed,
        format!("cannot play sound: {e}"),
    )
}

/// Plays `sound` on the default output device at `volume` (0–100), without blocking.
pub fn play(sound: &Sound, volume: u8) {
    let sound = sound.clone();
    let gain = gain_for_volume(volume);
    if gain <= 0.0 || sound.samples.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("sayai-cue".into())
        .spawn(move || {
            // A failure to play a cue is never worth bothering the user about.
            let _ = play_blocking(&sound, gain);
        });
}

fn play_blocking(sound: &Sound, gain: f32) -> Result<(), SayAIError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| failed("no speaker found"))?;
    let supported = device.default_output_config().map_err(failed)?;
    let rate = supported.sample_rate();
    let channels = usize::from(supported.channels().max(1));
    let config = supported.config();
    let samples: Arc<[f32]> = resample_linear(&sound.samples, sound.sample_rate_hz, rate)
        .into_iter()
        .map(|s| (s * gain).clamp(-1.0, 1.0))
        .collect::<Vec<_>>()
        .into();
    let length = samples.len();
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, channels, samples),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, channels, samples),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, channels, samples),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, channels, samples),
        other => return Err(failed(format!("unsupported speaker format {other:?}"))),
    }?;
    stream.play().map_err(failed)?;
    let secs = length as f64 / f64::from(rate.max(1));
    std::thread::sleep(Duration::from_secs_f64(secs) + Duration::from_millis(120));
    Ok(())
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    samples: Arc<[f32]>,
) -> Result<cpal::Stream, SayAIError>
where
    T: SizedSample + FromSample<f32> + Send + 'static,
{
    let pos = AtomicUsize::new(0);
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut i = pos.load(Ordering::Relaxed);
                for frame in data.chunks_mut(channels) {
                    let v = samples.get(i).copied().unwrap_or(0.0);
                    for out in frame.iter_mut() {
                        *out = T::from_sample(v);
                    }
                    i += 1;
                }
                pos.store(i, Ordering::Relaxed);
            },
            |_err| {},
            None,
        )
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_keeps_duration_and_endpoints() {
        let input: Vec<f32> = (0..441).map(|i| i as f32 / 440.0).collect();
        let out = resample_linear(&input, 44_100, 48_000);
        assert_eq!(out.len(), 480);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[479] - 1.0).abs() < 0.01);
        assert_eq!(resample_linear(&input, 44_100, 44_100).len(), 441);
        assert!(resample_linear(&[], 44_100, 48_000).is_empty());
    }

    #[test]
    fn volume_curve() {
        assert_eq!(gain_for_volume(0), 0.0);
        assert_eq!(gain_for_volume(100), 1.0);
        assert_eq!(gain_for_volume(200), 1.0);
        assert!((gain_for_volume(50) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn decodes_the_bundled_cues() {
        for name in ["start", "stop", "error"] {
            let path = format!(
                "{}/../../apps/desktop/src-tauri/sounds/{name}.wav",
                env!("CARGO_MANIFEST_DIR")
            );
            let bytes = std::fs::read(&path).unwrap();
            let s = Sound::from_wav(&bytes).unwrap();
            assert_eq!(s.sample_rate_hz, 44_100);
            assert!(s.duration() < Duration::from_millis(400), "{name} is short");
            assert!(s.samples.iter().all(|v| v.abs() <= 1.0));
        }
    }
}
