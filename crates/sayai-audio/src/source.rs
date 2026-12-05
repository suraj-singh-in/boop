//! Audio sources: a running capture hands mono `f32` samples to the pump through a
//! lock-free SPSC ring (ARCHITECTURE §5: the callback must not allocate or lock).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};
use sayai_core::error::{ErrorCode, SayAIError};

use crate::mix::push_mono;

/// Seconds of audio the callback→pump ring holds (ARCHITECTURE: 2 s).
pub const RING_SECONDS: usize = 2;

/// Flags the audio thread sets and the pump reads.
#[derive(Debug, Default)]
pub struct StreamStatus {
    dropped: AtomicU64,
    failed: AtomicBool,
    ended: AtomicBool,
}

impl StreamStatus {
    pub(crate) fn add_dropped(&self, n: usize) {
        if n > 0 {
            self.dropped.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
    pub(crate) fn mark_failed(&self) {
        self.failed.store(true, Ordering::Release);
    }
    pub(crate) fn mark_ended(&self) {
        self.ended.store(true, Ordering::Release);
    }
    /// Samples dropped because the ring was full, since the stream opened.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
    /// The device reported an error (unplugged, disabled, driver reset).
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
    /// A finite source (the mock) has delivered all its audio.
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }
}

/// The consumer side of a capture: owned by the pump, `Send`.
pub struct CaptureReader {
    pub sample_rate_hz: u32,
    pub consumer: Consumer<f32>,
    pub status: Arc<StreamStatus>,
}

/// Keeps the audio flowing while alive; dropping it stops the capture.
pub enum StreamGuard {
    Cpal(cpal::Stream),
    Thread {
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    },
}

impl Drop for StreamGuard {
    fn drop(&mut self) {
        if let StreamGuard::Thread { stop, handle } = self {
            stop.store(true, Ordering::Release);
            if let Some(h) = handle.take() {
                // A panicked mock thread has nothing left to clean up.
                let _ = h.join();
            }
        }
    }
}

/// A started capture.
pub struct CaptureStream {
    pub reader: CaptureReader,
    pub guard: StreamGuard,
}

/// Something that can start a mono capture.
pub trait AudioSource {
    fn open(&self) -> Result<CaptureStream, SayAIError>;
}

/// Creates the ring sized for [`RING_SECONDS`] at `sample_rate_hz`.
pub(crate) fn ring_for(sample_rate_hz: u32) -> (Producer<f32>, Consumer<f32>) {
    RingBuffer::new((sample_rate_hz as usize).max(1) * RING_SECONDS)
}

/// Test source that replays audio from memory or a WAV file.
#[derive(Debug, Clone)]
pub struct MockAudioSource {
    interleaved: Vec<f32>,
    channels: usize,
    sample_rate_hz: u32,
    realtime: bool,
}

impl MockAudioSource {
    /// Mono samples at `sample_rate_hz`.
    pub fn from_samples(samples: Vec<f32>, sample_rate_hz: u32) -> Self {
        Self {
            interleaved: samples,
            channels: 1,
            sample_rate_hz,
            realtime: false,
        }
    }

    /// Reads a PCM WAV (8/16/24/32-bit int or 32-bit float, any channel count).
    pub fn from_wav(path: &Path) -> Result<Self, SayAIError> {
        let bad = |e: hound::Error| {
            SayAIError::new(
                ErrorCode::InputDeviceUnavailable,
                format!("cannot read WAV {}: {e}", path.display()),
            )
        };
        let mut reader = hound::WavReader::open(path).map_err(bad)?;
        let spec = reader.spec();
        let interleaved: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>(),
            hound::SampleFormat::Int => {
                let scale = (1_i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
                reader
                    .samples::<i32>()
                    .map(|s| s.map(|v| v as f32 / scale))
                    .collect::<Result<_, _>>()
            }
        }
        .map_err(bad)?;
        Ok(Self {
            interleaved,
            channels: usize::from(spec.channels.max(1)),
            sample_rate_hz: spec.sample_rate,
            realtime: false,
        })
    }

