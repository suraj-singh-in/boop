//! Debug panel backend (T-118): a read-only diagnostics snapshot and "open folder"
//! for the three known folders. No transcript text, prompts or keys are ever included;
//! log lines are filtered by target and redacted again before they leave Rust.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sayai_core::diagnostics::Diagnostics;
use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::settings::ComputeDevice;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::model_manager::ModelManager;
use crate::model_root::SettingsState;

/// Log targets that are safe and useful for troubleshooting.
const TARGETS: [&str; 4] = ["perf", "capture", "cli", "hook"];
const MAX_LINES: usize = 20;
const MAX_LINE_CHARS: usize = 300;
/// Only the tail of the newest log file is read.
const TAIL_BYTES: u64 = 256 * 1024;

fn has_allowed_target(line: &str) -> bool {
    // Format: `<time> <LEVEL> <target>: <message>`; the target is the token after the level.
    const LEVELS: [&str; 5] = ["TRACE", "DEBUG", "INFO", "WARN", "ERROR"];
    let mut tokens = line.split_whitespace().take(3);
    tokens.any(|t| LEVELS.contains(&t));
    tokens
        .next()
        .and_then(|t| t.strip_suffix(':'))
        .is_some_and(|t| TARGETS.contains(&t))
}

/// Redacts and caps one line (at a char boundary, with an ellipsis when cut).
fn clean_line(line: &str) -> String {
    let redacted = sayai_core::redact::redact(line);
    if redacted.chars().count() <= MAX_LINE_CHARS {
        return redacted.into_owned();
    }
    let mut cut: String = redacted.chars().take(MAX_LINE_CHARS).collect();
    cut.push('\u{2026}');
    cut
}

/// The last `MAX_LINES` lines of `text` with an allowed target, cleaned.
pub fn filter_log_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| has_allowed_target(l))
        .map(clean_line)
        .collect();
    let skip = lines.len().saturating_sub(MAX_LINES);
    lines.drain(..skip);
    lines
}

/// Text of the tail of the newest `sayai*.log` file in `dir`.
fn newest_log_tail(dir: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let newest = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("sayai") && n.ends_with(".log")
        })
        .max_by_key(|e| e.file_name())?;
    let mut file = std::fs::File::open(newest.path()).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn device_text(d: ComputeDevice) -> String {
    match d {
        ComputeDevice::Auto => "auto".into(),
        ComputeDevice::Cpu => "cpu".into(),
        ComputeDevice::Gpu(i) => format!("gpu {i}"),
    }
}

fn internal(msg: impl ToString) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, msg.to_string())
}

fn folder<R: Runtime>(app: &AppHandle<R>, kind: &str) -> Result<PathBuf, SayAIError> {
    match kind {
        "data" => app.path().app_data_dir().map_err(internal),
        "logs" => app.path().app_log_dir().map_err(internal),
        "models" => app
            .try_state::<SettingsState>()
            .map(|s| PathBuf::from(s.get().model_root))
            .ok_or_else(|| internal("settings are not ready yet")),
        _ => Err(internal("unknown folder")),
    }
}

/// Snapshot for the debug panel.
#[tauri::command]
pub fn get_diagnostics<R: Runtime>(
    app: AppHandle<R>,
    settings: State<'_, SettingsState>,
    models: State<'_, Arc<ModelManager>>,
) -> Result<Diagnostics, SayAIError> {
    let s = settings.get();
    let log_dir = folder(&app, "logs")?;
    let data_dir = folder(&app, "data")?;
    Ok(Diagnostics {
        app_version: app.package_info().version.to_string(),
        active_provider_id: s.active_speech_provider_id.clone(),
        active_model_id: models.active_artifact().ok().flatten(),
        compute_device: device_text(s.whisper.device),
        language: s.language.clone(),
        local_only: s.local_only,
        data_folder: data_dir.to_string_lossy().into_owned(),
        log_folder: log_dir.to_string_lossy().into_owned(),
        model_folder: s.model_root.clone(),
        log_lines: newest_log_tail(&log_dir)
            .map(|t| filter_log_lines(&t))
            .unwrap_or_default(),
    })
}

/// Opens the data, log or model folder in File Explorer. `kind` is one of
/// "data", "logs", "models"; the path is never taken from the UI.
#[tauri::command]
pub fn open_folder<R: Runtime>(app: AppHandle<R>, kind: String) -> Result<(), SayAIError> {
    let path = folder(&app, &kind)?;
    if !path.is_dir() {
        return Err(internal("That folder does not exist yet."));
    }
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123";

    #[test]
    fn keeps_only_allowed_targets() {
        let text = "2026-12-05T10:00:00Z  INFO perf: stream closed\n\
                    2026-12-05T10:00:01Z  WARN capture: device lost\n\
                    2026-12-05T10:00:02Z  INFO other: should be dropped\n\
                    2026-12-05T10:00:03Z  INFO hook: ready\n\
                    2026-12-05T10:00:04Z  INFO cli: command line\n\
                    2026-12-05T10:00:05Z  INFO sayai_desktop::x: perf: not a target\n";
        let out = filter_log_lines(text);
        assert_eq!(out.len(), 4);
        assert!(out.iter().all(|l| !l.contains("dropped")));
    }

    #[test]
    fn redacts_keys_again() {
        let out = filter_log_lines(&format!("t  INFO perf: key {KEY} seen"));
        assert_eq!(out.len(), 1);
        assert!(!out[0].contains("abcdefghijklmnopqrstuvwxyz"));
        assert!(out[0].contains("****"));
    }

    #[test]
    fn caps_long_lines_on_char_boundaries() {
        let out = filter_log_lines(&format!("t  INFO perf: {}", "é".repeat(1000)));
        assert_eq!(out[0].chars().count(), MAX_LINE_CHARS + 1);
        assert!(out[0].ends_with('\u{2026}'));
    }

    #[test]
    fn returns_only_the_last_twenty() {
        let text: String = (0..50)
            .map(|i| format!("t  INFO perf: line {i}\n"))
            .collect();
        let out = filter_log_lines(&text);
        assert_eq!(out.len(), MAX_LINES);
        assert!(out[0].ends_with("line 30"));
        assert!(out[19].ends_with("line 49"));
    }

    #[test]
    fn device_text_is_readable() {
        assert_eq!(device_text(ComputeDevice::Gpu(1)), "gpu 1");
        assert_eq!(device_text(ComputeDevice::Auto), "auto");
    }
}
