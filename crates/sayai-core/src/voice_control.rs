//! Voice control (ADR-020): a fixed vocabulary of computer actions that Command mode runs
//! when nothing is selected — "open Chrome", "press Enter", "scroll down". The parser
//! turns a spoken phrase into one [`ComputerAction`]; the platform crate performs it.
//! Nothing here runs shell commands: apps are only launched from the OS's own app list.

use serde::{Deserialize, Serialize};

/// A key that can be pressed by voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceKey {
    Enter,
    Escape,
    Tab,
    Space,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1–F12.
    F(u8),
    /// A letter or digit, lowercase.
    Char(char),
}

/// Modifiers for a spoken key combination ("press control shift t").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceModifier {
    Ctrl,
    Alt,
    Shift,
    /// Windows key on Windows, Command on macOS.
    Meta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseClick {
    Left,
    Double,
    Right,
}

/// Common shortcuts named by what they do; the platform maps them (Ctrl on Windows,
/// Cmd on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedShortcut {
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
}

/// One action, ready for the platform to perform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ComputerAction {
    /// Launch an app by (spoken) name, matched against the installed apps.
    OpenApp { name: String },
    /// Press a key, optionally with modifiers, `times` times (1–20).
    PressKey {
        modifiers: Vec<VoiceModifier>,
        key: VoiceKey,
        times: u8,
    },
    /// Type literal text at the cursor.
    Type { text: String },
    /// Scroll `amount` notches (1–50).
    Scroll {
        direction: ScrollDirection,
        amount: u8,
    },
    Click { button: MouseClick },
    Shortcut { shortcut: NamedShortcut },
}
