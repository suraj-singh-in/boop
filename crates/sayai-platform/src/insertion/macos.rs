//! macOS clipboard (arboard), input (enigo, Cmd+V) and frontmost-app check (NSWorkspace).
//!
//! Sending keys needs the Accessibility permission; without it macOS silently drops
//! the events, so a paste "succeeds" but nothing appears. Onboarding checks the
//! permission through `permissions::mac_permissions`.

use std::borrow::Cow;
use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use objc2_app_kit::NSWorkspace;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::InsertionSettings;

use super::{
    foreground_from_pid, ClipSnapshot, Clipboard, Desktop, Foreground, Inserter, PasteKeys,
};

pub type MacInserter = Inserter<MacClipboard, MacDesktop>;

/// Builds the real inserter. Fails only if the clipboard can't be opened at all.
pub fn macos_inserter(settings: InsertionSettings) -> Result<MacInserter, SayAIError> {
    let clipboard = arboard::Clipboard::new().map_err(|e| {
        SayAIError::new(
            ErrorCode::TextInsertionBlocked,
            format!("clipboard unavailable: {e}"),
        )
    })?;
    Ok(Inserter::new(MacClipboard(clipboard), MacDesktop, settings))
}

pub struct MacClipboard(arboard::Clipboard);

impl Clipboard for MacClipboard {
    fn snapshot(&mut self) -> ClipSnapshot {
        if let Ok(t) = self.0.get_text() {
            return ClipSnapshot::Text(t);
        }
        if let Ok(img) = self.0.get_image() {
            return ClipSnapshot::Image(img.width, img.height, img.bytes.into_owned());
        }
        // Empty, or a format arboard can't read (files, rich text): not told apart.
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

pub struct MacDesktop;

impl MacDesktop {
    fn enigo() -> Result<Enigo, String> {
        Enigo::new(&Settings::default()).map_err(|e| e.to_string())
    }
}

impl Desktop for MacDesktop {
    fn foreground(&mut self) -> Foreground {
        let frontmost = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| u32::try_from(app.processIdentifier()).ok());
        foreground_from_pid(frontmost, std::process::id())
    }

    /// Both paste options send Cmd+V: macOS has no Shift+Insert paste.
    fn send_paste(&mut self, _keys: PasteKeys) -> Result<(), String> {
        let mut e = Self::enigo()?;
        e.key(Key::Meta, Direction::Press)
            .map_err(|x| x.to_string())?;
        let v = e
            .key(Key::Unicode('v'), Direction::Click)
            .map_err(|x| x.to_string());
        let up = e
            .key(Key::Meta, Direction::Release)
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
        // No modifier-state check on macOS yet: give the user a moment to let go of
        // the hotkey so Cmd+C isn't combined with it.
        std::thread::sleep(Duration::from_millis(250));
        let mut e = Self::enigo()?;
        e.key(Key::Meta, Direction::Press)
            .map_err(|x| x.to_string())?;
        let c = e
            .key(Key::Unicode('c'), Direction::Click)
            .map_err(|x| x.to_string());
        let up = e
            .key(Key::Meta, Direction::Release)
            .map_err(|x| x.to_string());
        c.and(up)
    }
}
