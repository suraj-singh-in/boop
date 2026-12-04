//! Command-line control (T-113). A second `sayai-desktop.exe --toggle` (from a script, a
//! Stream Deck, AutoHotkey…) forwards its arguments to the running SayAI.

/// What a command line asks the running app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliCommand {
    /// Start dictation if idle, stop it if recording.
    Toggle,
    Start,
    Stop,
    Cancel,
    /// Start or stop a note.
    Note,
    /// Bring the window forward (plain second launch).
    Show,
}

/// Flags that change start-up, not the running app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StartupFlags {
    /// Start in the tray without showing the window.
    pub start_hidden: bool,
}

pub const USAGE: &str = "SayAI command line:
  --toggle         start or stop dictation
  --start          start dictation
  --stop           stop dictation and insert the text
  --cancel         cancel the current recording
  --note           start or stop a note
  --start-hidden   start in the tray without showing the window";

/// The command in `args` (program name first, as `std::env::args`). The first recognised
/// flag wins; unknown flags are ignored so shortcuts made for newer versions do no harm.
pub fn parse_command(args: &[String]) -> CliCommand {
    args.iter()
        .skip(1)
        .find_map(|a| match a.as_str() {
            "--toggle" | "--toggle-transcription" => Some(CliCommand::Toggle),
            "--start" => Some(CliCommand::Start),
            "--stop" => Some(CliCommand::Stop),
            "--cancel" => Some(CliCommand::Cancel),
            "--note" => Some(CliCommand::Note),
            _ => None,
        })
        .unwrap_or(CliCommand::Show)
}

pub fn parse_startup(args: &[String]) -> StartupFlags {
    StartupFlags {
        start_hidden: args
            .iter()
            .skip(1)
            .any(|a| a == "--start-hidden" || a == "--hidden"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("sayai-desktop.exe")
            .chain(list.iter().copied())
            .map(String::from)
            .collect()
    }

    #[test]
    fn commands() {
        assert_eq!(parse_command(&args(&[])), CliCommand::Show);
        assert_eq!(parse_command(&args(&["--toggle"])), CliCommand::Toggle);
        assert_eq!(
            parse_command(&args(&["--toggle-transcription"])),
            CliCommand::Toggle
        );
        assert_eq!(parse_command(&args(&["--start"])), CliCommand::Start);
        assert_eq!(parse_command(&args(&["--stop"])), CliCommand::Stop);
        assert_eq!(parse_command(&args(&["--cancel"])), CliCommand::Cancel);
        assert_eq!(parse_command(&args(&["--note"])), CliCommand::Note);
        assert_eq!(
            parse_command(&args(&["--future-flag", "--stop"])),
            CliCommand::Stop
        );
        // The program path itself is never a command.
        assert_eq!(parse_command(&["--toggle".to_string()]), CliCommand::Show);
    }

    #[test]
    fn startup_flags() {
        assert!(parse_startup(&args(&["--start-hidden"])).start_hidden);
        assert!(!parse_startup(&args(&["--toggle"])).start_hidden);
    }
}
