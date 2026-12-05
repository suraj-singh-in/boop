//! Windows clipboard (arboard), input (enigo) and foreground checks (Win32).

use std::borrow::Cow;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::InsertionSettings;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{ClipSnapshot, Clipboard, Desktop, Foreground, Inserter, PasteKeys};

pub type WindowsInserter = Inserter<WindowsClipboard, WindowsDesktop>;

/// Builds the real inserter. Fails only if the clipboard can't be opened at all.
pub fn windows_inserter(settings: InsertionSettings) -> Result<WindowsInserter, SayAIError> {
    let clipboard = arboard::Clipboard::new().map_err(|e| {
        SayAIError::new(
            ErrorCode::TextInsertionBlocked,
            format!("clipboard unavailable: {e}"),
        )
    })?;
    Ok(Inserter::new(
        WindowsClipboard(clipboard),
        WindowsDesktop {
            self_elevated: process_is_elevated(None),
        },
        settings,
    ))
}

pub struct WindowsClipboard(arboard::Clipboard);

impl Clipboard for WindowsClipboard {
    fn snapshot(&mut self) -> ClipSnapshot {
        if let Ok(t) = self.0.get_text() {
            return ClipSnapshot::Text(t);
        }
        if let Ok(img) = self.0.get_image() {
            return ClipSnapshot::Image(img.width, img.height, img.bytes.into_owned());
        }
        // Empty, or a format arboard can't read (files, rich text): we can't tell
        // them apart portably, so treat both as "nothing to restore".
        ClipSnapshot::Unrestorable
    }

    fn set_text(&mut self, text: &str) -> Result<(), String> {
        self.0.set_text(text).map_err(|e| e.to_string())
    }

    fn get_text(&mut self) -> Option<String> {
        self.0.get_text().ok()
    }

    fn restore(&mut self, snapshot: ClipSnapshot) -> Result<(), String> {
        match snapshot {
            ClipSnapshot::Text(t) => self.0.set_text(t),
            ClipSnapshot::Image(width, height, bytes) => self.0.set_image(arboard::ImageData {
                width,
                height,
                bytes: Cow::Owned(bytes),
            }),
            ClipSnapshot::Empty => self.0.clear(),
            // Leave our text rather than wiping something we couldn't read.
            ClipSnapshot::Unrestorable => Ok(()),
        }
        .map_err(|e| e.to_string())
    }
}

pub struct WindowsDesktop {
    /// An elevated Boop may type into elevated apps.
    self_elevated: bool,
}

impl WindowsDesktop {
    fn enigo() -> Result<Enigo, String> {
        Enigo::new(&Settings::default()).map_err(|e| e.to_string())
    }
}

impl Desktop for WindowsDesktop {
    fn foreground(&mut self) -> Foreground {
        // SAFETY: plain Win32 queries with valid out-pointers.
        let (hwnd, pid) = unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0_u32;
            if !hwnd.is_null() {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
            (hwnd, pid)
        };
        if hwnd.is_null() || pid == 0 {
            Foreground::None
        } else if pid == std::process::id() {
            Foreground::SelfApp
        } else if !self.self_elevated && process_is_elevated(Some(pid)) {
            Foreground::Elevated
        } else {
            Foreground::Normal
        }
    }

    fn send_paste(&mut self, keys: PasteKeys) -> Result<(), String> {
        let mut e = Self::enigo()?;
        let (modifier, key) = match keys {
            PasteKeys::CtrlV => (Key::Control, Key::Unicode('v')),
            PasteKeys::ShiftInsert => (Key::Shift, Key::Insert),
        };
        e.key(modifier, Direction::Press)
            .map_err(|x| x.to_string())?;
        let v = e.key(key, Direction::Click).map_err(|x| x.to_string());
        // Always release the modifier, even if the key failed, so it never sticks down.
        let up = e
            .key(modifier, Direction::Release)
            .map_err(|x| x.to_string());
        v.and(up)
    }

    fn type_text(&mut self, text: &str) -> Result<(), String> {
        Self::enigo()?.text(text).map_err(|e| e.to_string())
    }

    fn sleep_ms(&mut self, ms: u32) {
        std::thread::sleep(Duration::from_millis(u64::from(ms)));
    }

    fn send_copy(&mut self) -> Result<(), String> {
        let mut e = Self::enigo()?;
        e.key(Key::Control, Direction::Press)
            .map_err(|x| x.to_string())?;
        let c = e
            .key(Key::Unicode('c'), Direction::Click)
            .map_err(|x| x.to_string());
        // Always release Ctrl, even if C failed, so it never sticks down.
        let up = e
            .key(Key::Control, Direction::Release)
            .map_err(|x| x.to_string());
        c.and(up)
    }

    fn modifiers_down(&mut self) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        };
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|vk| {
                // SAFETY: GetAsyncKeyState only reads global key state; any key code is valid.
                let state = unsafe { GetAsyncKeyState(i32::from(*vk)) };
                // The high (sign) bit means "down now".
                state < 0
            })
    }
}

/// Whether a process (or ours, for `None`) runs elevated. A token we may not even
/// query belongs to a higher-integrity process, which counts as elevated.
fn process_is_elevated(pid: Option<u32>) -> bool {
    // SAFETY: handles are checked for null and closed exactly once; the out-buffer
    // is a properly sized TOKEN_ELEVATION.
    unsafe {
        let process: HANDLE = match pid {
            Some(pid) => OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid),
            None => GetCurrentProcess(),
        };
        if process.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut token: HANDLE = null_mut();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token) != 0;
        let denied = !opened && GetLastError() == ERROR_ACCESS_DENIED;
        if pid.is_some() {
            CloseHandle(process);
        }
        if !opened {
            return denied;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0_u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast::<c_void>(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        ) != 0;
        CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reads only; no input is sent and the clipboard is untouched.
    #[test]
    fn own_process_is_judged_the_same_by_handle_and_by_pid() {
        assert_eq!(
            process_is_elevated(None),
            process_is_elevated(Some(std::process::id()))
        );
    }
}
