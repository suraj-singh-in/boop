//! Global dictation hotkey: chords through `tauri-plugin-global-shortcut`, hold-keys
//! (ADR-015) through the low-level hook in `sayai-platform`. Both report
//! [`TriggerSignal`]s; the session coordinator (T-026) maps them with
//! `sayai_core::trigger::map_trigger`.

use std::sync::Arc;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::hold_key::HoldOutput;
use sayai_core::hotkey::{format_hotkey, parse_hotkey, HotkeyBinding, Modifier};
use sayai_core::settings::HotkeySettings;
use sayai_core::trigger::TriggerSignal;
use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Default hold time when settings leave `holdMs` unset (ADR-015).
const DEFAULT_HOLD_MS: u32 = 300;

pub type SignalHandler = Arc<dyn Fn(TriggerSignal) + Send + Sync>;
/// Called when the notes hotkey is pressed (start or stop a note).
pub type NoteHandler = Arc<dyn Fn() + Send + Sync>;

/// Owns whichever trigger is active; `apply` swaps it when settings change.
#[derive(Default)]
pub struct HotkeyManager {
    chord: Option<Shortcut>,
    /// The optional notes hotkey (always a key combination).
    note_chord: Option<Shortcut>,
    /// The optional Command-mode hotkey (a key combination, held while speaking).
    command_chord: Option<Shortcut>,
    #[cfg(any(windows, target_os = "macos"))]
    hold: Option<sayai_platform::hotkey::HoldKeyListener>,
}

impl HotkeyManager {
    /// Registers `settings.dictate`, replacing the previous trigger. On error the old
    /// trigger has already been removed, so the caller should report it and keep the
    /// previous settings (and call `apply` with them again).
    pub fn apply<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        settings: &HotkeySettings,
        on_signal: SignalHandler,
    ) -> Result<(), SayAIError> {
        self.clear(app);
        match parse_hotkey(&settings.dictate)? {
            binding @ HotkeyBinding::Chord { .. } => {
                let shortcut = to_shortcut(&binding)?;
                app.global_shortcut()
                    .on_shortcut(shortcut, move |_app, _shortcut, event| {
                        on_signal(match event.state {
                            ShortcutState::Pressed => TriggerSignal::Pressed,
                            ShortcutState::Released => TriggerSignal::Released,
                        });
                    })
                    .map_err(|_| taken(&settings.dictate))?;
                self.chord = Some(shortcut);
                Ok(())
            }
            HotkeyBinding::HoldKey { key, side } => self.start_hold(
                key,
                side,
                settings.hold_ms.unwrap_or(DEFAULT_HOLD_MS),
                on_signal,
            ),
        }
    }

    /// Registers the optional notes hotkey, replacing the previous one. It must be a
    /// key combination (a hold key would fight with typing and with dictation).
    pub fn apply_note<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        note: Option<&str>,
        on_note: NoteHandler,
    ) -> Result<(), SayAIError> {
        if let Some(s) = self.note_chord.take() {
            let _ = app.global_shortcut().unregister(s);
        }
        let Some(hotkey) = note.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let binding = parse_hotkey(hotkey)?;
        if !matches!(binding, HotkeyBinding::Chord { .. }) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "The notes hotkey must be a key combination, such as Ctrl+Alt+N.",
            ));
        }
        let shortcut = to_shortcut(&binding)?;
        app.global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    on_note();
                }
            })
            .map_err(|_| taken(hotkey))?;
        self.note_chord = Some(shortcut);
        Ok(())
    }

    /// Registers the optional Command-mode hotkey, replacing the previous one. It is a
    /// key combination held while speaking: press and release are both reported.
    pub fn apply_command<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        command: Option<&str>,
        on_signal: SignalHandler,
    ) -> Result<(), SayAIError> {
        if let Some(s) = self.command_chord.take() {
            let _ = app.global_shortcut().unregister(s);
        }
        let Some(hotkey) = command.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let binding = parse_hotkey(hotkey)?;
        if !matches!(binding, HotkeyBinding::Chord { .. }) {
            return Err(SayAIError::new(
                ErrorCode::SettingsInvalid,
                "The command hotkey must be a key combination, such as Ctrl+Alt+Space.",
            ));
        }
        let shortcut = to_shortcut(&binding)?;
        app.global_shortcut()
            .on_shortcut(shortcut, move |_app, _shortcut, event| {
                on_signal(match event.state {
                    ShortcutState::Pressed => TriggerSignal::Pressed,
                    ShortcutState::Released => TriggerSignal::Released,
                });
            })
            .map_err(|_| taken(hotkey))?;
        self.command_chord = Some(shortcut);
        Ok(())
    }

    /// Removes the active trigger, if any.
    pub fn clear<R: Runtime>(&mut self, app: &AppHandle<R>) {
        if let Some(s) = self.chord.take() {
            // Already gone (e.g. plugin shut down) is fine.
            let _ = app.global_shortcut().unregister(s);
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.hold = None;
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn start_hold(
        &mut self,
        key: Modifier,
        side: sayai_core::hotkey::Side,
        hold_ms: u32,
        on_signal: SignalHandler,
    ) -> Result<(), SayAIError> {
        use sayai_platform::hotkey::{start_hold_key_listener, HoldKeyConfig};
        let listener = start_hold_key_listener(HoldKeyConfig { key, side, hold_ms }, move |out| {
            on_signal(match out {
                HoldOutput::Pressed => TriggerSignal::Pressed,
                HoldOutput::Released => TriggerSignal::Released,
                // A quick tap is the key's normal use (Caps Lock is replayed by the hook).
                HoldOutput::Tap => return,
            });
        })?;
        self.hold = Some(listener);
        Ok(())
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn start_hold(
        &mut self,
        _key: Modifier,
        _side: sayai_core::hotkey::Side,
        _hold_ms: u32,
        _on_signal: SignalHandler,
    ) -> Result<(), SayAIError> {
        Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "hold-key triggers are only supported on Windows and macOS; choose a key combination",
        ))
    }
}

