//! Text insertion into the focused app (ARCHITECTURE §9).
//!
//! The decision logic lives in [`Inserter`], generic over a [`Clipboard`] and a
//! [`Desktop`], so it is unit-tested with fakes. Only `windows.rs` and `macos.rs` touch the OS.

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

use std::collections::HashSet;

use sayai_core::domain::InsertOutcome;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::{InsertionMethod, InsertionSettings};

/// Longest text we type key-by-key; longer text is pasted (typing is slow and
/// easier to interrupt).
pub const MAX_TYPED_CHARS: usize = 2_000;

/// Identifies one insertion (the session id). A token is used at most once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InsertToken(pub String);

/// What the coordinator reports in `insertion_result`.
#[derive(Debug, Clone, PartialEq)]
pub struct InsertResult {
    pub outcome: InsertOutcome,
    /// Why text was not pasted or typed (shown to the user).
    pub error: Option<SayAIError>,
}

impl InsertResult {
    fn ok(outcome: InsertOutcome) -> Self {
        Self {
            outcome,
            error: None,
        }
    }
    fn with_error(outcome: InsertOutcome, code: ErrorCode, msg: &str) -> Self {
        Self {
            outcome,
            error: Some(SayAIError::new(code, msg)),
        }
    }
}

/// Anything the user might have on the clipboard that we can put back.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipSnapshot {
    Empty,
    Text(String),
    /// RGBA image: width, height, bytes.
    Image(usize, usize, Vec<u8>),
    /// Formats we can't restore (files, rich text only, …); left as overwritten.
    Unrestorable,
}

pub trait Clipboard {
    fn snapshot(&mut self) -> ClipSnapshot;
    fn set_text(&mut self, text: &str) -> Result<(), String>;
    fn get_text(&mut self) -> Option<String>;
    fn restore(&mut self, snapshot: ClipSnapshot) -> Result<(), String>;
}

/// Who owns the foreground window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreground {
    /// A normal app at our privilege level.
    Normal,
    /// One of Boop's own windows.
    SelfApp,
    /// An elevated (admin) app: Windows silently drops our input (UIPI).
    Elevated,
    /// No foreground window (desktop locked, switching).
    None,
}

/// Key combination that pastes (T-110).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteKeys {
    CtrlV,
    /// Terminals and some older apps paste on Shift+Insert but ignore Ctrl+V.
    ShiftInsert,
}

/// Classifies the frontmost app by process id (macOS: no elevated-app concept, so
/// there is no `Elevated` result).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn foreground_from_pid(frontmost: Option<u32>, own_pid: u32) -> Foreground {
    match frontmost {
        None => Foreground::None,
        Some(pid) if pid == own_pid => Foreground::SelfApp,
        Some(_) => Foreground::Normal,
    }
}

pub trait Desktop {
    fn foreground(&mut self) -> Foreground;
    /// Sends the paste shortcut to the focused window.
    fn send_paste(&mut self, keys: PasteKeys) -> Result<(), String>;
    fn type_text(&mut self, text: &str) -> Result<(), String>;
    fn sleep_ms(&mut self, ms: u32);
    /// Sends the copy shortcut (Ctrl+C / Cmd+C) to the focused window (Command mode).
    fn send_copy(&mut self) -> Result<(), String> {
        Err("copying the selection is not supported here".into())
    }
    /// Whether Ctrl, Alt, Shift or Win/Cmd is held down right now. A copy sent while the
    /// user still holds the hotkey's modifiers would arrive as e.g. Ctrl+Alt+C.
    fn modifiers_down(&mut self) -> bool {
        false
    }
}

/// Clipboard text that marks "nothing was copied" while probing for a selection.
const PROBE: &str = "\u{2063}boop-selection-probe\u{2063}";
/// How long to wait for the user to let go of the hotkey's modifiers.
const MODIFIER_WAIT_MS: u32 = 1_500;
/// How long the target app may take to put the selection on the clipboard.
const COPY_WAIT_MS: u32 = 600;
const POLL_MS: u32 = 20;

