//! Pure capture-session state machine; the caller supplies the time.

use crate::domain::{CaptureMode, CaptureStatus};
use crate::error::ErrorCode;

/// A press shorter than this is treated as an accidental tap.
pub const MIN_CAPTURE_MS: u64 = 300;
/// Dictation auto-finalizes after this long.
pub const MAX_DICTATION_MS: u64 = 120_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureEvent {
    Start,
    StreamReady,
    KeyRepeat,
    Stop,
    Cancel,
    Pause,
    Resume,
    AudioDone,
    TranscribeOk,
    TranscribeErr,
    InsertDone,
    Tick,
    /// The microphone failed or could not be opened.
    DeviceError,
}

#[derive(Debug, Clone)]
pub struct CaptureMachine {
    mode: CaptureMode,
    status: CaptureStatus,
    started_at_ms: u64,
    error: Option<ErrorCode>,
}

impl CaptureMachine {
    /// New machine in `Idle`.
    pub fn new(mode: CaptureMode) -> Self {
        Self {
            mode,
            status: CaptureStatus::Idle,
            started_at_ms: 0,
            error: None,
        }
    }

    pub fn mode(&self) -> CaptureMode {
        self.mode
    }

    pub fn status(&self) -> CaptureStatus {
        self.status
    }

    /// Milliseconds since `Start` (0 before it).
    pub fn elapsed_ms(&self, now_ms: u64) -> u64 {
        if self.status == CaptureStatus::Idle {
            0
        } else {
            now_ms.saturating_sub(self.started_at_ms)
        }
    }

    /// Set only when the session ended as `CaptureTooShort`.
    pub fn error(&self) -> Option<ErrorCode> {
        self.error
    }