fn taken(hotkey: &str) -> SayAIError {
    SayAIError::new(
        ErrorCode::SettingsInvalid,
        format!("{hotkey} is already used by another app. Choose a different shortcut."),
    )
}

/// Converts a parsed chord to the plugin's shortcut type.
pub fn to_shortcut(binding: &HotkeyBinding) -> Result<Shortcut, SayAIError> {
    let HotkeyBinding::Chord { modifiers, .. } = binding else {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "a hold-key is not a key combination",
        ));
    };
    let mut mods = Modifiers::empty();
    for m in modifiers {
        mods |= match m {
            Modifier::Ctrl => Modifiers::CONTROL,
            Modifier::Alt => Modifiers::ALT,
            Modifier::Shift => Modifiers::SHIFT,
            Modifier::Win => Modifiers::SUPER,
            // The parser never puts Caps Lock in a chord; reject it if built by hand.
            Modifier::CapsLock => {
                return Err(SayAIError::new(
                    ErrorCode::SettingsInvalid,
                    "Caps Lock can only be used on its own (hold to dictate)",
                ))
            }
        };
    }
    // The canonical key name ends the formatted chord; W3C `Code` names match it,
    // except letters (`KeyD`) and digits (`Digit5`).
    let formatted = format_hotkey(binding);
    let key = formatted.rsplit('+').next().unwrap_or_default();
    let code_name = match key.as_bytes() {
        [c] if c.is_ascii_uppercase() => format!("Key{key}"),
        [c] if c.is_ascii_digit() => format!("Digit{key}"),
        _ => key.to_string(),
    };
    let code: Code = code_name.parse().map_err(|_| {
        SayAIError::new(
            ErrorCode::SettingsInvalid,
            format!("{formatted} can't be used as a global shortcut"),
        )
    })?;
    Ok(Shortcut::new((!mods.is_empty()).then_some(mods), code))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(s: &str) -> Shortcut {
        to_shortcut(&parse_hotkey(s).unwrap()).unwrap()
    }

    #[test]
    fn chords_convert_to_plugin_shortcuts() {
        assert_eq!(
            shortcut("Ctrl+Shift+Space"),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space)
        );
        assert_eq!(
            shortcut("Ctrl+Alt+D"),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD)
        );
        assert_eq!(
            shortcut("Win+5"),
            Shortcut::new(Some(Modifiers::SUPER), Code::Digit5)
        );
        assert_eq!(shortcut("F9"), Shortcut::new(None, Code::F9));
        assert_eq!(
            shortcut("Alt+ArrowLeft"),
            Shortcut::new(Some(Modifiers::ALT), Code::ArrowLeft)
        );
    }

    #[test]
    fn every_named_key_converts() {
        for k in [
            "Space",
            "Enter",
            "Tab",
            "Escape",
            "Backspace",
            "Delete",
            "Insert",
            "Home",
            "End",
            "PageUp",
            "PageDown",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "F1",
            "F24",
        ] {
            let b = parse_hotkey(&format!("Ctrl+{k}")).unwrap();
            assert!(to_shortcut(&b).is_ok(), "{k}");
        }
    }

    #[test]
    fn hold_keys_are_not_shortcuts() {
        let err = to_shortcut(&parse_hotkey("Ctrl").unwrap()).unwrap_err();
        assert_eq!(err.code, ErrorCode::SettingsInvalid);
    }
}