    /// Deliver audio at wall-clock speed (default: as fast as the pump drains).
    pub fn realtime(mut self, on: bool) -> Self {
        self.realtime = on;
        self
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }
}

impl AudioSource for MockAudioSource {
    fn open(&self) -> Result<CaptureStream, SayAIError> {
        let (mut producer, consumer) = ring_for(self.sample_rate_hz);
        let status = Arc::new(StreamStatus::default());
        let stop = Arc::new(AtomicBool::new(false));

        let data = self.interleaved.clone();
        let channels = self.channels;
        // 10 ms of frames per push, like a typical WASAPI period.
        let frames_per_push = (self.sample_rate_hz as usize / 100).max(1);
        let realtime = self.realtime;
        let (thread_status, thread_stop) = (Arc::clone(&status), Arc::clone(&stop));

        let handle = std::thread::spawn(move || {
            for chunk in data.chunks(frames_per_push * channels) {
                let mono_len = chunk.len() / channels;
                // Fast mode applies back-pressure instead of dropping, so tests are exact.
                while !realtime && producer.slots() < mono_len {
                    if thread_stop.load(Ordering::Acquire) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                if thread_stop.load(Ordering::Acquire) {
                    return;
                }
                thread_status.add_dropped(push_mono(chunk, channels, &mut producer));
                if realtime {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            thread_status.mark_ended();
        });

        Ok(CaptureStream {
            reader: CaptureReader {
                sample_rate_hz: self.sample_rate_hz,
                consumer,
                status,
            },
            guard: StreamGuard::Thread {
                stop,
                handle: Some(handle),
            },
        })
    }
}

/// Test source that generates speech-like tone and silence in turns, on the fly, for
/// long runs (NOTE-01: 30 minutes) without holding the audio in memory. It never
/// drops: the producer waits for ring space, so it plays faster than real time.
/// Recorded speech (48 kHz mono) for test sources: the transcription gate (T-103) rejects
/// synthetic tones. Read from the repo's fixture at run time; `None` outside the source tree.
pub fn fixture_voice_48k() -> Option<Arc<[f32]>> {
    static VOICE: std::sync::OnceLock<Option<Arc<[f32]>>> = std::sync::OnceLock::new();
    VOICE
        .get_or_init(|| {
            let p = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/hello_en_3s.wav"
            );
            let bytes = std::fs::read(p).ok()?;
            let (rate, ch, s) = sayai_core::wav::decode_wav_pcm16(&bytes).ok()?;
            (rate == 48_000).then(|| {
                s.chunks(usize::from(ch.max(1)))
                    .map(|f| f.iter().sum::<f32>() / f.len() as f32)
                    // The clip starts with ~0.7 s of silence and a breath; steady speech from 0.95 s.
                    .skip(48 * 950)
                    .collect::<Vec<_>>()
                    .into()
            })
        })
        .clone()
}

#[derive(Debug, Clone)]
pub struct PatternSource {
    pub sample_rate_hz: u32,
    pub speech_ms: u32,
    pub silence_ms: u32,
    pub total_ms: u64,
    /// Simulates an unplugged microphone: the stream fails after this much audio.
    pub fail_after_ms: Option<u64>,
}

impl AudioSource for PatternSource {
    fn open(&self) -> Result<CaptureStream, SayAIError> {
        let (mut producer, consumer) = ring_for(self.sample_rate_hz);
        let status = Arc::new(StreamStatus::default());
        let stop = Arc::new(AtomicBool::new(false));
        let cfg = self.clone();
        let (thread_status, thread_stop) = (Arc::clone(&status), Arc::clone(&stop));
        let handle = std::thread::spawn(move || {
            let rate = u64::from(cfg.sample_rate_hz.max(1));
            let total = cfg.total_ms * rate / 1000;
            let fail_at = cfg.fail_after_ms.map(|ms| ms * rate / 1000);
            let cycle = u64::from(cfg.speech_ms + cfg.silence_ms).max(1) * rate / 1000;
            let speech = u64::from(cfg.speech_ms) * rate / 1000;
            let block = (rate / 100).max(1) as usize; // 10 ms
            let mut buf = vec![0.0_f32; block];
            let voice = match rate {
                48_000 => fixture_voice_48k(),
                16_000 => fixture_voice_48k()
                    .and_then(|v| crate::resample_to_16k(&v, 48_000).ok())
                    .map(Arc::from),
                _ => None,
            };
            let mut n = 0u64;
            while n < total {
                if fail_at.is_some_and(|f| n >= f) {
                    thread_status.mark_failed();
                    return;
                }
                let len = block.min((total - n) as usize);
                for (i, s) in buf[..len].iter_mut().enumerate() {
                    let t = n + i as u64;
                    *s = if t % cycle < speech {
                        match &voice {
                            Some(v) => v[((t % cycle) as usize) % v.len()],
                            None => ((t as f32) * 0.04).sin() * 0.4,
                        }
                    } else {
                        0.0
                    };
                }
                while producer.slots() < len {
                    if thread_stop.load(Ordering::Acquire) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                if thread_stop.load(Ordering::Acquire) {
                    return;
                }
                thread_status.add_dropped(push_mono(&buf[..len], 1, &mut producer));
                n += len as u64;
            }
            thread_status.mark_ended();
        });
        Ok(CaptureStream {
            reader: CaptureReader {
                sample_rate_hz: self.sample_rate_hz,
                consumer,
                status,
            },
            guard: StreamGuard::Thread {
                stop,
                handle: Some(handle),
            },
        })
    }
}
