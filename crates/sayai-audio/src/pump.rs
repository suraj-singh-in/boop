//! Capture pump: drains the callback ring, reports levels (15 Hz) and VAD events,
//! keeps the session audio, and resamples it to 16 kHz when the capture ends.
//!
//! It runs on an ordinary thread/task, so it may allocate. Call [`CapturePump::poll`]
//! every ~10–20 ms.

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::vad::{peak, rms, to_dbfs, EnergyVad, VadEvent};

use crate::resample::resample_to_16k;
use crate::source::CaptureReader;

/// Level updates per second for the overlay meter.
pub const LEVEL_HZ: u32 = 15;
/// VAD analysis frame length.
const VAD_FRAME_MS: u32 = 20;

#[derive(Debug, Clone, PartialEq)]
pub enum PumpEvent {
    Level {
        rms_dbfs: f32,
        peak_dbfs: f32,
    },
    SpeechStart,
    SpeechEnd,
    /// Samples lost since the previous `Overflow` event (`audio_overflow`).
    Overflow {
        dropped: u64,
    },
    /// The device failed; the capture should end with this error.
    Error(SayAIError),
}

pub struct CapturePump {
    reader: CaptureReader,
    vad: EnergyVad,
    vad_frame: Vec<f32>,
    vad_frame_len: usize,
    level_every: usize,
    level_buf: Vec<f32>,
    captured: Vec<f32>,
    /// Samples already handed out by `take_chunk` (offset of the next chunk).
    chunked_samples: u64,
    reported_dropped: u64,
    failure_reported: bool,
}

impl CapturePump {
    pub fn new(reader: CaptureReader) -> Self {
        let rate = reader.sample_rate_hz.max(1);
        let vad_frame_len = (rate * VAD_FRAME_MS / 1000).max(1) as usize;
        let level_every = (rate / LEVEL_HZ).max(1) as usize;
        Self {
            vad: EnergyVad::new(rate),
            vad_frame: Vec::with_capacity(vad_frame_len),
            vad_frame_len,
            level_every,
            level_buf: Vec::with_capacity(level_every),
            captured: Vec::with_capacity(rate as usize * 10),
            reader,
            reported_dropped: 0,
            chunked_samples: 0,
            failure_reported: false,
        }
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.reader.sample_rate_hz
    }

    /// Milliseconds of audio kept so far (at the device rate).
    pub fn captured_ms(&self) -> u64 {
        self.captured.len() as u64 * 1000 / u64::from(self.reader.sample_rate_hz.max(1))
    }

    /// True once a finite source has delivered everything and the ring is empty.
    pub fn is_drained(&self) -> bool {
        self.reader.status.ended() && self.reader.consumer.is_empty()
    }

    /// Drains whatever the callback produced and appends the resulting events.
    pub fn poll(&mut self, events: &mut Vec<PumpEvent>) {
        let start = self.captured.len();
        let available = self.reader.consumer.slots();
        if available > 0 {
            if let Ok(chunk) = self.reader.consumer.read_chunk(available) {
                let (a, b) = chunk.as_slices();
                self.captured.extend_from_slice(a);
                self.captured.extend_from_slice(b);
                chunk.commit_all();
            }
        }
        for i in start..self.captured.len() {
            let s = self.captured[i];
            self.feed(s, events);
        }

        let dropped = self.reader.status.dropped();
        if dropped > self.reported_dropped {
            events.push(PumpEvent::Overflow {
                dropped: dropped - self.reported_dropped,
            });
            self.reported_dropped = dropped;
        }

        if self.reader.status.failed() && !self.failure_reported {
            self.failure_reported = true;
            events.push(PumpEvent::Error(SayAIError::new(
                ErrorCode::InputDeviceUnavailable,
                "the microphone stopped working (unplugged or disabled)",
            )));
        }
    }

    fn feed(&mut self, s: f32, events: &mut Vec<PumpEvent>) {
        self.level_buf.push(s);
        if self.level_buf.len() >= self.level_every {
            events.push(PumpEvent::Level {
                rms_dbfs: to_dbfs(rms(&self.level_buf)),
                peak_dbfs: to_dbfs(peak(&self.level_buf)),
            });
            self.level_buf.clear();
        }
        self.vad_frame.push(s);
        if self.vad_frame.len() >= self.vad_frame_len {
            match self.vad.process(&self.vad_frame) {
                VadEvent::SpeechStart => events.push(PumpEvent::SpeechStart),
                VadEvent::SpeechEnd => events.push(PumpEvent::SpeechEnd),
                VadEvent::None => {}
            }
            self.vad_frame.clear();
        }
    }

    /// Hands out the audio kept since the last chunk as 16 kHz mono, with its offset in
    /// the recording (ms). Used by note mode to transcribe while recording continues.
    /// Paused (discarded) audio doesn't count, so offsets stay contiguous (NOTE-02).
    pub fn take_chunk(&mut self) -> Result<(Vec<f32>, u64), SayAIError> {
        let rate = u64::from(self.reader.sample_rate_hz.max(1));
        let offset_ms = self.chunked_samples * 1000 / rate;
        self.chunked_samples += self.captured.len() as u64;
        let audio = resample_to_16k(&self.captured, self.reader.sample_rate_hz)?;
        self.captured.clear();
        Ok((audio, offset_ms))
    }

    /// Drops the audio kept so far (level metering and VAD state stay). Used by the
    /// microphone test, which measures but never records.
    pub fn discard_captured(&mut self) {
        self.captured.clear();
    }

