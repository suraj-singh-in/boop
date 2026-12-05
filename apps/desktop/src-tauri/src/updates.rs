//! Automatic updates (T-117): signed releases via tauri-plugin-updater.
//!
//! The updater is only active in builds whose config carries a real public key and endpoint
//! (`tauri.release.conf.json`, filled by the developer — T-H08). Dev builds and builds with
//! the placeholder key simply report "updates not set up". Installing needs the user's click;
//! the app checks once at start-up and tells the user when a newer version exists.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_updater::UpdaterExt;

use sayai_core::error::{ErrorCode, SayAIError};

pub const UPDATE_AVAILABLE: &str = "update_available";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// Release notes from the update manifest (plain text / Markdown).
    pub notes: Option<String>,
}

/// True when the config has a usable updater section (not the template placeholder).
pub fn is_configured(plugins: &serde_json::Value) -> bool {
    let Some(updater) = plugins.get("updater") else {
        return false;
    };
    let key_ok = updater
        .get("pubkey")
        .and_then(|k| k.as_str())
        .is_some_and(|k| k.len() > 40 && !k.contains("REPLACE"));
    let endpoints_ok = updater
        .get("endpoints")
        .and_then(|e| e.as_array())
        .is_some_and(|list| {
            !list.is_empty()
                && list.iter().all(|u| {
                    u.as_str()
                        .is_some_and(|s| s.starts_with("https://") && !s.contains("REPLACE"))
                })
        });
    key_ok && endpoints_ok
}

fn not_set_up() -> SayAIError {
    SayAIError::new(
        ErrorCode::Internal,
        "Updates aren't set up in this build. Download new versions from the SayAI website.",
    )
}

fn failed(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(
        ErrorCode::ModelDownloadFailed,
        format!("Couldn't check for updates: {e}"),
    )
}

/// Registers the updater plugin when this build is configured for it.
pub fn init<R: Runtime>(app: &AppHandle<R>) -> bool {
    let plugins = serde_json::to_value(&app.config().plugins.0).unwrap_or_default();
    if !is_configured(&plugins) {
        return false;
    }
    app.plugin(tauri_plugin_updater::Builder::new().build())
        .is_ok()
}

async fn find<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Option<tauri_plugin_updater::Update>, SayAIError> {
    let updater = app.updater().map_err(|_| not_set_up())?;
    updater.check().await.map_err(failed)
}

fn info(u: &tauri_plugin_updater::Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone(),
    }
}

/// "Check for updates" (Settings › General). `None` = already up to date.
#[tauri::command]
pub async fn check_for_update<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Option<UpdateInfo>, SayAIError> {
    Ok(find(&app).await?.as_ref().map(info))
}

/// Downloads, verifies the signature, installs and restarts SayAI.
#[tauri::command]
pub async fn install_update<R: Runtime>(app: AppHandle<R>) -> Result<(), SayAIError> {
    let update = find(&app)
        .await?
        .ok_or_else(|| SayAIError::new(ErrorCode::Internal, "SayAI is already up to date."))?;
    tracing::info!(target: "update", version = %update.version, "installing update");
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
    app.restart();
}

/// Start-up check (configured builds only): tells the UI when a newer version exists.
pub fn check_in_background<R: Runtime>(app: AppHandle<R>) {
    tauri::async_runtime::spawn(async move {
        // Let start-up work (model warm-up) finish first.
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        if let Ok(Some(u)) = find(&app).await {
            tracing::info!(target: "update", version = %u.version, "update available");
            let _ = app.emit(UPDATE_AVAILABLE, info(&u));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_real_config_enables_updates() {
        assert!(!is_configured(&json!({})));
        assert!(!is_configured(&json!({ "updater": {
            "pubkey": "REPLACE_WITH_PUBLIC_KEY",
            "endpoints": ["https://REPLACE_WITH_RELEASE_URL/latest.json"]
        }})));
        assert!(!is_configured(&json!({ "updater": {
            "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEFCQ0RFRg==",
            "endpoints": ["http://example.com/latest.json"]
        }})));
        assert!(is_configured(&json!({ "updater": {
            "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEFCQ0RFRg==",
            "endpoints": ["https://releases.example.com/sayai/latest.json"]
        }})));
    }
}