    /// Applies `event` at time `now_ms`. Returns true if the status changed.
    pub fn handle(&mut self, event: CaptureEvent, now_ms: u64) -> bool {
        use CaptureEvent as E;
        use CaptureStatus as S;

        let elapsed = now_ms.saturating_sub(self.started_at_ms);
        let next = match (self.status, event) {
            (S::Idle, E::Start) => {
                self.started_at_ms = now_ms;
                S::Starting
            }
            (S::Starting, E::StreamReady) => S::Capturing,
            (S::Starting | S::Capturing | S::Paused, E::Stop) => {
                if elapsed < MIN_CAPTURE_MS {
                    self.error = Some(ErrorCode::CaptureTooShort);
                    S::Cancelled
                } else {
                    S::Finalizing
                }
            }
            (S::Starting | S::Capturing | S::Paused | S::Finalizing | S::Processing, E::Cancel) => {
                S::Cancelled
            }
            (S::Capturing, E::Pause) if self.mode == CaptureMode::Note => S::Paused,
            (S::Paused, E::Resume) => S::Capturing,
            (S::Capturing, E::Tick)
                if self.mode == CaptureMode::Dictation && elapsed >= MAX_DICTATION_MS =>
            {
                S::Finalizing
            }
            (S::Finalizing, E::AudioDone) => S::Processing,
            (S::Processing, E::TranscribeOk) => {
                // Dictation inserts the text; Command mode pastes the AI's result.
                if matches!(self.mode, CaptureMode::Dictation | CaptureMode::Command) {
                    S::Inserting
                } else {
                    S::Completed
                }
            }
            (S::Processing, E::TranscribeErr) => S::Failed,
            (S::Starting | S::Capturing | S::Paused, E::DeviceError) => S::Failed,
            (S::Inserting, E::InsertDone) => S::Completed,
            _ => return false,
        };
        let changed = next != self.status;
        self.status = next;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::CaptureEvent::*;
    use super::CaptureStatus::*;
    use super::*;

    fn run(mode: CaptureMode, steps: &[(CaptureEvent, u64)]) -> CaptureMachine {
        let mut m = CaptureMachine::new(mode);
        for &(e, t) in steps {
            m.handle(e, t);
        }
        m
    }

    #[test]
    fn happy_path_dictation() {
        let m = run(
            CaptureMode::Dictation,
            &[
                (Start, 0),
                (StreamReady, 10),
                (Stop, 1000),
                (AudioDone, 1010),
                (TranscribeOk, 1500),
                (InsertDone, 1600),
            ],
        );
        assert_eq!(m.status(), Completed);
        assert_eq!(m.error(), None);
    }

    #[test]
    fn note_completes_without_insert() {
        let m = run(
            CaptureMode::Note,
            &[
                (Start, 0),
                (StreamReady, 10),
                (Stop, 1000),
                (AudioDone, 1010),
                (TranscribeOk, 1500),
            ],
        );
        assert_eq!(m.status(), Completed);
    }

    #[test]
    fn key_repeat_is_ignored() {
        let mut m = run(
            CaptureMode::Dictation,
            &[
                (Start, 0),
                (StreamReady, 10),
                (KeyRepeat, 50),
                (Start, 60),
                (KeyRepeat, 70),
            ],
        );
        assert_eq!(m.status(), Capturing);
        assert!(!m.handle(KeyRepeat, 80));
    }

    #[test]
    fn short_tap_is_cancelled() {
        let m = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Stop, 299)],
        );
        assert_eq!(m.status(), Cancelled);
        assert_eq!(m.error(), Some(ErrorCode::CaptureTooShort));
    }

    #[test]
    fn stop_at_exactly_min_finalizes() {
        let m = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Stop, 300)],
        );
        assert_eq!(m.status(), Finalizing);
    }

    #[test]
    fn cancel_while_capturing() {
        let m = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Cancel, 2000)],
        );
        assert_eq!(m.status(), Cancelled);
        assert_eq!(m.error(), None);
    }

    #[test]
    fn stop_and_cancel_are_idempotent() {
        let mut m = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Stop, 1000)],
        );
        assert_eq!(m.status(), Finalizing);
        assert!(!m.handle(Stop, 1100));

        let mut c = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Cancel, 2000)],
        );
        assert!(!c.handle(Cancel, 2100));
    }

    #[test]
    fn dictation_auto_finalizes_at_120s() {
        let mut m = run(CaptureMode::Dictation, &[(Start, 0), (StreamReady, 10)]);
        m.handle(Tick, 119_999);
        assert_eq!(m.status(), Capturing);
        m.handle(Tick, 120_000);
        assert_eq!(m.status(), Finalizing);
    }

    #[test]
    fn note_does_not_auto_finalize() {
        let m = run(
            CaptureMode::Note,
            &[(Start, 0), (StreamReady, 10), (Tick, 500_000)],
        );
        assert_eq!(m.status(), Capturing);
    }

    #[test]
    fn pause_only_in_note_mode() {
        let d = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (Pause, 20)],
        );
        assert_eq!(d.status(), Capturing);

        let mut n = run(
            CaptureMode::Note,
            &[(Start, 0), (StreamReady, 10), (Pause, 20)],
        );
        assert_eq!(n.status(), Paused);
        n.handle(Resume, 30);
        assert_eq!(n.status(), Capturing);
    }

    #[test]
    fn transcribe_error_fails() {
        let m = run(
            CaptureMode::Dictation,
            &[
                (Start, 0),
                (StreamReady, 10),
                (Stop, 1000),
                (AudioDone, 1010),
                (TranscribeErr, 1500),
            ],
        );
        assert_eq!(m.status(), Failed);
    }

    #[test]
    fn device_error_fails_while_recording_only() {
        let m = run(
            CaptureMode::Dictation,
            &[(Start, 0), (StreamReady, 10), (DeviceError, 500)],
        );
        assert_eq!(m.status(), Failed);
        let m = run(CaptureMode::Dictation, &[(Start, 0), (DeviceError, 5)]);
        assert_eq!(m.status(), Failed);
        // Once finalizing, the audio is already captured; a late device error is ignored.
        let m = run(
            CaptureMode::Dictation,
            &[
                (Start, 0),
                (StreamReady, 10),
                (Stop, 1000),
                (DeviceError, 1001),
            ],
        );
        assert_eq!(m.status(), Finalizing);
    }

    #[test]
    fn final_states_ignore_events() {
        let mut m = run(
            CaptureMode::Note,
            &[
                (Start, 0),
                (StreamReady, 10),
                (Stop, 1000),
                (AudioDone, 1010),
                (TranscribeOk, 1500),
            ],
        );
        assert_eq!(m.status(), Completed);
        for e in [Start, Stop, Cancel] {
            assert!(!m.handle(e, 2000));
            assert_eq!(m.status(), Completed);
        }
    }

    #[test]
    fn command_mode_inserts_like_dictation() {
        let m = run(
            CaptureMode::Command,
            &[
                (CaptureEvent::Start, 0),
                (CaptureEvent::StreamReady, 10),
                (CaptureEvent::Stop, 900),
                (CaptureEvent::AudioDone, 950),
                (CaptureEvent::TranscribeOk, 1200),
            ],
        );
        assert_eq!(m.status(), CaptureStatus::Inserting);
    }
}
