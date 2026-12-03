//! Microphone test (Settings/onboarding): streams `audio_level` without recording
//! anything. Nothing is kept: samples are only measured, then dropped.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sayai_audio::{AudioSource, CapturePump, PumpEvent};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::events::AudioLevel;

/// A forgotten test stops itself so the microphone light doesn't stay on.
pub const MAX_TEST: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_millis(15);

pub type SourceFactory = Arc<dyn Fn() -> Box<dyn AudioSource> + Send + Sync>;
pub type LevelSink = Arc<dyn Fn(AudioLevel) + Send + Sync>;

struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

pub struct MicTester {
    source: SourceFactory,
    levels: LevelSink,
    running: Mutex<Option<Running>>,
}

impl MicTester {
    pub fn new(source: SourceFactory, levels: LevelSink) -> Self {
        Self {
            source,
            levels,
            running: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn is_running(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|r| !r.thread.is_finished())
    }

    /// Opens the microphone and starts emitting levels. Restarts a running test.
    /// Returns the device error if the microphone can't be opened.
    pub fn start(&self) -> Result<(), SayAIError> {
        self.stop();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), SayAIError>>();
        let (source, levels, thread_stop) = (
            Arc::clone(&self.source),
            Arc::clone(&self.levels),
            Arc::clone(&stop),
        );

        let thread = std::thread::Builder::new()
            .name("sayai-mictest".into())
            .spawn(move || {
                // The stream lives on this thread (device streams may not be Send).
                let stream = match source().open() {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                let mut pump = CapturePump::new(stream.reader);
                let mut events = Vec::new();
                let started = Instant::now();
                while !thread_stop.load(Ordering::Acquire) && started.elapsed() < MAX_TEST {
                    std::thread::sleep(POLL_INTERVAL);
                    pump.poll(&mut events);
                    for e in events.drain(..) {
                        match e {
                            PumpEvent::Level {
                                rms_dbfs,
                                peak_dbfs,
                            } => levels(AudioLevel::from_dbfs(None, rms_dbfs, peak_dbfs)),
                            PumpEvent::Error(_) => return,
                            _ => {}
                        }
                    }
                    // Measure only: never accumulate the user's audio.
                    pump.discard_captured();
                }
                drop(stream.guard);
            })
            .map_err(|_| SayAIError::new(ErrorCode::Internal, "cannot start microphone test"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => {
                *self.lock() = Some(Running { stop, thread });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => Err(SayAIError::new(
                ErrorCode::InputDeviceUnavailable,
                "microphone test stopped unexpectedly",
            )),
        }
    }

    /// Stops the test and waits for the microphone to close. No-op if not running.
    pub fn stop(&self) {
        let running = self.lock().take();
        if let Some(r) = running {
            r.stop.store(true, Ordering::Release);
            // A panicked test thread has nothing left to release.
            let _ = r.thread.join();
        }
    }
}

impl Drop for MicTester {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_audio::MockAudioSource;

    fn tone(secs: f32) -> Vec<f32> {
        (0..(48_000.0 * secs) as usize)
            .map(|i| (i as f32 * 0.05).sin() * 0.5)
            .collect()
    }

    fn tester(source: SourceFactory) -> (MicTester, Arc<Mutex<Vec<AudioLevel>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let t = MicTester::new(source, Arc::new(move |l| sink.lock().unwrap().push(l)));
        (t, seen)
    }

    fn mock(secs: f32) -> SourceFactory {
        Arc::new(move || {
            Box::new(MockAudioSource::from_samples(tone(secs), 48_000).realtime(true))
                as Box<dyn AudioSource>
        })
    }

    #[test]
    fn emits_levels_until_stopped() {
        let (t, seen) = tester(mock(5.0));
        t.start().unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert!(t.is_running());
        t.stop();
        assert!(!t.is_running());
        let levels = seen.lock().unwrap();
        assert!(levels.len() >= 3, "got {}", levels.len());
        assert!(levels.iter().all(|l| l.session_id.is_none()));
        // 0.5-amplitude sine: peak ≈ 0.5 linear.
        assert!(levels.iter().any(|l| (l.peak - 0.5).abs() < 0.05));
        let count = levels.len();
        drop(levels);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(seen.lock().unwrap().len(), count, "no levels after stop");
    }

    #[test]
    fn open_failure_is_returned() {
        struct Broken;
        impl AudioSource for Broken {
            fn open(&self) -> Result<sayai_audio::CaptureStream, SayAIError> {
                Err(SayAIError::new(
                    ErrorCode::InputDeviceUnavailable,
                    "unplugged",
                ))
            }
        }
        let (t, _) = tester(Arc::new(|| Box::new(Broken) as Box<dyn AudioSource>));
        assert_eq!(
            t.start().unwrap_err().code,
            ErrorCode::InputDeviceUnavailable
        );
        assert!(!t.is_running());
    }

    #[test]
    fn restart_replaces_the_running_test() {
        let (t, _) = tester(mock(5.0));
        t.start().unwrap();
        t.start().unwrap();
        assert!(t.is_running());
        t.stop();
        t.stop(); // idempotent
    }
}
