//! Keyboard, mouse and app-launch dispatch shared by the Windows and macOS controllers.
//! Typed text is never logged or echoed back in messages.

use enigo::{Axis, Button, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::voice_control::{
    ComputerAction, MouseClick, ScrollDirection, VoiceKey, VoiceModifier,
};

use super::apps::{best_match, cached_apps, AppEntry};
use super::{chord_for, shortcut_label, validate_action, Chord, Os};

fn input_err(what: &str, e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(
        ErrorCode::TextInsertionBlocked,
        format!("Couldn't {what}: {e}"),
    )
}

fn to_key(key: VoiceKey) -> Key {
    match key {
        VoiceKey::Enter => Key::Return,
        VoiceKey::Escape => Key::Escape,
        VoiceKey::Tab => Key::Tab,
        VoiceKey::Space => Key::Space,
        VoiceKey::Backspace => Key::Backspace,
        VoiceKey::Delete => Key::Delete,
        VoiceKey::Up => Key::UpArrow,
        VoiceKey::Down => Key::DownArrow,
        VoiceKey::Left => Key::LeftArrow,
        VoiceKey::Right => Key::RightArrow,
        VoiceKey::Home => Key::Home,
        VoiceKey::End => Key::End,
        VoiceKey::PageUp => Key::PageUp,
        VoiceKey::PageDown => Key::PageDown,
        VoiceKey::F(n) => match n {
            1 => Key::F1,
            2 => Key::F2,
            3 => Key::F3,
            4 => Key::F4,
            5 => Key::F5,
            6 => Key::F6,
            7 => Key::F7,
            8 => Key::F8,
            9 => Key::F9,
            10 => Key::F10,
            11 => Key::F11,
            _ => Key::F12,
        },
        VoiceKey::Char(c) => Key::Unicode(c.to_ascii_lowercase()),
    }
}

fn to_modifier(m: VoiceModifier) -> Key {
    match m {
        VoiceModifier::Ctrl => Key::Control,
        VoiceModifier::Alt => Key::Alt,
        VoiceModifier::Shift => Key::Shift,
        VoiceModifier::Meta => Key::Meta,
    }
}

/// Holds the modifiers, taps the key `times` times, and always releases what was pressed.
fn press(
    e: &mut Enigo,
    modifiers: &[VoiceModifier],
    key: VoiceKey,
    times: u8,
) -> Result<(), SayAIError> {
    let mut held: Vec<Key> = Vec::new();
    let mut result = Ok(());
    for m in modifiers {
        let k = to_modifier(*m);
        match e.key(k, Direction::Press) {
            Ok(()) => held.push(k),
            Err(err) => {
                result = Err(input_err("press the key", err));
                break;
            }
        }
    }
    if result.is_ok() {
        for _ in 0..times {
            if let Err(err) = e.key(to_key(key), Direction::Click) {
                result = Err(input_err("press the key", err));
                break;
            }
        }
    }
    // Release every modifier even on error so none stays stuck down.
    for k in held.into_iter().rev() {
        let _ = e.key(k, Direction::Release);
    }
    result
}

fn key_name(key: VoiceKey) -> String {
    match key {
        VoiceKey::Enter => "Enter".into(),
        VoiceKey::Escape => "Escape".into(),
        VoiceKey::Tab => "Tab".into(),
        VoiceKey::Space => "Space".into(),
        VoiceKey::Backspace => "Backspace".into(),
        VoiceKey::Delete => "Delete".into(),
        VoiceKey::Up => "Up".into(),
        VoiceKey::Down => "Down".into(),
        VoiceKey::Left => "Left".into(),
        VoiceKey::Right => "Right".into(),
        VoiceKey::Home => "Home".into(),
        VoiceKey::End => "End".into(),
        VoiceKey::PageUp => "Page Up".into(),
        VoiceKey::PageDown => "Page Down".into(),
        VoiceKey::F(n) => format!("F{n}"),
        VoiceKey::Char(c) => c.to_ascii_uppercase().to_string(),
    }
}

/// Performs `action`; `launch` opens a matched app on this OS.
pub(super) fn perform(
    action: &ComputerAction,
    os: Os,
    launch: &dyn Fn(&AppEntry) -> Result<(), SayAIError>,
) -> Result<String, SayAIError> {
    validate_action(action)?;
    if let ComputerAction::OpenApp { name } = action {
        let apps = cached_apps();
        let app = best_match(name, &apps).ok_or_else(|| {
            SayAIError::new(
                ErrorCode::VoiceCommandFailed,
                format!("No app called \"{}\" was found.", name.trim()),
            )
        })?;
        launch(app)?;
        return Ok(format!("Opened {}", app.name));
    }
    let mut e =
        Enigo::new(&Settings::default()).map_err(|err| input_err("control the computer", err))?;
    match action {
        ComputerAction::OpenApp { .. } => Ok(String::new()),
        ComputerAction::PressKey {
            modifiers,
            key,
            times,
        } => {
            press(&mut e, modifiers, *key, *times)?;
            let mut label = String::new();
            for m in modifiers {
                label.push_str(match m {
                    VoiceModifier::Ctrl => "Ctrl+",
                    VoiceModifier::Alt => "Alt+",
                    VoiceModifier::Shift => "Shift+",
                    VoiceModifier::Meta => "Meta+",
                });
            }
            label.push_str(&key_name(*key));
            if *times > 1 {
                label.push_str(&format!(" x{times}"));
            }
            Ok(format!("Pressed {label}"))
        }
        ComputerAction::Type { text } => {
            e.text(text)
                .map_err(|err| input_err("type the text", err))?;
            Ok("Typed the text".to_string())
        }
        ComputerAction::Scroll { direction, amount } => {
            let n = i32::from(*amount);
            let (len, axis) = match direction {
                ScrollDirection::Down => (n, Axis::Vertical),
                ScrollDirection::Up => (-n, Axis::Vertical),
                ScrollDirection::Right => (n, Axis::Horizontal),
                ScrollDirection::Left => (-n, Axis::Horizontal),
            };
            e.scroll(len, axis)
                .map_err(|err| input_err("scroll", err))?;
            Ok(format!(
                "Scrolled {}",
                format!("{direction:?}").to_lowercase()
            ))
        }
        ComputerAction::Click { button } => {
            let (b, count, label) = match button {
                MouseClick::Left => (Button::Left, 1, "Clicked"),
                MouseClick::Double => (Button::Left, 2, "Double-clicked"),
                MouseClick::Right => (Button::Right, 1, "Right-clicked"),
            };
            for _ in 0..count {
                e.button(b, Direction::Click)
                    .map_err(|err| input_err("click", err))?;
            }
            Ok(label.to_string())
        }
        ComputerAction::Shortcut { shortcut } => {
            let Chord { modifiers, key } = chord_for(*shortcut, os);
            press(&mut e, &modifiers, key, 1)?;
            Ok(shortcut_label(*shortcut).to_string())
        }
    }
}
