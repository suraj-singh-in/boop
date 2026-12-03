//! `WH_KEYBOARD_LL` hook thread for hold-keys.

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
    KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

use super::keymap::{is_injected, physical_key, should_suppress};
use super::{run_detector, HoldKeyConfig, RawKey};

/// Where the hook callback forwards events. The hook proc has no user pointer, so
/// this is global; it also enforces one listener at a time.
static SENDER: Mutex<Option<Sender<RawKey>>> = Mutex::new(None);

/// Set while Caps Lock is the trigger: the hook then blocks physical Caps Lock
/// events (a hold must not toggle capitals; taps are replayed).
static CAPS_IS_TRIGGER: AtomicBool = AtomicBool::new(false);

/// Runs while alive; dropping it removes the hook and stops both threads.
pub struct HoldKeyListener {
    hook_thread_id: u32,
    hook_thread: Option<JoinHandle<()>>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for HoldKeyListener {
    fn drop(&mut self) {
        // SAFETY: posting WM_QUIT to a thread id we created; harmless if it already exited.
        unsafe {
            PostThreadMessageW(self.hook_thread_id, WM_QUIT, 0, 0);
        }
        // Panics in these threads have already been reported; nothing to recover.
        if let Some(h) = self.hook_thread.take() {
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

pub(super) fn start(
    config: HoldKeyConfig,
    mut on_event: impl FnMut(HoldOutput) + Send + 'static,
) -> Result<HoldKeyListener, SayAIError> {
    let (tx, rx) = mpsc::channel::<RawKey>();
    {
        let mut slot = SENDER
            .lock()
            .map_err(|_| internal("hotkey state poisoned"))?;
        if slot.is_some() {
            return Err(internal("a hold-key listener is already running"));
        }
        *slot = Some(tx);
    }
    let caps = config.key == Modifier::CapsLock;
    CAPS_IS_TRIGGER.store(caps, Ordering::Release);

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
        .map_err(|_| internal("cannot start the hotkey worker"))?;

    let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, SayAIError>>();
    let hook_thread = std::thread::Builder::new()
        .name("sayai-keyhook".into())
        .spawn(move || hook_thread_main(&ready_tx))
        .map_err(|_| internal("cannot start the keyboard hook thread"))?;

    match ready_rx.recv() {
        Ok(Ok(hook_thread_id)) => Ok(HoldKeyListener {
            hook_thread_id,
            hook_thread: Some(hook_thread),
            worker: Some(worker),
        }),
        Ok(Err(e)) => {
            let _ = hook_thread.join();
            let _ = worker.join();
            Err(e)
        }
        Err(_) => Err(internal("keyboard hook thread exited early")),
    }
}

fn hook_thread_main(ready: &Sender<Result<u32, SayAIError>>) {
    // SAFETY: plain Win32 calls on this thread; the hook proc is a valid `extern "system"` fn
    // and a null module handle is allowed for low-level hooks.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), null_mut(), 0) };
    if hook.is_null() {
        clear_sender();
        let _ = ready.send(Err(internal("Windows refused the keyboard hook")));
        return;
    }
    // SAFETY: always valid.
    let _ = ready.send(Ok(unsafe { GetCurrentThreadId() }));

    // SAFETY: MSG is plain data; GetMessageW fills it. Loop ends on WM_QUIT (0) or error (-1).
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
        UnhookWindowsHookEx(hook);
    }
    // Dropping the sender ends the worker's recv loop.
    clear_sender();
}

fn clear_sender() {
    // Stop blocking Caps Lock first, so the key works again the moment we stop.
    CAPS_IS_TRIGGER.store(false, Ordering::Release);
    if let Ok(mut slot) = SENDER.lock() {
        *slot = None;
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
            if let Ok(slot) = SENDER.try_lock() {
                if let Some(tx) = slot.as_ref() {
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
