//! `WH_KEYBOARD_LL` hook thread for hold-keys.
//!
//! Several listeners can run at once (Caps Lock for dictation, Ctrl for Command mode):
//! one hook is installed for the first and removed after the last; it forwards every
//! key event to each listener, and each runs its own detector.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread::JoinHandle;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::hold_key::HoldOutput;
use sayai_core::hotkey::Modifier;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CAPITAL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
    KBDLLHOOKSTRUCT, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_QUIT,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
};

use super::keymap::{is_injected, physical_key, should_suppress};
use super::{run_detector, HoldKeyConfig, RawKey};

/// The listeners the hook forwards to, and the hook thread while any exist. The hook
/// proc has no user pointer, so this is global.
struct Hub {
    next_id: u64,
    /// (listener id, its detector's channel, whether its trigger is Caps Lock).
    listeners: Vec<(u64, Sender<RawKey>, bool)>,
    /// (thread id, handle) of the hook thread.
    hook: Option<(u32, JoinHandle<()>)>,
}

static HUB: Mutex<Hub> = Mutex::new(Hub {
    next_id: 0,
    listeners: Vec::new(),
    hook: None,
});

/// Set while a listener's trigger is Caps Lock: the hook then blocks physical Caps
/// Lock events (a hold must not toggle capitals; taps are replayed).
static CAPS_IS_TRIGGER: AtomicBool = AtomicBool::new(false);

fn refresh_caps(hub: &Hub) {
    let caps = hub.listeners.iter().any(|(_, _, caps)| *caps);
    CAPS_IS_TRIGGER.store(caps, Ordering::Release);
}

/// Runs while alive; dropping it stops its detector, and the hook with the last one.
pub struct HoldKeyListener {
    id: u64,
    worker: Option<JoinHandle<()>>,
}

impl Drop for HoldKeyListener {
    fn drop(&mut self) {
        let hook = {
            let Ok(mut hub) = HUB.lock() else { return };
            // Dropping our sender ends the worker's recv loop.
            hub.listeners.retain(|(id, _, _)| *id != self.id);
            refresh_caps(&hub);
            if hub.listeners.is_empty() {
                hub.hook.take()
            } else {
                None
            }
        };
        if let Some((thread_id, handle)) = hook {
            // SAFETY: posting WM_QUIT to a thread id we created; harmless if it exited.
            unsafe {
                PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
            }
            // Panics in these threads have already been reported; nothing to recover.
            let _ = handle.join();
        }
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}

fn internal(msg: &str) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, msg)
}

pub(super) fn start(
    config: HoldKeyConfig,
    mut on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<HoldKeyListener, SayAIError> {
    let (tx, rx) = mpsc::channel::<RawKey>();
    let caps = config.key == Modifier::CapsLock;
    let mut hub = HUB.lock().map_err(|_| internal("hotkey state poisoned"))?;

    // The shared hook: installed with the first listener.
    if hub.hook.is_none() {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, SayAIError>>();
        let hook_thread = std::thread::Builder::new()
            .name("sayai-keyhook".into())
            .spawn(move || hook_thread_main(&ready_tx))
            .map_err(|_| internal("cannot start the keyboard hook thread"))?;
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => hub.hook = Some((thread_id, hook_thread)),
            Ok(Err(e)) => {
                let _ = hook_thread.join();
                return Err(e);
            }
            Err(_) => return Err(internal("keyboard hook thread exited early")),
        }
    }

    let id = hub.next_id;
    hub.next_id += 1;
    hub.listeners.push((id, tx, caps));
    refresh_caps(&hub);
    drop(hub);

    let worker = std::thread::Builder::new()
        .name("sayai-holdkey".into())
        .spawn(move || {
            run_detector(config, &rx, &mut |out| {
                // The hook blocked the real Caps Lock, so a quick tap is replayed to
                // keep the normal toggle working.
                if caps && out == HoldOutput::Tap {
                    replay_caps_lock_tap();
                }
                on_event(out);
            });
        })
        .map_err(|_| {
            // Unregister (and stop the hook if we were the only listener).
            drop(HoldKeyListener { id, worker: None });
            internal("cannot start the hotkey worker")
        })?;
    Ok(HoldKeyListener {
        id,
        worker: Some(worker),
    })
}

