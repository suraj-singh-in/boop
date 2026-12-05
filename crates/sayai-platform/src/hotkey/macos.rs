//! CGEventTap listener for hold-keys (macOS). Mirrors `windows.rs`: a thread runs the
//! tap's run loop and only forwards key events; a worker runs the detector.
//!
//! The tap is listen-only: Boop never swallows or alters keys. That means Caps Lock
//! still toggles capitals (macOS offers no way to observe it without that), unlike
//! Windows where the trigger is blocked. Needs the Accessibility / Input Monitoring
//! permission; without it the tap can't be created.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use core_foundation::runloop::{kCFRunLoopCommonModes, kCFRunLoopDefaultMode, CFRunLoop};
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use sayai_core::error::{ErrorAction, ErrorCode, SayAIError};
use sayai_core::hold_key::HoldOutput;

use super::keymap_mac::{is_modifier_keycode, modifier_is_down, physical_key};
use super::{run_detector, HoldKeyConfig, RawKey};

const PERMISSION_MESSAGE: &str =
    "Allow Boop in System Settings › Privacy & Security › Accessibility, then restart it.";

/// Runs while alive; dropping it stops the run loop and both threads.
pub struct HoldKeyListener {
    run_loop: CFRunLoop,
    stop: Arc<AtomicBool>,
    tap_thread: Option<JoinHandle<()>>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for HoldKeyListener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.run_loop.stop();
        // Panics in these threads have already been reported; nothing to recover.
        if let Some(h) = self.tap_thread.take() {
            let _ = h.join();
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

fn internal(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, msg)
}

fn permission_error() -> SayAIError {
    // No dedicated permission code exists for input monitoring; the action tells
    // the UI to offer "open settings".
    SayAIError::new(ErrorCode::Internal, PERMISSION_MESSAGE)
        .with_action(ErrorAction::GrantPermission)
}

pub(super) fn start(
    config: HoldKeyConfig,
    mut on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<HoldKeyListener, SayAIError> {
    // Each listener has its own tap and run loop, so several can run at once
    // (Caps Lock for dictation and Ctrl for Command mode).
    let (tx, rx) = mpsc::channel::<RawKey>();
    let stop = Arc::new(AtomicBool::new(false));

    let worker = match std::thread::Builder::new()
        .name("sayai-holdkey".into())
        .spawn(move || run_detector(config, &rx, &mut |out| on_event(out)))
    {
        Ok(h) => h,
        Err(_) => {
            return Err(internal("cannot start the hotkey worker"));
        }
    };

    let (ready_tx, ready_rx) = mpsc::channel::<Result<CFRunLoop, SayAIError>>();
    let stop_for_thread = Arc::clone(&stop);
    let tap_thread = std::thread::Builder::new()
        .name("sayai-keytap".into())
        .spawn(move || tap_thread_main(tx, &ready_tx, &stop_for_thread));
    let tap_thread = match tap_thread {
        Ok(h) => h,
        Err(_) => {
            // `tx` moved into the failed spawn closure and was dropped with it: the worker ends.
            let _ = worker.join();
            return Err(internal("cannot start the keyboard tap thread"));
        }
    };

    match ready_rx.recv() {
        Ok(Ok(run_loop)) => Ok(HoldKeyListener {
            run_loop,
            stop,
            tap_thread: Some(tap_thread),
            worker: Some(worker),
        }),
        Ok(Err(e)) => {
            let _ = tap_thread.join();
            let _ = worker.join();
            Err(e)
        }
        Err(_) => {
            let _ = tap_thread.join();
            let _ = worker.join();
            Err(internal("keyboard tap thread exited early"))
        }
    }
}

fn tap_thread_main(
    tx: Sender<RawKey>,
    ready: &Sender<Result<CFRunLoop, SayAIError>>,
    stop: &AtomicBool,
) {
    let own_pid = i64::from(std::process::id());
    let tap = CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::ListenOnly,
        vec![
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::FlagsChanged,
            // Clicks and scrolling count as "other input" for a held hotkey.
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
            CGEventType::ScrollWheel,
        ],
        move |_proxy, etype, event| {
            let injected =
                event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID) == own_pid;
            if matches!(
                etype,
                CGEventType::LeftMouseDown
                    | CGEventType::RightMouseDown
                    | CGEventType::OtherMouseDown
                    | CGEventType::ScrollWheel
            ) {
                let _ = tx.send(RawKey {
                    key: super::MOUSE_INPUT,
                    down: true,
                    injected,
                });
                return CallbackResult::Keep;
            }
            let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u32;
            let down = match etype {
                CGEventType::KeyDown => true,
                CGEventType::KeyUp => false,
                CGEventType::FlagsChanged if is_modifier_keycode(keycode) => {
                    modifier_is_down(keycode, event.get_flags().bits())
                }
                // Other types, including "tap disabled" notices: nothing to forward.
                _ => return CallbackResult::Keep,
            };
            // Never block the system event stream: a dead worker just means no events.
            let _ = tx.send(RawKey {
                key: physical_key(keycode),
                down,
                injected,
            });
            CallbackResult::Keep
        },
    );
    let Ok(tap) = tap else {
        let _ = ready.send(Err(permission_error()));
        return;
    };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else {
        let _ = ready.send(Err(internal(
            "cannot attach the keyboard tap to a run loop",
        )));
        return;
    };
    let run_loop = CFRunLoop::get_current();
    // SAFETY: kCFRunLoopCommonModes is a constant CoreFoundation string.
    run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    let _ = ready.send(Ok(run_loop));

    // Wake regularly so a stop request is never missed.
    while !stop.load(Ordering::Acquire) {
        // SAFETY: kCFRunLoopDefaultMode is a constant CoreFoundation string.
        let mode = unsafe { kCFRunLoopDefaultMode };
        CFRunLoop::run_in_mode(mode, Duration::from_millis(250), false);
    }
    // Dropping `tap` invalidates it and its callback drops the sender, ending the worker.
}
