//! Ollama set-up from inside the app: status, one-click install (Windows) and model pull.
//! Only two endpoints are used: the official installer URL below (user-triggered) and the
//! local Ollama server on loopback. Nothing here sees prompts, transcripts or keys.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::ollama::{
    is_valid_model_name, suggest_for_profile, AiModelSuggestion, OllamaProgress, OllamaStatus,
};
use sayai_core::redact::redact;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Runtime, State};

use crate::hardware::HardwareCache;
use crate::policy::{NetworkOp, PolicyGate};

const INSTALLER_URL: &str = "https://ollama.com/download/OllamaSetup.exe";
const TAGS_URL: &str = "http://127.0.0.1:11434/api/tags";
const PULL_URL: &str = "http://127.0.0.1:11434/api/pull";
pub const INSTALL_PROGRESS: &str = "ollama_install_progress";
pub const PULL_PROGRESS: &str = "ollama_pull_progress";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const EVENT_STEP_BYTES: u64 = 512 * 1024;
const START_WAIT_SECS: u64 = 25;

static BUSY: AtomicBool = AtomicBool::new(false);

/// Only one install or pull at a time.
struct BusyGuard;
impl BusyGuard {
    fn take() -> Result<Self, SayAIError> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err(SayAIError::new(
                ErrorCode::AiProviderUnavailable,
                "Another Ollama download is already running.",
            ));
        }
        Ok(Self)
    }
}
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

fn unavailable(msg: impl Into<String>) -> SayAIError {
    SayAIError::new(ErrorCode::AiProviderUnavailable, msg)
}

fn not_running() -> SayAIError {
    unavailable("Ollama isn't running. Start it, or install it first.")
}

/// Model names from an `/api/tags` body.
fn parse_tags(body: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    v.get("models")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// One streamed `/api/pull` line: progress, or the server's error text.
fn parse_pull_line(line: &str) -> Option<Result<OllamaProgress, String>> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        return Some(Err(redact(e).chars().take(200).collect()));
    }
    Some(Ok(OllamaProgress {
        status: v.get("status").and_then(Value::as_str)?.to_string(),
        completed: v.get("completed").and_then(Value::as_u64).unwrap_or(0),
        total: v.get("total").and_then(Value::as_u64),
    }))
}

async fn fetch_models() -> Option<Vec<String>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .ok()?;
    let resp = client.get(TAGS_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    Some(parse_tags(&resp.text().await.ok()?))
}

fn exe_name() -> &'static str {
    if cfg!(windows) {
        "ollama.exe"
    } else {
        "ollama"
    }
}

/// The Ollama program: its per-user install folder first, then PATH.
fn find_exe() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(|d| {
        PathBuf::from(d)
            .join("Programs")
            .join("Ollama")
            .join(exe_name())
    });
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|d| d.join(exe_name()));
    local.into_iter().chain(on_path).find(|p| p.is_file())
}

async fn status() -> OllamaStatus {
    let models = fetch_models().await;
    OllamaStatus {
        installed: models.is_some() || find_exe().is_some(),
        running: models.is_some(),
        models: models.unwrap_or_default(),
    }
}

#[tauri::command]
pub async fn ollama_status() -> Result<OllamaStatus, SayAIError> {
    Ok(status().await)
}

/// A small model that fits this PC (RAM and graphics memory from the hardware scan).
#[tauri::command]
pub async fn suggest_ai_model<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<AiModelSuggestion, SayAIError> {
    Ok(match crate::hardware::cached_profile(&app, &cache).await {
        Ok(p) => suggest_for_profile(&p),
        Err(_) => sayai_core::ollama::suggest_ai_model(None, None),
    })
}

fn run_installer(path: &std::path::Path) -> Result<(), SayAIError> {
    let mut cmd = std::process::Command::new(path);
    cmd.args(["/VERYSILENT", "/NORESTART"]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, CREATE_NO_WINDOW);
    let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(unavailable(
            "The Ollama installer didn't finish. Try again.",
        ))
    }
}

fn start_serve() {
    let Some(exe) = find_exe() else { return };
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("serve");
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, CREATE_NO_WINDOW);
    let _ = cmd.spawn();
}

