//! Performs voice-control actions (ADR-020): keys, typing, scrolling, clicks and app
//! launching. Nothing here runs a shell; apps open only from the OS's own app list.

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::voice_control::{ComputerAction, NamedShortcut, VoiceKey, VoiceModifier};

pub mod apps;
#[cfg(any(windows, target_os = "macos"))]
mod input;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// Performs one [`ComputerAction`] on this computer.
pub trait ComputerControl: Send {
    /// Returns a short user-facing summary, e.g. "Opened Google Chrome".
    fn perform(&mut self, action: &ComputerAction) -> Result<String, SayAIError>;
}

/// The real implementation for this OS.
pub fn system_control() -> Box<dyn ComputerControl> {
    #[cfg(windows)]
    return Box::new(windows::WindowsControl);
    #[cfg(target_os = "macos")]
    return Box::new(macos::MacControl);
    #[cfg(not(any(windows, target_os = "macos")))]
    return Box::new(Unsupported);
}

#[cfg(not(any(windows, target_os = "macos")))]
struct Unsupported;

#[cfg(not(any(windows, target_os = "macos")))]
impl ComputerControl for Unsupported {
    fn perform(&mut self, _: &ComputerAction) -> Result<String, SayAIError> {
        Err(SayAIError::new(
            ErrorCode::Internal,
            "Voice control isn't available on this system yet.",
        ))
    }
}

/// Records actions instead of performing them, for tests elsewhere.
#[derive(Debug, Default)]
pub struct MockControl {
    pub performed: Vec<ComputerAction>,
}

