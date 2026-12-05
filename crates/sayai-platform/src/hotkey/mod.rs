//! Global hold-key trigger (ADR-015): a low-level keyboard hook feeds the pure
//! [`HoldKeyDetector`]; the caller gets `Pressed`/`Released` callbacks.
//!
//! Two threads: the hook thread runs the Windows message loop (the hook callback
//! only forwards key events — it must return fast and never swallows keys), and a
//! worker runs the detector and its hold timer. Only one listener can run at a time.

pub mod keymap;
pub mod keymap_mac;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use sayai_core::error::SayAIError;
use sayai_core::hold_key::{HoldKeyDetector, HoldOutput, PhysicalKey};
use sayai_core::hotkey::{Modifier, Side};

#[cfg(target_os = "macos")]
pub use self::macos::HoldKeyListener;
#[cfg(windows)]
pub use self::windows::HoldKeyListener;

/// One key event forwarded from the hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawKey {
    pub key: PhysicalKey,
    pub down: bool,
    pub injected: bool,
}

/// What a hold-key listener watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoldKeyConfig {
    pub key: Modifier,
    pub side: Side,
    pub hold_ms: u32,
    /// Command mode on Ctrl: another key pressed during the hold cancels it.
    pub cancel_on_other_key: bool,
}

/// A mouse click or wheel turn, reported like a key press so a held hotkey sees "other
/// input" (Ctrl+click and Ctrl+scroll must not start Command mode).
pub const MOUSE_INPUT: PhysicalKey = PhysicalKey::Other(0xFFFF_0001);

/// Runs the detector over `rx` until the sender side is dropped.
///
/// Time comes from a monotonic clock started here; the hold timer is a
/// `recv_timeout` until the detector's next deadline. Kept OS-independent so it
/// can be tested with a plain channel.
pub fn run_detector(
    config: HoldKeyConfig,
    rx: &Receiver<RawKey>,
    on_event: &mut dyn FnMut(HoldOutput),
) {
    let mut detector = HoldKeyDetector::new(config.key, config.side, config.hold_ms)
        .cancel_on_other_key(config.cancel_on_other_key);
    let start = Instant::now();
    let now_ms = || start.elapsed().as_millis() as u64;
    loop {
        let received = match detector.next_deadline() {
            Some(deadline) => {
                rx.recv_timeout(Duration::from_millis(deadline.saturating_sub(now_ms())))
            }
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let output = match received {
            Ok(k) if k.down => detector.key_down(k.key, k.injected, now_ms()),
            Ok(k) => detector.key_up(k.key, k.injected, now_ms()),
            Err(RecvTimeoutError::Timeout) => detector.tick(now_ms()),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(o) = output {
            on_event(o);
        }
    }
}

/// Starts the global hold-key listener (Windows: low-level hook).
#[cfg(windows)]
pub fn start_hold_key_listener(
    config: HoldKeyConfig,
    on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<HoldKeyListener, SayAIError> {
    windows::start(config, on_event)
}

/// Starts the global hold-key listener (macOS: a listen-only CGEventTap).
#[cfg(target_os = "macos")]
pub fn start_hold_key_listener(
    config: HoldKeyConfig,
    on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<HoldKeyListener, SayAIError> {
    macos::start(config, on_event)
}

/// Hold-keys need a platform hook; only Windows and macOS have one so far.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn start_hold_key_listener(
    _config: HoldKeyConfig,
    _on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<(), SayAIError> {
    Err(SayAIError::new(
        sayai_core::error::ErrorCode::Internal,
        "hold-key triggers are only supported on Windows and macOS",
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    fn ev(key: PhysicalKey, down: bool) -> RawKey {
        RawKey {
            key,
            down,
            injected: false,
        }
    }

    /// Feeds key events with real sleeps and collects outputs.
    fn drive(steps: &[(RawKey, u64)], hold_ms: u32) -> Vec<HoldOutput> {
        let (tx, rx) = mpsc::channel();
        let config = HoldKeyConfig {
            key: Modifier::Ctrl,
            side: Side::Any,
            hold_ms,
            cancel_on_other_key: false,
        };
        let worker = thread::spawn(move || {
            let mut out = Vec::new();
            run_detector(config, &rx, &mut |o| out.push(o));
            out
        });
        for &(k, wait_ms) in steps {
            tx.send(k).unwrap();
            thread::sleep(Duration::from_millis(wait_ms));
        }
        drop(tx);
        worker.join().unwrap()
    }

    #[test]
    fn hold_fires_pressed_from_the_timer_then_released() {
        let out = drive(
            &[
                (ev(PhysicalKey::LCtrl, true), 250),
                (ev(PhysicalKey::LCtrl, false), 0),
            ],
            150,
        );
        assert_eq!(out, [HoldOutput::Pressed, HoldOutput::Released]);
    }

    #[test]
    fn ctrl_c_never_fires() {
        let out = drive(
            &[
                (ev(PhysicalKey::LCtrl, true), 20),
                (ev(PhysicalKey::Other(0x43), true), 250),
                (ev(PhysicalKey::Other(0x43), false), 0),
                (ev(PhysicalKey::LCtrl, false), 0),
            ],
            150,
        );
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn quick_tap_is_a_tap_not_a_press() {
        let out = drive(
            &[
                (ev(PhysicalKey::RCtrl, true), 30),
                (ev(PhysicalKey::RCtrl, false), 250),
            ],
            150,
        );
        assert_eq!(out, [HoldOutput::Tap]);
    }

    #[test]
    fn a_mouse_click_while_holding_ctrl_cancels_the_command_hold() {
        let (tx, rx) = mpsc::channel();
        let config = HoldKeyConfig {
            key: Modifier::Ctrl,
            side: Side::Any,
            hold_ms: 100,
            cancel_on_other_key: true,
        };
        let worker = thread::spawn(move || {
            let mut out = Vec::new();
            run_detector(config, &rx, &mut |o| out.push(o));
            out
        });
        let key = |key, down| RawKey {
            key,
            down,
            injected: false,
        };
        tx.send(key(sayai_core::hold_key::PhysicalKey::LCtrl, true))
            .unwrap();
        thread::sleep(Duration::from_millis(250));
        // Ctrl+click (multi-select) after the hold qualified.
        tx.send(key(MOUSE_INPUT, true)).unwrap();
        tx.send(key(sayai_core::hold_key::PhysicalKey::LCtrl, false))
            .unwrap();
        drop(tx);
        let out = worker.join().unwrap();
        assert_eq!(out, [HoldOutput::Pressed, HoldOutput::Cancelled]);
    }
}
