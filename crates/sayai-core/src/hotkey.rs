//! Hotkey setting strings: parse into a normalized binding and format back (ADR-015).
//!
//! Two kinds exist: a hold-key (one modifier held down, e.g. `Ctrl`) and a chord
//! (modifiers + one main key, e.g. `Ctrl+Shift+Space`, or a lone `F9`).

use crate::error::{ErrorCode, SayAIError};

/// Keys that can be held as a trigger or used as chord modifiers. Declaration order
/// is the canonical output order. `CapsLock` is a hold-key only (never in a chord).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Win,
    CapsLock,
}

/// Which physical key of a modifier pair a hold-key listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Any,
    Left,
    Right,
}

/// The main (non-modifier) key of a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Always uppercase `'A'..='Z'`.
    Letter(char),
    /// `0..=9`.
    Digit(u8),
    /// `1..=24`.
    F(u8),
    Space,
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyBinding {
    HoldKey {
        key: Modifier,
        side: Side,
    },
    /// `modifiers` is sorted (Ctrl, Alt, Shift, Win order) with no duplicates.
    Chord {
        modifiers: Vec<Modifier>,
        key: Key,
    },
}

/// Parses a hotkey setting such as `Ctrl`, `RAlt`, `Ctrl+Shift+Space` or `F9`.
pub fn parse_hotkey(input: &str) -> Result<HotkeyBinding, SayAIError> {
    let invalid = || {
        SayAIError::new(
            ErrorCode::SettingsInvalid,
            format!("invalid hotkey: {input}"),
        )
    };

    let tokens: Vec<String> = input
        .split('+')
        .map(|t| t.trim().to_ascii_lowercase())
        .collect();
    if tokens.iter().any(String::is_empty) {
        return Err(invalid());
    }

    let (last, mods) = match tokens.split_last() {
        Some(parts) => parts,
        None => return Err(invalid()),
    };

    if mods.is_empty() {
        if let Some(key) = parse_modifier(last) {
            return Ok(HotkeyBinding::HoldKey {
                key,
                side: Side::Any,
            });
        }
        if matches!(last.as_str(), "capslock" | "caps") {
            return Ok(HotkeyBinding::HoldKey {
                key: Modifier::CapsLock,
                side: Side::Any,
            });
        }
        if let Some((key, side)) = parse_side_modifier(last) {
            return Ok(HotkeyBinding::HoldKey { key, side });
        }
        // A lone letter or Space would swallow normal typing; only F-keys may stand alone.
        return match parse_key(last) {
            Some(key @ Key::F(_)) => Ok(HotkeyBinding::Chord {
                modifiers: Vec::new(),
                key,
            }),
            _ => Err(invalid()),
        };
    }

    let mut modifiers = Vec::with_capacity(mods.len());
    for token in mods {
        let m = parse_modifier(token).ok_or_else(invalid)?;
        if modifiers.contains(&m) {
            return Err(invalid());
        }
        modifiers.push(m);
    }
    modifiers.sort();

    let key = parse_key(last).ok_or_else(invalid)?;
    Ok(HotkeyBinding::Chord { modifiers, key })
}

/// Canonical string for a binding; `parse_hotkey(&format_hotkey(b))` returns `b`.
pub fn format_hotkey(binding: &HotkeyBinding) -> String {
    match binding {
        HotkeyBinding::HoldKey { key, side } => {
            let prefix = match (key, side) {
                (Modifier::Win | Modifier::CapsLock, _) | (_, Side::Any) => "",
                (_, Side::Left) => "L",
                (_, Side::Right) => "R",
            };
            format!("{prefix}{}", modifier_name(*key))
        }
        HotkeyBinding::Chord { modifiers, key } => {
            let mut parts: Vec<String> = modifiers
                .iter()
                .map(|m| modifier_name(*m).to_string())
                .collect();
            parts.push(key_name(*key));
            parts.join("+")
        }
    }
}

fn parse_modifier(token: &str) -> Option<Modifier> {
    match token {
        "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => Some(Modifier::Ctrl),
        "alt" | "option" => Some(Modifier::Alt),
        "shift" => Some(Modifier::Shift),
        "win" | "super" | "meta" => Some(Modifier::Win),
        _ => None,
    }
}

fn parse_side_modifier(token: &str) -> Option<(Modifier, Side)> {
    match token {
        "lctrl" => Some((Modifier::Ctrl, Side::Left)),
        "rctrl" => Some((Modifier::Ctrl, Side::Right)),
        "lalt" => Some((Modifier::Alt, Side::Left)),
        "ralt" => Some((Modifier::Alt, Side::Right)),
        "lshift" => Some((Modifier::Shift, Side::Left)),
        "rshift" => Some((Modifier::Shift, Side::Right)),
        _ => None,
    }
}