fn hook_thread_main(ready: &Sender<Result<u32, SayAIError>>) {
    // SAFETY: plain Win32 calls on this thread; the hook proc is a valid `extern "system"` fn
    // and a null module handle is allowed for low-level hooks.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), null_mut(), 0) };
    if hook.is_null() {
        let _ = ready.send(Err(internal("Windows refused the keyboard hook")));
        return;
    }
    // Mouse clicks and wheel turns count as "other input" for a held hotkey (Ctrl+click
    // must not start Command mode). Optional: without it, keys still work.
    // SAFETY: as above, a valid `extern "system"` proc and a null module handle.
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), null_mut(), 0) };
    // SAFETY: always valid.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    // SAFETY: MSG is plain data; GetMessageW fills it. Loop ends on WM_QUIT (0) or error (-1).
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
        if !mouse.is_null() {
            UnhookWindowsHookEx(mouse);
        }
        UnhookWindowsHookEx(hook);
    }
}

/// Sends a synthetic Caps Lock press+release. It carries the injected flag, so our
/// hook lets it through and the detector ignores it.
fn replay_caps_lock_tap() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_CAPITAL,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(0), key(KEYEVENTF_KEYUP)];
    // SAFETY: valid array of fully initialised INPUT structs and the correct size.
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

/// Forwards mouse button presses and wheel turns (not moves) to the listeners.
unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            wparam as u32,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_MOUSEWHEEL
                | WM_MOUSEHWHEEL
        )
    {
        // SAFETY: for WH_MOUSE_LL with code >= 0, lparam points to an MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let event = RawKey {
            key: super::MOUSE_INPUT,
            down: true,
            // Our own "click" voice action is injected: it must not cancel anything.
            injected: info.flags & LLMHF_INJECTED != 0,
        };
        // try_lock: never block the system mouse.
        if let Ok(hub) = HUB.try_lock() {
            for (_, tx, _) in &hub.listeners {
                let _ = tx.send(event);
            }
        }
    }
    // SAFETY: forwarding the unmodified arguments to the next hook.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if down || up {
            // SAFETY: for WH_KEYBOARD_LL with code >= 0, lparam points to a KBDLLHOOKSTRUCT.
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let event = RawKey {
                key: physical_key(kb.vkCode, kb.flags),
                down,
                injected: is_injected(kb.flags),
            };
            // try_lock: never block the system keyboard; contention only happens during start/stop.
            if let Ok(hub) = HUB.try_lock() {
                for (_, tx, _) in &hub.listeners {
                    let _ = tx.send(event);
                }
            }
            if should_suppress(
                event.key,
                event.injected,
                CAPS_IS_TRIGGER.load(Ordering::Acquire),
            ) {
                return 1; // blocked: Windows never sees this Caps Lock event
            }
        }
    }
    // Every other key passes through untouched: Ctrl etc. keep working everywhere.
    // SAFETY: forwarding the unmodified arguments to the next hook.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_core::hotkey::Side;

    fn config(key: Modifier) -> HoldKeyConfig {
        HoldKeyConfig {
            key,
            side: Side::Any,
            hold_ms: 300,
            cancel_on_other_key: false,
        }
    }

    /// Dictation (Caps Lock) and Command mode (Ctrl) listen at the same time on one hook.
    #[test]
    fn two_listeners_share_one_hook() {
        let caps = start(config(Modifier::CapsLock), |_| {}).expect("first listener");
        let ctrl = start(config(Modifier::Ctrl), |_| {}).expect("second listener");
        {
            let hub = HUB.lock().unwrap();
            assert_eq!(hub.listeners.len(), 2);
            assert!(hub.hook.is_some());
        }
        assert!(CAPS_IS_TRIGGER.load(Ordering::Acquire));
        drop(caps);
        // Caps Lock is no longer blocked once its listener is gone; the hook stays.
        assert!(!CAPS_IS_TRIGGER.load(Ordering::Acquire));
        assert!(HUB.lock().unwrap().hook.is_some());
        drop(ctrl);
        let hub = HUB.lock().unwrap();
        assert!(hub.listeners.is_empty());
        assert!(hub.hook.is_none(), "the hook goes with the last listener");
    }
}