impl ComputerControl for MockControl {
    fn perform(&mut self, action: &ComputerAction) -> Result<String, SayAIError> {
        self.performed.push(action.clone());
        Ok("Done".to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
}

/// A key plus the modifiers held while it is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub modifiers: Vec<VoiceModifier>,
    pub key: VoiceKey,
}

fn chord(modifiers: &[VoiceModifier], key: VoiceKey) -> Chord {
    Chord {
        modifiers: modifiers.to_vec(),
        key,
    }
}

/// The key chord that performs a named shortcut on `os`.
pub fn chord_for(shortcut: NamedShortcut, os: Os) -> Chord {
    use NamedShortcut as S;
    use VoiceModifier::{Alt, Ctrl, Meta, Shift};
    let c = VoiceKey::Char;
    // Command on macOS, Control on Windows, for the shortcuts that are otherwise the same.
    let cmd = match os {
        Os::Windows => Ctrl,
        Os::MacOs => Meta,
    };
    match (shortcut, os) {
        (S::Copy, _) => chord(&[cmd], c('c')),
        (S::Cut, _) => chord(&[cmd], c('x')),
        (S::Paste, _) => chord(&[cmd], c('v')),
        (S::Undo, _) => chord(&[cmd], c('z')),
        (S::SelectAll, _) => chord(&[cmd], c('a')),
        (S::Save, _) => chord(&[cmd], c('s')),
        (S::Find, _) => chord(&[cmd], c('f')),
        (S::NewTab, _) => chord(&[cmd], c('t')),
        (S::CloseTab, _) => chord(&[cmd], c('w')),
        (S::ReopenTab, _) => chord(&[cmd, Shift], c('t')),
        (S::ZoomIn, _) => chord(&[cmd], c('=')),
        (S::ZoomOut, _) => chord(&[cmd], c('-')),
        (S::Redo, Os::Windows) => chord(&[Ctrl], c('y')),
        (S::Redo, Os::MacOs) => chord(&[Meta, Shift], c('z')),
        (S::NextTab, _) => chord(&[Ctrl], VoiceKey::Tab),
        (S::PreviousTab, _) => chord(&[Ctrl, Shift], VoiceKey::Tab),
        (S::Back, Os::Windows) => chord(&[Alt], VoiceKey::Left),
        (S::Back, Os::MacOs) => chord(&[Meta], c('[')),
        (S::Forward, Os::Windows) => chord(&[Alt], VoiceKey::Right),
        (S::Forward, Os::MacOs) => chord(&[Meta], c(']')),
        (S::Refresh, Os::Windows) => chord(&[], VoiceKey::F(5)),
        (S::Refresh, Os::MacOs) => chord(&[Meta], c('r')),
        (S::CloseWindow, Os::Windows) => chord(&[Alt], VoiceKey::F(4)),
        // Cmd+W, not Cmd+Q: closing a window must never quit the whole app.
        (S::CloseWindow, Os::MacOs) => chord(&[Meta], c('w')),
        (S::Minimize, Os::Windows) => chord(&[Meta], VoiceKey::Down),
        (S::Minimize, Os::MacOs) => chord(&[Meta], c('m')),
        (S::Maximize, Os::Windows) => chord(&[Meta], VoiceKey::Up),
        // Full screen; macOS has no true maximize shortcut.
        (S::Maximize, Os::MacOs) => chord(&[Ctrl, Meta], c('f')),
        (S::SwitchWindow, Os::Windows) => chord(&[Alt], VoiceKey::Tab),
        (S::SwitchWindow, Os::MacOs) => chord(&[Meta], VoiceKey::Tab),
        (S::ShowDesktop, Os::Windows) => chord(&[Meta], c('d')),
        // F11 is macOS's default "Show Desktop"; users who remapped it will see no effect.
        (S::ShowDesktop, Os::MacOs) => chord(&[], VoiceKey::F(11)),
    }
}

/// Short past-tense label for a shortcut, for the confirmation message.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn shortcut_label(shortcut: NamedShortcut) -> &'static str {
    use NamedShortcut as S;
    match shortcut {
        S::Copy => "Copied",
        S::Cut => "Cut",
        S::Paste => "Pasted",
        S::Undo => "Undid the last change",
        S::Redo => "Redid the change",
        S::SelectAll => "Selected all",
        S::Save => "Saved",
        S::Find => "Opened find",
        S::NewTab => "Opened a new tab",
        S::CloseTab => "Closed the tab",
        S::ReopenTab => "Reopened the closed tab",
        S::NextTab => "Switched to the next tab",
        S::PreviousTab => "Switched to the previous tab",
        S::Back => "Went back",
        S::Forward => "Went forward",
        S::Refresh => "Refreshed",
        S::CloseWindow => "Closed the window",
        S::Minimize => "Minimized the window",
        S::Maximize => "Maximized the window",
        S::SwitchWindow => "Switched window",
        S::ShowDesktop => "Showed the desktop",
        S::ZoomIn => "Zoomed in",
        S::ZoomOut => "Zoomed out",
    }
}