    /// Ends the session: returns the captured audio as 16 kHz mono.
    pub fn finish(self) -> Result<Vec<f32>, SayAIError> {
        resample_to_16k(&self.captured, self.reader.sample_rate_hz)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::source::{AudioSource, MockAudioSource};

    fn sine(ms: u32, rate: u32) -> Vec<f32> {
        let n = (rate * ms / 1000) as usize;
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 300.0 * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    fn silence(ms: u32, rate: u32) -> Vec<f32> {
        vec![0.0; (rate * ms / 1000) as usize]
    }

    /// Runs a source to the end and returns (events, 16 kHz audio).
    fn run(source: &MockAudioSource) -> (Vec<PumpEvent>, Vec<f32>) {
        let stream = source.open().unwrap();
        let mut pump = CapturePump::new(stream.reader);
        let mut events = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !pump.is_drained() {
            assert!(Instant::now() < deadline, "mock source never drained");
            pump.poll(&mut events);
            std::thread::sleep(Duration::from_millis(2));
        }
        pump.poll(&mut events);
        drop(stream.guard);
        (events, pump.finish().unwrap())
    }

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }

    #[test]
    fn levels_arrive_at_15_hz() {
        let rate = 48_000;
        let (events, _) = run(&MockAudioSource::from_samples(sine(1000, rate), rate));
        let levels = events
            .iter()
            .filter(|e| matches!(e, PumpEvent::Level { .. }))
            .count();
        assert_eq!(levels, 15);
        let Some(PumpEvent::Level {
            rms_dbfs,
            peak_dbfs,
        }) = events.iter().find(|e| matches!(e, PumpEvent::Level { .. }))
        else {
            panic!("no level event");
        };
        // 0.5-amplitude sine: peak ≈ -6 dBFS, rms ≈ -9 dBFS.
        assert!((peak_dbfs + 6.0).abs() < 0.5, "{peak_dbfs}");
        assert!((rms_dbfs + 9.0).abs() < 0.5, "{rms_dbfs}");
    }

    #[test]
    fn vad_reports_one_utterance() {
        let rate = 16_000;
        let mut audio = silence(300, rate);
        audio.extend(sine(500, rate));
        audio.extend(silence(1000, rate));
        let (events, out) = run(&MockAudioSource::from_samples(audio, rate));
        let vad: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, PumpEvent::SpeechStart | PumpEvent::SpeechEnd))
            .collect();
        assert_eq!(vad, [&PumpEvent::SpeechStart, &PumpEvent::SpeechEnd]);
        assert_eq!(out.len(), 1800 * 16);
    }

    #[test]
    fn no_overflow_or_error_from_mock() {
        let (events, _) = run(&MockAudioSource::from_samples(sine(3000, 48_000), 48_000));
        assert!(!events
            .iter()
            .any(|e| matches!(e, PumpEvent::Overflow { .. } | PumpEvent::Error(_))));
    }

    #[test]
    fn fixture_wav_becomes_16k_mono() {
        // hello_en_3s.wav: 48 kHz stereo, 3.16 s of speech.
        let source = MockAudioSource::from_wav(&fixture("hello_en_3s.wav")).unwrap();
        assert_eq!(source.sample_rate_hz(), 48_000);
        let (events, out) = run(&source);
        let secs = out.len() as f32 / 16_000.0;
        assert!((secs - 3.16).abs() < 0.02, "{secs} s");
        assert!(events.contains(&PumpEvent::SpeechStart));
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.5));
    }

    #[test]
    fn missing_wav_is_an_error() {
        let err = MockAudioSource::from_wav(&fixture("nope.wav")).unwrap_err();
        assert_eq!(err.code, ErrorCode::InputDeviceUnavailable);
    }

    #[test]
    fn device_failure_is_reported_once() {
        let stream = MockAudioSource::from_samples(silence(10, 16_000), 16_000)
            .open()
            .unwrap();
        stream.reader.status.mark_failed();
        let mut pump = CapturePump::new(stream.reader);
        let mut events = Vec::new();
        pump.poll(&mut events);
        pump.poll(&mut events);
        let errors: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                PumpEvent::Error(err) => Some(err.code),
                _ => None,
            })
            .collect();
        assert_eq!(errors, [ErrorCode::InputDeviceUnavailable]);
    }

    #[test]
    fn chunks_carry_contiguous_offsets_and_skip_discarded_audio() {
        let rate = 16_000;
        let stream = MockAudioSource::from_samples(sine(3000, rate), rate)
            .open()
            .unwrap();
        let mut pump = CapturePump::new(stream.reader);
        let mut events = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !pump.is_drained() {
            assert!(Instant::now() < deadline);
            pump.poll(&mut events);
            std::thread::sleep(Duration::from_millis(2));
        }
        pump.poll(&mut events);
        let (a, off_a) = pump.take_chunk().unwrap();
        assert_eq!((a.len(), off_a), (48_000, 0));
        let (b, off_b) = pump.take_chunk().unwrap();
        assert_eq!(
            (b.len(), off_b),
            (0, 3000),
            "next chunk starts where the last ended"
        );
        pump.discard_captured(); // paused audio is not counted
        let (_, off_c) = pump.take_chunk().unwrap();
        assert_eq!(off_c, 3000);
        drop(stream.guard);
    }

    #[test]
    fn overflow_is_reported_as_delta() {
        let stream = MockAudioSource::from_samples(silence(10, 16_000), 16_000)
            .open()
            .unwrap();
        stream.reader.status.add_dropped(100);
        let status = std::sync::Arc::clone(&stream.reader.status);
        let mut pump = CapturePump::new(stream.reader);
        let mut events = Vec::new();
        pump.poll(&mut events);
        status.add_dropped(5);
        pump.poll(&mut events);
        pump.poll(&mut events);
        let overflows: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                PumpEvent::Overflow { dropped } => Some(*dropped),
                _ => None,
            })
            .collect();
        assert_eq!(overflows, [100, 5]);
    }
}