pub trait TextInserter {
    fn insert(&mut self, text: &str, token: InsertToken) -> InsertResult;
    /// Command mode: the text selected in the focused app, copied without changing the
    /// user's clipboard. `None` when nothing is selected or it can't be read.
    fn capture_selection(&mut self) -> Option<String> {
        None
    }
}

pub struct Inserter<C: Clipboard, D: Desktop> {
    clipboard: C,
    desktop: D,
    settings: InsertionSettings,
    used: HashSet<InsertToken>,
}

impl<C: Clipboard, D: Desktop> Inserter<C, D> {
    pub fn new(clipboard: C, desktop: D, settings: InsertionSettings) -> Self {
        Self {
            clipboard,
            desktop,
            settings,
            used: HashSet::new(),
        }
    }

    pub fn set_settings(&mut self, settings: InsertionSettings) {
        self.settings = settings;
    }

    fn copy_only(&mut self, text: &str, code: ErrorCode, msg: &str) -> InsertResult {
        match self.clipboard.set_text(text) {
            Ok(()) => InsertResult::with_error(InsertOutcome::CopiedOnly, code, msg),
            Err(_) => InsertResult::with_error(
                InsertOutcome::Failed,
                ErrorCode::TextInsertionBlocked,
                "Couldn't insert or copy the text. It is saved in History.",
            ),
        }
    }

    fn paste(&mut self, text: &str, keys: PasteKeys) -> Result<InsertResult, ()> {
        let snapshot = self
            .settings
            .restore_clipboard
            .then(|| self.clipboard.snapshot());
        self.clipboard.set_text(text).map_err(|_| ())?;
        // T-110: some apps need a moment after focus before they accept a paste.
        if self.settings.paste_delay_ms > 0 {
            self.desktop.sleep_ms(self.settings.paste_delay_ms.min(500));
        }
        if self.desktop.send_paste(keys).is_err() {
            return Err(());
        }
        self.desktop.sleep_ms(self.settings.paste_restore_delay_ms);
        if let Some(snap) = snapshot {
            // INS-02: if the clipboard changed during the delay, the user copied
            // something newer; keep it.
            if self.clipboard.get_text().as_deref() == Some(text) {
                // A failed restore only loses the old clipboard; the paste worked.
                let _ = self.clipboard.restore(snap);
            }
        }
        Ok(InsertResult::ok(InsertOutcome::Pasted))
    }

    fn type_out(&mut self, text: &str) -> Result<InsertResult, ()> {
        if text.chars().count() > MAX_TYPED_CHARS {
            return Err(());
        }
        self.desktop.type_text(text).map_err(|_| ())?;
        Ok(InsertResult::ok(InsertOutcome::Typed))
    }
}

impl<C: Clipboard, D: Desktop> Inserter<C, D> {
    /// Copies the selection: waits for the hotkey's modifiers to be released, puts a
    /// probe on the clipboard, sends Ctrl+C, waits for the clipboard to change, then
    /// puts the user's clipboard back.
    fn copy_selection(&mut self) -> Option<String> {
        let mut waited = 0;
        while self.desktop.modifiers_down() && waited < MODIFIER_WAIT_MS {
            self.desktop.sleep_ms(POLL_MS);
            waited += POLL_MS;
        }
        // Still held: a "copy" now would be Ctrl+Alt+C etc. — a different shortcut.
        if self.desktop.modifiers_down() {
            return None;
        }
        if self.desktop.foreground() != Foreground::Normal {
            return None;
        }
        let snapshot = self.clipboard.snapshot();
        self.clipboard.set_text(PROBE).ok()?;
        let mut copied = None;
        if self.desktop.send_copy().is_ok() {
            let mut waited = 0;
            while waited < COPY_WAIT_MS {
                self.desktop.sleep_ms(POLL_MS);
                waited += POLL_MS;
                match self.clipboard.get_text() {
                    Some(t) if t != PROBE => {
                        copied = Some(t);
                        break;
                    }
                    _ => {}
                }
            }
        }
        // A failed restore only loses the old clipboard; the selection is still read.
        let _ = self.clipboard.restore(snapshot);
        copied.filter(|t| !t.trim().is_empty())
    }
}

