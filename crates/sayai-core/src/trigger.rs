//! Maps hotkey signals (chord or hold-key) to capture state-machine events.

use crate::capture_fsm::CaptureEvent;
use crate::domain::CaptureStatus;
use crate::settings::HotkeyMode;

/// What a hotkey reports, whatever kind it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSignal {
    Pressed,
    Released,
}

/// `None` means "ignore". In hold mode press starts and release stops; repeated
/// presses while recording become `KeyRepeat` (CAP-02). In toggle mode each press
/// flips between start and stop and releases are ignored. While a capture is
/// finalizing, processing or inserting, presses are ignored rather than queued.
pub fn map_trigger(
    mode: HotkeyMode,
    signal: TriggerSignal,
    status: CaptureStatus,
) -> Option<CaptureEvent> {
    use CaptureStatus as S;
    let can_start = matches!(status, S::Idle | S::Completed | S::Cancelled | S::Failed);
    let recording = matches!(status, S::Starting | S::Capturing | S::Paused);
    match (mode, signal) {
        (_, TriggerSignal::Pressed) if can_start => Some(CaptureEvent::Start),
        (HotkeyMode::Hold, TriggerSignal::Pressed) if recording => Some(CaptureEvent::KeyRepeat),
        (HotkeyMode::Hold, TriggerSignal::Released) if recording => Some(CaptureEvent::Stop),
        (HotkeyMode::Toggle, TriggerSignal::Pressed) if recording => Some(CaptureEvent::Stop),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CaptureStatus as S;
    use HotkeyMode::{Hold, Toggle};
    use TriggerSignal::{Pressed, Released};

    #[test]
    fn mapping_table() {
        let cases = [
            (Hold, Pressed, S::Idle, Some(CaptureEvent::Start)),
            (Hold, Pressed, S::Completed, Some(CaptureEvent::Start)),
            (Hold, Pressed, S::Cancelled, Some(CaptureEvent::Start)),
            (Hold, Pressed, S::Failed, Some(CaptureEvent::Start)),
            (Hold, Pressed, S::Capturing, Some(CaptureEvent::KeyRepeat)),
            (Hold, Pressed, S::Starting, Some(CaptureEvent::KeyRepeat)),
            (Hold, Released, S::Capturing, Some(CaptureEvent::Stop)),
            (Hold, Released, S::Starting, Some(CaptureEvent::Stop)),
            (Hold, Released, S::Idle, None),
            (Hold, Pressed, S::Processing, None),
            (Hold, Pressed, S::Inserting, None),
            (Hold, Released, S::Finalizing, None),
            (Toggle, Pressed, S::Idle, Some(CaptureEvent::Start)),
            (Toggle, Pressed, S::Capturing, Some(CaptureEvent::Stop)),
            (Toggle, Pressed, S::Paused, Some(CaptureEvent::Stop)),
            (Toggle, Released, S::Capturing, None),
            (Toggle, Released, S::Idle, None),
            (Toggle, Pressed, S::Processing, None),
        ];
        for (mode, signal, status, expected) in cases {
            assert_eq!(
                map_trigger(mode, signal, status),
                expected,
                "{mode:?} {signal:?} {status:?}"
            );
        }
    }

    #[test]
    fn hold_session_through_the_state_machine() {
        use crate::capture_fsm::CaptureMachine;
        use crate::domain::CaptureMode;
        let mut m = CaptureMachine::new(CaptureMode::Dictation);
        let mut t = 0;
        let apply = |m: &mut CaptureMachine, s: TriggerSignal, now: u64| {
            if let Some(e) = map_trigger(Hold, s, m.status()) {
                m.handle(e, now);
            }
        };
        apply(&mut m, Pressed, t);
        m.handle(CaptureEvent::StreamReady, 5);
        for _ in 0..5 {
            t += 30;
            apply(&mut m, Pressed, t); // OS auto-repeat
        }
        assert_eq!(m.status(), S::Capturing);
        apply(&mut m, Released, 1_000);
        assert_eq!(m.status(), S::Finalizing);
    }
}
