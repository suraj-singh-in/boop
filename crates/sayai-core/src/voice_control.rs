//! Voice control (ADR-020): a fixed vocabulary of computer actions that Command mode runs
//! when nothing is selected — "open Chrome", "press Enter", "scroll down". The parser
//! turns a spoken phrase into one [`ComputerAction`]; the platform crate performs it.
//! Nothing here runs shell commands: apps are only launched from the OS's own app list.

use crate::error::{ErrorCode, SayAIError};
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
    OpenApp {
        name: String,
    },
    /// Press a key, optionally with modifiers, `times` times (1–20).
    PressKey {
        modifiers: Vec<VoiceModifier>,
        key: VoiceKey,
        times: u8,
    },
    /// Type literal text at the cursor.
    Type {
        text: String,
    },
    /// Scroll `amount` notches (1–50).
    Scroll {
        direction: ScrollDirection,
        amount: u8,
    },
    Click {
        button: MouseClick,
    },
    Shortcut {
        shortcut: NamedShortcut,
    },
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

/// One spoken word: as said, without edge punctuation, and lowercase.
struct Word {
    raw: String,
    cased: String,
    lower: String,
}

const PUNCTUATION: &[char] = &['.', ',', '!', '?', ';', ':'];
const NUMBER_WORDS: [&str; 20] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];
const LEADING_FILLERS: &[&[&str]] = &[
    &["hey", "boop"],
    &["can", "you"],
    &["could", "you"],
    &["please"],
    &["boop"],
    &["now"],
    &["um"],
    &["uh"],
];

fn split_words(phrase: &str) -> Vec<Word> {
    phrase
        .split_whitespace()
        .filter_map(|raw| {
            let cased = raw.trim_matches(PUNCTUATION);
            if cased.is_empty() {
                return None;
            }
            Some(Word {
                raw: raw.to_string(),
                cased: cased.to_string(),
                lower: cased.to_lowercase(),
            })
        })
        .collect()
}

fn lowers(words: &[Word]) -> Vec<&str> {
    words.iter().map(|w| w.lower.as_str()).collect()
}

fn join_cased(words: &[Word]) -> String {
    words
        .iter()
        .map(|w| w.cased.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_leading_fillers(words: &mut Vec<Word>) {
    'outer: loop {
        for filler in LEADING_FILLERS {
            let matches = words.len() >= filler.len()
                && filler.iter().zip(words.iter()).all(|(f, w)| *f == w.lower);
            if matches {
                words.drain(..filler.len());
                continue 'outer;
            }
        }
        break;
    }
}

fn parse_number(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse::<u32>() {
        return Some(n);
    }
    NUMBER_WORDS
        .iter()
        .position(|n| *n == word)
        .and_then(|i| u32::try_from(i + 1).ok())
}

fn modifier(word: &str) -> Option<VoiceModifier> {
    match word {
        "control" | "ctrl" | "ctl" => Some(VoiceModifier::Ctrl),
        "alt" | "option" => Some(VoiceModifier::Alt),
        "shift" => Some(VoiceModifier::Shift),
        "windows" | "win" | "command" | "cmd" | "meta" | "super" => Some(VoiceModifier::Meta),
        _ => None,
    }
}

fn parse_single_key(word: &str) -> Option<VoiceKey> {
    let named = match word {
        "enter" | "return" => Some(VoiceKey::Enter),
        "escape" | "esc" => Some(VoiceKey::Escape),
        "tab" => Some(VoiceKey::Tab),
        "space" | "spacebar" => Some(VoiceKey::Space),
        "backspace" => Some(VoiceKey::Backspace),
        "delete" | "del" => Some(VoiceKey::Delete),
        "up" => Some(VoiceKey::Up),
        "down" => Some(VoiceKey::Down),
        "left" => Some(VoiceKey::Left),
        "right" => Some(VoiceKey::Right),
        "home" => Some(VoiceKey::Home),
        "end" => Some(VoiceKey::End),
        "pageup" => Some(VoiceKey::PageUp),
        "pagedown" => Some(VoiceKey::PageDown),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    if let Some(digits) = word.strip_prefix('f') {
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            return digits
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=12).contains(n))
                .map(VoiceKey::F);
        }
    }
    let mut chars = word.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(VoiceKey::Char(c)),
        _ => None,
    }
}