impl<C: Clipboard, D: Desktop> TextInserter for Inserter<C, D> {
    fn capture_selection(&mut self) -> Option<String> {
        self.copy_selection()
    }

    fn insert(&mut self, text: &str, token: InsertToken) -> InsertResult {
        // Idempotency: a retried finalize must never paste twice.
        if !self.used.insert(token) {
            return InsertResult::with_error(
                InsertOutcome::Failed,
                ErrorCode::Internal,
                "this transcript was already inserted",
            );
        }
        if text.trim().is_empty() {
            return InsertResult::ok(InsertOutcome::Failed);
        }
        match self.desktop.foreground() {
            Foreground::SelfApp => {
                return InsertResult::with_error(
                    InsertOutcome::SkippedSelfFocused,
                    ErrorCode::TextInsertionSelfFocused,
                    "Boop was focused, so the text is shown here instead.",
                )
            }
            Foreground::Elevated => {
                return self.copy_only(
                    text,
                    ErrorCode::TextInsertionBlocked,
                    "That app runs as administrator, so Boop can't type into it. Copied — press Ctrl+V.",
                )
            }
            Foreground::None => {
                return self.copy_only(
                    text,
                    ErrorCode::TextInsertionBlocked,
                    "No app was focused. Copied — press Ctrl+V.",
                )
            }
            Foreground::Normal => {}
        }

        let attempt = match self.settings.method {
            InsertionMethod::Paste => self
                .paste(text, PasteKeys::CtrlV)
                .or_else(|()| self.type_out(text)),
            InsertionMethod::ShiftInsert => self
                .paste(text, PasteKeys::ShiftInsert)
                .or_else(|()| self.type_out(text)),
            InsertionMethod::Type => self
                .type_out(text)
                .or_else(|()| self.paste(text, PasteKeys::CtrlV)),
        };
        attempt.unwrap_or_else(|()| {
            self.copy_only(
                text,
                ErrorCode::TextInsertionBlocked,
                "Couldn't type into that app. Copied — press Ctrl+V.",
            )
        })
    }
}

/// Records inserted text; for coordinator tests.
#[derive(Debug, Default)]
pub struct MockInserter {
    pub inserted: Vec<(String, InsertToken)>,
    /// Outcome to report (default `Pasted`).
    pub outcome: Option<InsertOutcome>,
    /// What `capture_selection` returns (Command mode).
    pub selection: Option<String>,
}

impl TextInserter for MockInserter {
    fn insert(&mut self, text: &str, token: InsertToken) -> InsertResult {
        if self.inserted.iter().any(|(_, t)| *t == token) {
            return InsertResult::with_error(
                InsertOutcome::Failed,
                ErrorCode::Internal,
                "this transcript was already inserted",
            );
        }
        self.inserted.push((text.to_string(), token));
        InsertResult::ok(self.outcome.unwrap_or(InsertOutcome::Pasted))
    }