/// Rejects out-of-range actions before anything touches the keyboard or mouse.
// TODO: replace with `sayai_core::voice_control::validate` once the parser agent adds it.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn validate_action(action: &ComputerAction) -> Result<(), SayAIError> {
    let bad = |msg: &str| Err(SayAIError::new(ErrorCode::SettingsInvalid, msg));
    match action {
        ComputerAction::PressKey { times, key, .. } => {
            if !(1..=20).contains(times) {
                return bad("Couldn't press the key: the repeat count must be between 1 and 20.");
            }
            if matches!(key, VoiceKey::F(n) if !(1..=12).contains(n)) {
                return bad("Couldn't press the key: function keys go from F1 to F12.");
            }
            Ok(())
        }
        ComputerAction::Scroll { amount, .. } if !(1..=50).contains(amount) => {
            bad("Couldn't scroll: the amount must be between 1 and 50.")
        }
        ComputerAction::Type { text } if text.is_empty() => bad("There was no text to type."),
        ComputerAction::OpenApp { name } if name.trim().is_empty() => {
            bad("Couldn't open an app: no app name was given.")
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sayai_core::voice_control::ScrollDirection;

    #[test]
    fn windows_table_has_expected_chords() {
        let w = |s| chord_for(s, Os::Windows);
        assert_eq!(
            w(NamedShortcut::Copy),
            chord(&[VoiceModifier::Ctrl], VoiceKey::Char('c'))
        );
        assert_eq!(
            w(NamedShortcut::ReopenTab),
            chord(
                &[VoiceModifier::Ctrl, VoiceModifier::Shift],
                VoiceKey::Char('t')
            )
        );
        assert_eq!(w(NamedShortcut::Refresh), chord(&[], VoiceKey::F(5)));
        assert_eq!(
            w(NamedShortcut::CloseWindow),
            chord(&[VoiceModifier::Alt], VoiceKey::F(4))
        );
        assert_eq!(
            w(NamedShortcut::Minimize),
            chord(&[VoiceModifier::Meta], VoiceKey::Down)
        );
        assert_eq!(
            w(NamedShortcut::Redo),
            chord(&[VoiceModifier::Ctrl], VoiceKey::Char('y'))
        );
        assert_eq!(
            w(NamedShortcut::Back),
            chord(&[VoiceModifier::Alt], VoiceKey::Left)
        );
    }

    #[test]
    fn macos_table_uses_command() {
        let m = |s| chord_for(s, Os::MacOs);
        assert_eq!(
            m(NamedShortcut::Paste),
            chord(&[VoiceModifier::Meta], VoiceKey::Char('v'))
        );
        assert_eq!(
            m(NamedShortcut::Redo),
            chord(
                &[VoiceModifier::Meta, VoiceModifier::Shift],
                VoiceKey::Char('z')
            )
        );
        assert_eq!(
            m(NamedShortcut::Back),
            chord(&[VoiceModifier::Meta], VoiceKey::Char('['))
        );
        assert_eq!(
            m(NamedShortcut::CloseWindow),
            chord(&[VoiceModifier::Meta], VoiceKey::Char('w'))
        );
        assert_eq!(
            m(NamedShortcut::Maximize),
            chord(
                &[VoiceModifier::Ctrl, VoiceModifier::Meta],
                VoiceKey::Char('f')
            )
        );
        assert_eq!(m(NamedShortcut::ShowDesktop), chord(&[], VoiceKey::F(11)));
        assert_eq!(
            m(NamedShortcut::NextTab),
            chord(&[VoiceModifier::Ctrl], VoiceKey::Tab)
        );
    }

    #[test]
    fn every_shortcut_has_a_label_and_a_key() {
        use NamedShortcut::*;
        for s in [
            Copy,
            Cut,
            Paste,
            Undo,
            Redo,
            SelectAll,
            Save,
            Find,
            NewTab,
            CloseTab,
            ReopenTab,
            NextTab,
            PreviousTab,
            Back,
            Forward,
            Refresh,
            CloseWindow,
            Minimize,
            Maximize,
            SwitchWindow,
            ShowDesktop,
            ZoomIn,
            ZoomOut,
        ] {
            assert_ne!(chord_for(s, Os::Windows).key, VoiceKey::Char('\0'));
            assert_ne!(chord_for(s, Os::MacOs).key, VoiceKey::Char('\0'));
            assert!(!shortcut_label(s).is_empty());
        }
    }

    #[test]
    fn validation_enforces_limits() {
        let press = |times| ComputerAction::PressKey {
            modifiers: vec![],
            key: VoiceKey::Enter,
            times,
        };
        assert!(validate_action(&press(1)).is_ok());
        assert!(validate_action(&press(20)).is_ok());
        assert!(validate_action(&press(0)).is_err());
        assert!(validate_action(&press(21)).is_err());
        let scroll = |amount| ComputerAction::Scroll {
            direction: ScrollDirection::Down,
            amount,
        };
        assert!(validate_action(&scroll(50)).is_ok());
        assert!(validate_action(&scroll(0)).is_err());
        assert!(validate_action(&scroll(51)).is_err());
    }

    #[test]
    fn mock_records_actions() {
        let mut m = MockControl::default();
        let a = ComputerAction::OpenApp {
            name: "chrome".into(),
        };
        assert!(m.perform(&a).is_ok());
        assert_eq!(m.performed, vec![a]);
    }
}