fn parse_key(token: &str) -> Option<Key> {
    let mut chars = token.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'a'..='z' => Some(Key::Letter(c.to_ascii_uppercase())),
            '0'..='9' => c.to_digit(10).map(|d| Key::Digit(d as u8)),
            _ => None,
        };
    }
    if let Some(num) = token.strip_prefix('f') {
        // Reject "f01" style padding so the canonical form stays unique.
        if !num.starts_with('0') {
            if let Ok(n) = num.parse::<u8>() {
                return (1..=24).contains(&n).then_some(Key::F(n));
            }
        }
    }
    let key = match token {
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "tab" => Key::Tab,
        "escape" | "esc" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" | "del" => Key::Delete,
        "insert" | "ins" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" | "pgup" => Key::PageUp,
        "pagedown" | "pgdn" => Key::PageDown,
        "up" | "arrowup" => Key::ArrowUp,
        "down" | "arrowdown" => Key::ArrowDown,
        "left" | "arrowleft" => Key::ArrowLeft,
        "right" | "arrowright" => Key::ArrowRight,
        _ => return None,
    };
    Some(key)
}

fn modifier_name(m: Modifier) -> &'static str {
    match m {
        Modifier::Ctrl => "Ctrl",
        Modifier::Alt => "Alt",
        Modifier::Shift => "Shift",
        Modifier::Win => "Win",
        Modifier::CapsLock => "CapsLock",
    }
}

fn key_name(key: Key) -> String {
    let name = match key {
        Key::Letter(c) => return c.to_string(),
        Key::Digit(d) => return d.to_string(),
        Key::F(n) => return format!("F{n}"),
        Key::Space => "Space",
        Key::Enter => "Enter",
        Key::Tab => "Tab",
        Key::Escape => "Escape",
        Key::Backspace => "Backspace",
        Key::Delete => "Delete",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
    };
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(s: &str) -> String {
        format_hotkey(&parse_hotkey(s).unwrap())
    }

    #[test]
    fn parses_ctrl_hold_key() {
        assert_eq!(
            parse_hotkey("Ctrl").unwrap(),
            HotkeyBinding::HoldKey {
                key: Modifier::Ctrl,
                side: Side::Any
            }
        );
    }

    #[test]
    fn parses_side_hold_keys() {
        assert_eq!(
            parse_hotkey("RCtrl").unwrap(),
            HotkeyBinding::HoldKey {
                key: Modifier::Ctrl,
                side: Side::Right
            }
        );
        assert_eq!(
            parse_hotkey("lalt").unwrap(),
            HotkeyBinding::HoldKey {
                key: Modifier::Alt,
                side: Side::Left
            }
        );
    }

    #[test]
    fn parses_chord_and_sorts_modifiers() {
        assert_eq!(
            parse_hotkey("Shift+Ctrl+Space").unwrap(),
            HotkeyBinding::Chord {
                modifiers: vec![Modifier::Ctrl, Modifier::Shift],
                key: Key::Space
            }
        );
    }

    #[test]
    fn parses_aliases() {
        assert_eq!(fmt("CommandOrControl+Shift+Space"), "Ctrl+Shift+Space");
        assert_eq!(fmt("ctrl + alt + d"), "Ctrl+Alt+D");
        assert_eq!(fmt("Ctrl+Esc"), "Ctrl+Escape");
        assert_eq!(fmt("super+left"), "Win+ArrowLeft");
    }

    #[test]
    fn parses_lone_function_key() {
        assert_eq!(
            parse_hotkey("F9").unwrap(),
            HotkeyBinding::Chord {
                modifiers: vec![],
                key: Key::F(9)
            }
        );
    }

    #[test]
    fn rejects_lone_letter() {
        assert!(parse_hotkey("D").is_err());
        assert!(parse_hotkey("Space").is_err());
    }

    #[test]
    fn rejects_modifier_only_combo() {
        assert!(parse_hotkey("Ctrl+Shift").is_err());
    }

    #[test]
    fn rejects_duplicate_modifier() {
        assert!(parse_hotkey("Ctrl+Control+A").is_err());
    }

    #[test]
    fn caps_lock_is_a_hold_key_only() {
        let caps = HotkeyBinding::HoldKey {
            key: Modifier::CapsLock,
            side: Side::Any,
        };
        assert_eq!(parse_hotkey("CapsLock").unwrap(), caps);
        assert_eq!(parse_hotkey("caps").unwrap(), caps);
        for s in ["Ctrl+CapsLock", "CapsLock+A", "Shift+Caps+Space"] {
            assert!(parse_hotkey(s).is_err(), "{s}");
        }
    }

    #[test]
    fn rejects_side_modifier_in_chord() {
        assert!(parse_hotkey("LCtrl+A").is_err());
    }

    #[test]
    fn rejects_unknown_and_empty() {
        for s in [
            "",
            "Ctrl+",
            "Ctrl++A",
            "Ctrl+Banana",
            "F25",
            "F0",
            "F09",
            "LWin",
        ] {
            let err = parse_hotkey(s).unwrap_err();
            assert_eq!(err.code, ErrorCode::SettingsInvalid, "{s}");
            assert!(err.message.starts_with("invalid hotkey: "), "{s}");
        }
    }

    #[test]
    fn format_round_trips() {
        for s in [
            "Ctrl",
            "RAlt",
            "CapsLock",
            "LShift",
            "Win",
            "F9",
            "Ctrl+Alt+D",
            "Ctrl+Shift+Space",
            "Win+ArrowLeft",
            "Alt+F24",
            "Ctrl+5",
        ] {
            assert_eq!(fmt(s), s);
        }
    }
}