async fn download_installer<R: Runtime>(
    app: &AppHandle<R>,
    dest: &std::path::Path,
) -> Result<(), SayAIError> {
    use std::io::Write;
    let fail = || SayAIError::new(ErrorCode::ModelDownloadFailed, "Couldn't download Ollama.");
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|_| fail())?;
    let mut resp = client.get(INSTALLER_URL).send().await.map_err(|_| fail())?;
    if !resp.status().is_success() {
        return Err(fail());
    }
    let total = resp.content_length();
    let mut file = std::fs::File::create(dest).map_err(|_| fail())?;
    let (mut done, mut last) = (0u64, 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(|_| fail())? {
        file.write_all(&chunk).map_err(|_| fail())?;
        done += chunk.len() as u64;
        if done - last >= EVENT_STEP_BYTES {
            last = done;
            let _ = app.emit(INSTALL_PROGRESS, progress("Downloading", done, total));
        }
    }
    let _ = app.emit(INSTALL_PROGRESS, progress("Downloading", done, total));
    Ok(())
}

fn progress(status: &str, completed: u64, total: Option<u64>) -> OllamaProgress {
    OllamaProgress {
        status: status.into(),
        completed,
        total,
    }
}

/// Downloads the official installer, runs it silently, then makes sure Ollama is serving.
#[tauri::command]
pub async fn install_ollama<R: Runtime>(
    app: AppHandle<R>,
    policy: State<'_, Arc<PolicyGate>>,
) -> Result<OllamaStatus, SayAIError> {
    policy.check(NetworkOp::ModelDownload {
        user_initiated: true,
    })?;
    if !cfg!(windows) {
        return Err(unavailable(
            "Install Ollama from https://ollama.com/download, then come back.",
        ));
    }
    let _guard = BusyGuard::take()?;
    if status().await.installed {
        return Ok(status().await);
    }
    let path = std::env::temp_dir().join("SayAI-OllamaSetup.exe");
    let got = download_installer(&app, &path).await;
    let _ = app.emit(INSTALL_PROGRESS, progress("Installing", 0, None));
    let installed = match got {
        Ok(()) => {
            let p = path.clone();
            tauri::async_runtime::spawn_blocking(move || run_installer(&p))
                .await
                .map_err(|e| SayAIError::new(ErrorCode::Internal, e.to_string()))?
        }
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&path);
    installed?;
    let _ = app.emit(INSTALL_PROGRESS, progress("Starting", 0, None));
    let mut started = false;
    for i in 0..START_WAIT_SECS {
        if fetch_models().await.is_some() {
            break;
        }
        if i == 4 && !started {
            started = true;
            start_serve();
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(status().await)
}

/// Pulls a model, emitting `ollama_pull_progress` until the server says it is done.
#[tauri::command]
pub async fn pull_ollama_model<R: Runtime>(
    app: AppHandle<R>,
    policy: State<'_, Arc<PolicyGate>>,
    name: String,
) -> Result<(), SayAIError> {
    if !is_valid_model_name(&name) {
        return Err(SayAIError::new(
            ErrorCode::SettingsInvalid,
            "That model name isn't valid.",
        ));
    }
    policy.check(NetworkOp::ModelDownload {
        user_initiated: true,
    })?;
    let _guard = BusyGuard::take()?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| unavailable("Couldn't start the download."))?;
    let mut resp = client
        .post(PULL_URL)
        .json(&json!({ "name": name, "stream": true }))
        .send()
        .await
        .map_err(|_| not_running())?;
    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(sayai_ai::http::map_status(code, &body, true));
    }
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|_| unavailable("The download was interrupted."))?
    {
        buf.extend_from_slice(&chunk);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=pos).collect();
            match parse_pull_line(&String::from_utf8_lossy(&line)) {
                Some(Ok(p)) => {
                    let _ = app.emit(PULL_PROGRESS, p);
                }
                Some(Err(msg)) => return Err(unavailable(msg)),
                None => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_model_names_from_tags() {
        let body = r#"{"models":[{"name":"gemma3:4b","size":1},{"name":"qwen2.5:3b"}]}"#;
        assert_eq!(parse_tags(body), vec!["gemma3:4b", "qwen2.5:3b"]);
        assert!(parse_tags("not json").is_empty());
    }

    #[test]
    fn reads_pull_progress_lines() {
        let p = parse_pull_line(r#"{"status":"pulling abc","total":100,"completed":40}"#);
        let p = p.and_then(Result::ok);
        assert_eq!(p, Some(progress("pulling abc", 40, Some(100))));
        let p = parse_pull_line(r#"{"status":"success"}"#).and_then(Result::ok);
        assert_eq!(p, Some(progress("success", 0, None)));
    }

    #[test]
    fn pull_error_lines_become_errors() {
        let e = parse_pull_line(r#"{"error":"pull model manifest: file does not exist"}"#);
        assert!(matches!(e, Some(Err(m)) if m.contains("manifest")));
        assert!(parse_pull_line("garbage").is_none());
    }
}