fn parse_key(words: &[&str]) -> Option<VoiceKey> {
    let mut words = words;
    while let Some((last, head)) = words.split_last() {
        if *last == "key" || *last == "arrow" {
            words = head;
        } else {
            break;
        }
    }
    if let Some((first, tail)) = words.split_first() {
        if matches!(*first, "letter" | "number" | "digit") && !tail.is_empty() {
            words = tail;
        }
    }
    match words {
        [one] => parse_single_key(one),
        ["page", "up"] => Some(VoiceKey::PageUp),
        ["page", "down"] => Some(VoiceKey::PageDown),
        ["f", n] => parse_number(n)
            .and_then(|n| u8::try_from(n).ok())
            .filter(|n| (1..=12).contains(n))
            .map(VoiceKey::F),
        _ => None,
    }
}

/// Splits a trailing repeat count ("three times", "twice") off a key phrase.
fn split_times<'a>(words: &'a [&'a str]) -> (&'a [&'a str], u32) {
    match words {
        [head @ .., "twice"] => (head, 2),
        [head @ .., "thrice"] => (head, 3),
        [head @ .., "once"] => (head, 1),
        [head @ .., n, "times" | "time"] => match parse_number(n) {
            Some(count) => (head, count),
            None => (words, 1),
        },
        _ => (words, 1),
    }
}

/// "control shift t", "tab three times", "f five" become a key press.
fn parse_combo(words: &[&str]) -> Option<ComputerAction> {
    let (words, times) = split_times(words);
    let times = u8::try_from(times).ok().filter(|t| (1..=20).contains(t))?;
    let mut modifiers = Vec::new();
    let mut i = 0;
    while i < words.len() {
        if let Some(m) = modifier(words[i]) {
            if !modifiers.contains(&m) {
                modifiers.push(m);
            }
            i += 1;
        } else if words[i] == "plus" && i > 0 {
            i += 1;
        } else {
            break;
        }
    }
    let key = parse_key(&words[i..])?;
    Some(ComputerAction::PressKey {
        modifiers,
        key,
        times,
    })
}

fn parse_scroll(rest: &[&str]) -> Option<ComputerAction> {
    let (direction, rest) = match rest.split_first() {
        Some((&"up", tail)) => (ScrollDirection::Up, tail),
        Some((&"down", tail)) => (ScrollDirection::Down, tail),
        Some((&"left", tail)) => (ScrollDirection::Left, tail),
        Some((&"right", tail)) => (ScrollDirection::Right, tail),
        _ => (ScrollDirection::Down, rest),
    };
    let amount: u32 = match rest {
        [] => 5,
        ["a", "little"] | ["little"] | ["a", "bit"] | ["a", "little", "bit"] => 2,
        ["a", "lot"] | ["lot"] | ["more"] | ["a", "lot", "more"] => 15,
        [n] | [n, "times" | "notches" | "clicks" | "lines"] => parse_number(n)?,
        _ => return None,
    };
    let amount = u8::try_from(amount).ok().filter(|a| (1..=50).contains(a))?;
    Some(ComputerAction::Scroll { direction, amount })
}

fn shortcut_for(phrase: &str) -> Option<NamedShortcut> {
    use NamedShortcut as S;
    Some(match phrase {
        "copy" | "copy that" | "copy this" | "copy it" => S::Copy,
        "cut" | "cut that" | "cut this" | "cut it" => S::Cut,
        "paste" | "paste that" | "paste this" | "paste it" => S::Paste,
        "undo" | "undo that" | "undo this" => S::Undo,
        "redo" | "redo that" | "redo this" => S::Redo,
        "select all" => S::SelectAll,
        "save" | "save file" | "save this" | "save it" => S::Save,
        "find" | "search" | "find in page" => S::Find,
        "new tab" => S::NewTab,
        "close tab" | "close this tab" | "close the tab" => S::CloseTab,
        "reopen tab" | "reopen closed tab" | "reopen the closed tab" | "reopen last tab" => {
            S::ReopenTab
        }
        "next tab" => S::NextTab,
        "previous tab" | "prev tab" => S::PreviousTab,
        "go back" | "back" => S::Back,
        "go forward" | "forward" => S::Forward,
        "refresh" | "reload" | "refresh page" | "reload page" | "refresh the page"
        | "reload the page" => S::Refresh,
        "close window" | "close this window" | "close the window" | "close this" | "close app"
        | "close the app" | "close this app" => S::CloseWindow,
        "minimize" | "minimise" | "minimize window" | "minimize this" => S::Minimize,
        "maximize" | "maximise" | "maximize window" | "maximize this" => S::Maximize,
        "switch window" | "switch windows" | "next window" | "alt tab" => S::SwitchWindow,
        "show desktop" => S::ShowDesktop,
        "zoom in" => S::ZoomIn,
        "zoom out" => S::ZoomOut,
        _ => return None,
    })
}

fn parse_open(rest: &[Word]) -> Option<ComputerAction> {
    let lower = lowers(rest);
    let without_article: &[&str] = match lower.as_slice() {
        ["a" | "an" | "the", tail @ ..] => tail,
        all => all,
    };
    if without_article == ["new", "tab"] {
        return Some(ComputerAction::Shortcut {
            shortcut: NamedShortcut::NewTab,
        });
    }
    let mut name = rest;
    if name.first().is_some_and(|w| w.lower == "the") {
        name = &name[1..];
    }
    let has_suffix = name
        .last()
        .is_some_and(|w| matches!(w.lower.as_str(), "app" | "application"));
    if name.len() > 1 && has_suffix {
        name = &name[..name.len() - 1];
    }
    if name.is_empty() {
        return None;
    }
    Some(ComputerAction::OpenApp {
        name: join_cased(name),
    })
}

/// The action a spoken phrase asks for, or None when it isn't one we know.
pub fn parse(phrase: &str) -> Option<ComputerAction> {
    let mut words = split_words(phrase);
    strip_leading_fillers(&mut words);
    let first = words.first()?.lower.clone();

    // Typed text keeps exactly what was said, punctuation included.
    if matches!(first.as_str(), "type" | "write" | "dictate") {
        let text = words[1..]
            .iter()
            .map(|w| w.raw.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        return (!text.is_empty()).then_some(ComputerAction::Type { text });
    }

    while words.last().is_some_and(|w| w.lower == "please") {
        words.pop();
    }
    let lower = lowers(&words);
    if lower.is_empty() {
        return None;
    }
    let joined = lower.join(" ");
    if let Some(shortcut) = shortcut_for(&joined) {
        return Some(ComputerAction::Shortcut { shortcut });
    }

    let rest = &lower[1..];
    match lower[0] {
        "open" | "launch" | "start" | "run" => return parse_open(&words[1..]),
        "press" | "hit" | "push" => return parse_combo(rest),
        "scroll" => return parse_scroll(rest),
        _ => {}
    }

    let click = match joined.replace('-', " ").as_str() {
        "click" | "left click" | "single click" => Some(MouseClick::Left),
        "double click" => Some(MouseClick::Double),
        "right click" => Some(MouseClick::Right),
        _ => None,
    };
    if let Some(button) = click {
        return Some(ComputerAction::Click { button });
    }

    let bare_key = matches!(
        joined.as_str(),
        "enter"
            | "return"
            | "escape"
            | "esc"
            | "tab"
            | "backspace"
            | "delete"
            | "del"
            | "space"
            | "spacebar"
            | "page up"
            | "page down"
    );
    if bare_key || (!rest.is_empty() && matches!(lower[0], "control" | "ctrl" | "ctl")) {
        return parse_combo(&lower);
    }
    None
}

fn invalid(message: &str) -> SayAIError {
    SayAIError::new(ErrorCode::VoiceCommandFailed, message)
}

/// Checks an action (e.g. from the AI fallback) is within limits: times 1..=20, scroll 1..=50,
/// app name 1..=60 chars without path separators, typed text 1..=2000 chars, F keys 1..=12.
pub fn validate(action: &ComputerAction) -> Result<(), SayAIError> {
    match action {
        ComputerAction::OpenApp { name } => {
            let len = name.trim().chars().count();
            if !(1..=60).contains(&len) {
                return Err(invalid("App name must be 1 to 60 characters."));
            }
            if name.contains(['/', '\\']) || name.chars().any(char::is_control) {
                return Err(invalid("App name can't contain path separators."));
            }
        }
        ComputerAction::PressKey {
            key,
            times,
            modifiers,
        } => {
            if !(1..=20).contains(times) {
                return Err(invalid("A key can be pressed 1 to 20 times."));
            }
            // Win+R (Run box) and Win+X (power menu) would let a phrase start any
            // program; voice control only opens installed apps (ADR-020).
            if modifiers.contains(&VoiceModifier::Meta) && matches!(key, VoiceKey::Char('r' | 'x'))
            {
                return Err(invalid("That shortcut can't be used by voice."));
            }
            match key {
                VoiceKey::F(n) if !(1..=12).contains(n) => {
                    return Err(invalid("Function keys are F1 to F12."));
                }
                VoiceKey::Char(c) if !c.is_ascii_alphanumeric() => {
                    return Err(invalid("Only letters and digits can be pressed."));
                }
                _ => {}
            }
        }
        ComputerAction::Type { text } => {
            if text.trim().is_empty() || text.chars().count() > 2000 {
                return Err(invalid("Typed text must be 1 to 2000 characters."));
            }
        }
        ComputerAction::Scroll { amount, .. } => {
            if !(1..=50).contains(amount) {
                return Err(invalid("Scroll amount must be 1 to 50."));
            }
        }
        ComputerAction::Click { .. } | ComputerAction::Shortcut { .. } => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(name: &str) -> Option<ComputerAction> {
        Some(ComputerAction::OpenApp { name: name.into() })
    }

    fn press(modifiers: &[VoiceModifier], key: VoiceKey, times: u8) -> Option<ComputerAction> {
        Some(ComputerAction::PressKey {
            modifiers: modifiers.to_vec(),
            key,
            times,
        })
    }

    fn shortcut(shortcut: NamedShortcut) -> Option<ComputerAction> {
        Some(ComputerAction::Shortcut { shortcut })
    }

    fn scroll(direction: ScrollDirection, amount: u8) -> Option<ComputerAction> {
        Some(ComputerAction::Scroll { direction, amount })
    }

    fn typed(text: &str) -> Option<ComputerAction> {
        Some(ComputerAction::Type { text: text.into() })
    }

    #[test]
    fn open_app_basic() {
        assert_eq!(parse("Open Chrome."), open("Chrome"));
    }

    #[test]
    fn open_app_with_politeness() {
        assert_eq!(parse("please open google chrome"), open("google chrome"));
        assert_eq!(parse("Can you open Notepad please?"), open("Notepad"));
        assert_eq!(parse("Hey Boop, open Spotify"), open("Spotify"));
    }

    #[test]
    fn open_app_strips_app_suffix_and_article() {
        assert_eq!(
            parse("Launch Visual Studio Code app"),
            open("Visual Studio Code")
        );
        assert_eq!(parse("open the calculator"), open("calculator"));
        assert_eq!(parse("start Slack application"), open("Slack"));
        assert_eq!(parse("run Terminal"), open("Terminal"));
    }

    #[test]
    fn open_alone_is_none() {
        assert_eq!(parse("open"), None);
        assert_eq!(parse("open the"), None);
    }

    #[test]
    fn open_new_tab_is_shortcut() {
        assert_eq!(parse("open new tab"), shortcut(NamedShortcut::NewTab));
        assert_eq!(parse("open a new tab"), shortcut(NamedShortcut::NewTab));
    }

    #[test]
    fn press_enter_variants() {
        let enter = press(&[], VoiceKey::Enter, 1);
        assert_eq!(parse("press enter"), enter);
        assert_eq!(parse("Enter."), enter);
        assert_eq!(parse("hit return"), enter);
    }

    #[test]
    fn press_other_named_keys() {
        assert_eq!(parse("escape"), press(&[], VoiceKey::Escape, 1));
        assert_eq!(parse("press esc"), press(&[], VoiceKey::Escape, 1));
        assert_eq!(parse("tab"), press(&[], VoiceKey::Tab, 1));
        assert_eq!(parse("backspace"), press(&[], VoiceKey::Backspace, 1));
        assert_eq!(parse("press spacebar"), press(&[], VoiceKey::Space, 1));
        assert_eq!(parse("press delete"), press(&[], VoiceKey::Delete, 1));
        assert_eq!(parse("press home"), press(&[], VoiceKey::Home, 1));
        assert_eq!(parse("push end"), press(&[], VoiceKey::End, 1));
    }

    #[test]
    fn press_arrows() {
        assert_eq!(parse("press up"), press(&[], VoiceKey::Up, 1));
        assert_eq!(parse("press left arrow"), press(&[], VoiceKey::Left, 1));
        assert_eq!(parse("press down arrow key"), press(&[], VoiceKey::Down, 1));
        assert_eq!(parse("press right key"), press(&[], VoiceKey::Right, 1));
    }

    #[test]
    fn press_with_modifiers() {
        assert_eq!(
            parse("press control shift t"),
            press(
                &[VoiceModifier::Ctrl, VoiceModifier::Shift],
                VoiceKey::Char('t'),
                1
            )
        );
        assert_eq!(
            parse("control c"),
            press(&[VoiceModifier::Ctrl], VoiceKey::Char('c'), 1)
        );
        assert_eq!(
            parse("press windows d"),
            press(&[VoiceModifier::Meta], VoiceKey::Char('d'), 1)
        );
        assert_eq!(
            parse("press alt f four"),
            press(&[VoiceModifier::Alt], VoiceKey::F(4), 1)
        );
    }

    #[test]
    fn press_repeat_counts() {
        assert_eq!(parse("press tab three times"), press(&[], VoiceKey::Tab, 3));
        assert_eq!(parse("press enter twice"), press(&[], VoiceKey::Enter, 2));
        assert_eq!(parse("press down 10 times"), press(&[], VoiceKey::Down, 10));
        assert_eq!(parse("press tab thrice"), press(&[], VoiceKey::Tab, 3));
    }

    #[test]
    fn press_repeat_out_of_range_is_none() {
        assert_eq!(parse("press tab 21 times"), None);
        assert_eq!(parse("press tab 0 times"), None);
    }

    #[test]
    fn press_function_keys() {
        assert_eq!(parse("press f5"), press(&[], VoiceKey::F(5), 1));
        assert_eq!(parse("press f five"), press(&[], VoiceKey::F(5), 1));
        assert_eq!(parse("press f 5"), press(&[], VoiceKey::F(5), 1));
        assert_eq!(parse("press F12"), press(&[], VoiceKey::F(12), 1));
        assert_eq!(parse("press f13"), None);
    }

    #[test]
    fn press_letters_and_digits() {
        assert_eq!(parse("press letter c"), press(&[], VoiceKey::Char('c'), 1));
        assert_eq!(parse("press 7"), press(&[], VoiceKey::Char('7'), 1));
    }

    #[test]
    fn press_modifier_only_is_none() {
        assert_eq!(parse("press control"), None);
        assert_eq!(parse("press"), None);
    }

    #[test]
    fn scroll_defaults_and_directions() {
        assert_eq!(parse("scroll"), scroll(ScrollDirection::Down, 5));
        assert_eq!(parse("scroll down"), scroll(ScrollDirection::Down, 5));
        assert_eq!(parse("Scroll up."), scroll(ScrollDirection::Up, 5));
        assert_eq!(parse("scroll left"), scroll(ScrollDirection::Left, 5));
        assert_eq!(parse("scroll right"), scroll(ScrollDirection::Right, 5));
    }

    #[test]
    fn scroll_amounts() {
        assert_eq!(
            parse("scroll down a lot"),
            scroll(ScrollDirection::Down, 15)
        );
        assert_eq!(parse("scroll up more"), scroll(ScrollDirection::Up, 15));
        assert_eq!(
            parse("scroll down a little"),
            scroll(ScrollDirection::Down, 2)
        );
        assert_eq!(parse("scroll down 10"), scroll(ScrollDirection::Down, 10));
        assert_eq!(parse("scroll up twenty"), scroll(ScrollDirection::Up, 20));
    }

    #[test]
    fn scroll_bad_amounts_are_none() {
        assert_eq!(parse("scroll down 0"), None);
        assert_eq!(parse("scroll down 51"), None);
        assert_eq!(parse("scroll sideways"), None);
    }

    #[test]
    fn page_up_and_down() {
        assert_eq!(parse("page down"), press(&[], VoiceKey::PageDown, 1));
        assert_eq!(parse("Page up."), press(&[], VoiceKey::PageUp, 1));
    }

    #[test]
    fn clicks() {
        let click = |button| Some(ComputerAction::Click { button });
        assert_eq!(parse("click"), click(MouseClick::Left));
        assert_eq!(parse("left click"), click(MouseClick::Left));
        assert_eq!(parse("double click"), click(MouseClick::Double));
        assert_eq!(parse("Double-click."), click(MouseClick::Double));
        assert_eq!(parse("right click"), click(MouseClick::Right));
    }

    #[test]
    fn type_keeps_text_as_said() {
        assert_eq!(parse("type Hello World!"), typed("Hello World!"));
        assert_eq!(parse("Write meet me at 5, ok?"), typed("meet me at 5, ok?"));
        assert_eq!(parse("dictate Thanks please"), typed("Thanks please"));
        assert_eq!(parse("type"), None);
    }

    #[test]
    fn edit_shortcuts() {
        assert_eq!(parse("copy that"), shortcut(NamedShortcut::Copy));
        assert_eq!(parse("Cut"), shortcut(NamedShortcut::Cut));
        assert_eq!(parse("paste"), shortcut(NamedShortcut::Paste));
        assert_eq!(parse("undo"), shortcut(NamedShortcut::Undo));
        assert_eq!(parse("redo."), shortcut(NamedShortcut::Redo));
        assert_eq!(parse("select all"), shortcut(NamedShortcut::SelectAll));
        assert_eq!(parse("please save"), shortcut(NamedShortcut::Save));
        assert_eq!(parse("find"), shortcut(NamedShortcut::Find));
        assert_eq!(parse("search"), shortcut(NamedShortcut::Find));
    }

    #[test]
    fn tab_and_navigation_shortcuts() {
        assert_eq!(parse("new tab"), shortcut(NamedShortcut::NewTab));
        assert_eq!(parse("close tab"), shortcut(NamedShortcut::CloseTab));
        assert_eq!(
            parse("reopen closed tab"),
            shortcut(NamedShortcut::ReopenTab)
        );
        assert_eq!(parse("next tab"), shortcut(NamedShortcut::NextTab));
        assert_eq!(parse("previous tab"), shortcut(NamedShortcut::PreviousTab));
        assert_eq!(parse("go back"), shortcut(NamedShortcut::Back));
        assert_eq!(parse("back"), shortcut(NamedShortcut::Back));
        assert_eq!(parse("go forward"), shortcut(NamedShortcut::Forward));
        assert_eq!(parse("reload"), shortcut(NamedShortcut::Refresh));
        assert_eq!(parse("Refresh."), shortcut(NamedShortcut::Refresh));
    }

    #[test]
    fn window_shortcuts() {
        assert_eq!(parse("close window"), shortcut(NamedShortcut::CloseWindow));
        assert_eq!(parse("close this"), shortcut(NamedShortcut::CloseWindow));
        assert_eq!(parse("close app"), shortcut(NamedShortcut::CloseWindow));
        assert_eq!(parse("minimize"), shortcut(NamedShortcut::Minimize));
        assert_eq!(parse("maximize"), shortcut(NamedShortcut::Maximize));
        assert_eq!(parse("alt tab"), shortcut(NamedShortcut::SwitchWindow));
        assert_eq!(parse("next window"), shortcut(NamedShortcut::SwitchWindow));
        assert_eq!(parse("show desktop"), shortcut(NamedShortcut::ShowDesktop));
        assert_eq!(parse("zoom in"), shortcut(NamedShortcut::ZoomIn));
        assert_eq!(parse("zoom out"), shortcut(NamedShortcut::ZoomOut));
    }

    #[test]
    fn unknown_phrases_are_none() {
        assert_eq!(parse("what's the weather"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("   "), None);
        assert_eq!(parse("please"), None);
        assert_eq!(parse("tell me a joke"), None);
    }

    #[test]
    fn validate_accepts_good_actions() {
        for action in [
            ComputerAction::OpenApp {
                name: "Chrome".into(),
            },
            ComputerAction::PressKey {
                modifiers: vec![],
                key: VoiceKey::F(12),
                times: 20,
            },
            ComputerAction::Type { text: "hi".into() },
            ComputerAction::Scroll {
                direction: ScrollDirection::Up,
                amount: 50,
            },
            ComputerAction::Click {
                button: MouseClick::Left,
            },
        ] {
            assert!(validate(&action).is_ok(), "{action:?}");
        }
    }

    #[test]
    fn validate_rejects_bad_times() {
        for times in [0, 21] {
            let action = ComputerAction::PressKey {
                modifiers: vec![],
                key: VoiceKey::Tab,
                times,
            };
            let err = validate(&action).unwrap_err();
            assert_eq!(err.code, ErrorCode::VoiceCommandFailed);
        }
    }

    #[test]
    fn validate_rejects_bad_scroll() {
        for amount in [0, 51] {
            let action = ComputerAction::Scroll {
                direction: ScrollDirection::Down,
                amount,
            };
            assert!(validate(&action).is_err());
        }
    }

    #[test]
    fn validate_rejects_bad_app_names() {
        let long = "a".repeat(61);
        for name in ["C:\\Windows\\cmd.exe", "/usr/bin/x", "", "   ", &long] {
            let action = ComputerAction::OpenApp { name: name.into() };
            assert!(validate(&action).is_err(), "{name:?}");
        }
    }

    #[test]
    fn validate_rejects_bad_text_and_keys() {
        assert!(validate(&ComputerAction::Type {
            text: String::new()
        })
        .is_err());
        assert!(validate(&ComputerAction::Type {
            text: "x".repeat(2001)
        })
        .is_err());
        assert!(validate(&ComputerAction::Type {
            text: "x".repeat(2000)
        })
        .is_ok());
        for n in [0, 13] {
            let action = ComputerAction::PressKey {
                modifiers: vec![],
                key: VoiceKey::F(n),
                times: 1,
            };
            assert!(validate(&action).is_err());
        }
    }

    #[test]
    fn run_box_and_power_menu_are_refused() {
        let press = |key| ComputerAction::PressKey {
            modifiers: vec![VoiceModifier::Meta],
            key,
            times: 1,
        };
        assert!(validate(&press(VoiceKey::Char('r'))).is_err());
        assert!(validate(&press(VoiceKey::Char('x'))).is_err());
        assert!(
            validate(&press(VoiceKey::Char('d'))).is_ok(),
            "Win+D (desktop) is fine"
        );
    }
}