    fn capture_selection(&mut self) -> Option<String> {
        self.selection.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Shared fake state so the fake desktop can simulate the user copying during
    /// the restore delay.
    #[derive(Debug, Default)]
    struct World {
        clipboard: Option<String>,
        log: Vec<String>,
        copy_during_delay: Option<String>,
        paste_fails: bool,
        type_fails: bool,
        clipboard_fails: bool,
        foreground: Option<Foreground>,
        /// What Ctrl+C copies (None: nothing selected, clipboard unchanged).
        selection: Option<String>,
        /// Polls of modifiers_down that still report "held".
        modifiers_held_polls: u32,
    }

    type Shared = Rc<RefCell<World>>;

    struct FakeClipboard(Shared);
    struct FakeDesktop(Shared);

    impl Clipboard for FakeClipboard {
        fn snapshot(&mut self) -> ClipSnapshot {
            match self.0.borrow().clipboard.clone() {
                Some(t) => ClipSnapshot::Text(t),
                None => ClipSnapshot::Empty,
            }
        }
        fn set_text(&mut self, text: &str) -> Result<(), String> {
            let mut w = self.0.borrow_mut();
            if w.clipboard_fails {
                return Err("locked".into());
            }
            w.clipboard = Some(text.to_string());
            Ok(())
        }
        fn get_text(&mut self) -> Option<String> {
            self.0.borrow().clipboard.clone()
        }
        fn restore(&mut self, snapshot: ClipSnapshot) -> Result<(), String> {
            let mut w = self.0.borrow_mut();
            w.log.push("restore".into());
            w.clipboard = match snapshot {
                ClipSnapshot::Text(t) => Some(t),
                _ => None,
            };
            Ok(())
        }
    }

    impl Desktop for FakeDesktop {
        fn foreground(&mut self) -> Foreground {
            self.0.borrow().foreground.unwrap_or(Foreground::Normal)
        }
        fn send_paste(&mut self, keys: PasteKeys) -> Result<(), String> {
            let mut w = self.0.borrow_mut();
            if w.paste_fails {
                return Err("SendInput failed".into());
            }
            let pasted = w.clipboard.clone().unwrap_or_default();
            let tag = if keys == PasteKeys::ShiftInsert {
                "shift-insert"
            } else {
                "paste"
            };
            w.log.push(format!("{tag}:{pasted}"));
            Ok(())
        }
        fn type_text(&mut self, text: &str) -> Result<(), String> {
            let mut w = self.0.borrow_mut();
            if w.type_fails {
                return Err("SendInput failed".into());
            }
            w.log.push(format!("type:{text}"));
            Ok(())
        }
        fn send_copy(&mut self) -> Result<(), String> {
            let mut w = self.0.borrow_mut();
            w.log.push("copy".into());
            if let Some(sel) = w.selection.clone() {
                w.clipboard = Some(sel);
            }
            Ok(())
        }
        fn modifiers_down(&mut self) -> bool {
            let mut w = self.0.borrow_mut();
            if w.modifiers_held_polls > 0 {
                w.modifiers_held_polls -= 1;
                w.log.push("held".into());
                return true;
            }
            false
        }
        fn sleep_ms(&mut self, ms: u32) {
            let mut w = self.0.borrow_mut();
            w.log.push(format!("sleep:{ms}"));
            if let Some(newer) = w.copy_during_delay.take() {
                w.clipboard = Some(newer);
            }
        }
    }

    fn settings(method: InsertionMethod) -> InsertionSettings {
        InsertionSettings {
            method,
            restore_clipboard: true,
            paste_restore_delay_ms: 400,
            paste_delay_ms: 0,
        }
    }

    fn setup(
        world: World,
        method: InsertionMethod,
    ) -> (Shared, Inserter<FakeClipboard, FakeDesktop>) {
        let w = Rc::new(RefCell::new(world));
        let ins = Inserter::new(
            FakeClipboard(Rc::clone(&w)),
            FakeDesktop(Rc::clone(&w)),
            settings(method),
        );
        (w, ins)
    }

    fn tok(s: &str) -> InsertToken {
        InsertToken(s.into())
    }

    #[test]
    fn paste_restores_previous_clipboard() {
        let (w, mut ins) = setup(
            World {
                clipboard: Some("old".into()),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        let r = ins.insert("hello", tok("s1"));
        assert_eq!(r, InsertResult::ok(InsertOutcome::Pasted));
        let w = w.borrow();
        assert_eq!(w.log, ["paste:hello", "sleep:400", "restore"]);
        assert_eq!(w.clipboard.as_deref(), Some("old"));
    }

    #[test]
    fn t110_shift_insert_and_delay_before_paste() {
        let (w, mut ins) = setup(World::default(), InsertionMethod::ShiftInsert);
        ins.set_settings(InsertionSettings {
            paste_delay_ms: 120,
            ..settings(InsertionMethod::ShiftInsert)
        });
        let r = ins.insert("hi", tok("s1"));
        assert_eq!(r, InsertResult::ok(InsertOutcome::Pasted));
        let w = w.borrow();
        assert_eq!(w.log[0], "sleep:120");
        assert_eq!(w.log[1], "shift-insert:hi");
    }

    #[test]
    fn ins_02_newer_clipboard_is_kept() {
        let (w, mut ins) = setup(
            World {
                clipboard: Some("old".into()),
                copy_during_delay: Some("user copied this".into()),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(
            ins.insert("hello", tok("s1")).outcome,
            InsertOutcome::Pasted
        );
        let w = w.borrow();
        assert!(!w.log.contains(&"restore".to_string()));
        assert_eq!(w.clipboard.as_deref(), Some("user copied this"));
    }

    #[test]
    fn no_restore_when_setting_off() {
        let (w, mut ins) = setup(
            World {
                clipboard: Some("old".into()),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        ins.set_settings(InsertionSettings {
            restore_clipboard: false,
            ..settings(InsertionMethod::Paste)
        });
        ins.insert("hello", tok("s1"));
        assert_eq!(w.borrow().clipboard.as_deref(), Some("hello"));
    }

    #[test]
    fn ins_03_self_focused_is_skipped() {
        let (w, mut ins) = setup(
            World {
                foreground: Some(Foreground::SelfApp),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        let r = ins.insert("hello", tok("s1"));
        assert_eq!(r.outcome, InsertOutcome::SkippedSelfFocused);
        assert_eq!(
            r.error.map(|e| e.code),
            Some(ErrorCode::TextInsertionSelfFocused)
        );
        assert!(w.borrow().log.is_empty());
        assert_eq!(w.borrow().clipboard, None);
    }

    #[test]
    fn ins_01_elevated_app_gets_copy_only() {
        let (w, mut ins) = setup(
            World {
                foreground: Some(Foreground::Elevated),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        let r = ins.insert("hello", tok("s1"));
        assert_eq!(r.outcome, InsertOutcome::CopiedOnly);
        assert_eq!(
            r.error.map(|e| e.code),
            Some(ErrorCode::TextInsertionBlocked)
        );
        assert!(w.borrow().log.is_empty(), "no keystrokes sent");
        assert_eq!(w.borrow().clipboard.as_deref(), Some("hello"));
    }

    #[test]
    fn paste_failure_falls_back_to_typing() {
        let (w, mut ins) = setup(
            World {
                paste_fails: true,
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(ins.insert("hi", tok("s1")).outcome, InsertOutcome::Typed);
        assert_eq!(w.borrow().log, ["type:hi"]);
    }

    #[test]
    fn everything_failing_leaves_text_copied() {
        let (w, mut ins) = setup(
            World {
                paste_fails: true,
                type_fails: true,
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        let r = ins.insert("hi", tok("s1"));
        assert_eq!(r.outcome, InsertOutcome::CopiedOnly);
        assert_eq!(w.borrow().clipboard.as_deref(), Some("hi"));
    }

    #[test]
    fn clipboard_unavailable_and_typing_fails_is_failed() {
        let (_w, mut ins) = setup(
            World {
                clipboard_fails: true,
                type_fails: true,
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(ins.insert("hi", tok("s1")).outcome, InsertOutcome::Failed);
    }

    #[test]
    fn type_method_types_short_text() {
        let (w, mut ins) = setup(World::default(), InsertionMethod::Type);
        assert_eq!(ins.insert("short", tok("s1")).outcome, InsertOutcome::Typed);
        assert_eq!(w.borrow().log, ["type:short"]);
    }

    #[test]
    fn type_method_pastes_long_text() {
        let (_w, mut ins) = setup(World::default(), InsertionMethod::Type);
        let long = "a".repeat(MAX_TYPED_CHARS + 1);
        assert_eq!(ins.insert(&long, tok("s1")).outcome, InsertOutcome::Pasted);
    }

    #[test]
    fn same_token_inserts_once() {
        let (w, mut ins) = setup(World::default(), InsertionMethod::Paste);
        assert_eq!(ins.insert("hi", tok("s1")).outcome, InsertOutcome::Pasted);
        let again = ins.insert("hi", tok("s1"));
        assert_eq!(again.outcome, InsertOutcome::Failed);
        let pastes = w
            .borrow()
            .log
            .iter()
            .filter(|l| l.starts_with("paste"))
            .count();
        assert_eq!(pastes, 1);
        assert_eq!(ins.insert("hi", tok("s2")).outcome, InsertOutcome::Pasted);
    }

    #[test]
    fn blank_text_sends_nothing() {
        let (w, mut ins) = setup(World::default(), InsertionMethod::Paste);
        ins.insert("   ", tok("s1"));
        assert!(w.borrow().log.is_empty());
    }

    #[test]
    fn foreground_from_pid_classifies() {
        assert_eq!(foreground_from_pid(None, 7), Foreground::None);
        assert_eq!(foreground_from_pid(Some(7), 7), Foreground::SelfApp);
        assert_eq!(foreground_from_pid(Some(8), 7), Foreground::Normal);
    }

    #[test]
    fn mock_inserter_records_and_dedupes() {
        let mut m = MockInserter::default();
        assert_eq!(m.insert("a", tok("s1")).outcome, InsertOutcome::Pasted);
        assert_eq!(m.insert("a", tok("s1")).outcome, InsertOutcome::Failed);
        assert_eq!(m.inserted.len(), 1);
    }

    #[test]
    fn selection_is_copied_after_modifiers_and_clipboard_is_restored() {
        let (w, mut ins) = setup(
            World {
                clipboard: Some("old clipboard".into()),
                selection: Some("Long selected paragraph".into()),
                modifiers_held_polls: 2,
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(
            ins.capture_selection().as_deref(),
            Some("Long selected paragraph")
        );
        let log = w.borrow().log.clone();
        let copy_at = log.iter().position(|l| l == "copy").unwrap();
        let last_held = log.iter().rposition(|l| l == "held").unwrap();
        assert!(
            last_held < copy_at,
            "copy only after the keys are up: {log:?}"
        );
        assert_eq!(w.borrow().clipboard.as_deref(), Some("old clipboard"));
    }

    #[test]
    fn no_selection_gives_none_and_keeps_the_clipboard() {
        let (w, mut ins) = setup(
            World {
                clipboard: Some("keep me".into()),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(ins.capture_selection(), None);
        assert_eq!(w.borrow().clipboard.as_deref(), Some("keep me"));
        // Whitespace-only selections count as nothing.
        w.borrow_mut().selection = Some("  \n ".into());
        assert_eq!(ins.capture_selection(), None);
    }

    #[test]
    fn selection_is_not_read_from_boop_itself() {
        let (w, mut ins) = setup(
            World {
                selection: Some("x".into()),
                foreground: Some(Foreground::SelfApp),
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(ins.capture_selection(), None);
        assert!(!w.borrow().log.iter().any(|l| l == "copy"));
    }

    #[test]
    fn no_copy_while_the_hotkey_modifiers_are_still_held() {
        let (w, mut ins) = setup(
            World {
                selection: Some("x".into()),
                modifiers_held_polls: 10_000,
                ..World::default()
            },
            InsertionMethod::Paste,
        );
        assert_eq!(ins.capture_selection(), None);
        assert!(!w.borrow().log.iter().any(|l| l == "copy"));
    }
}
