//! Hardware profile commands (T-033). The probe takes tens of milliseconds, so it
//! runs on a blocking thread and the result is cached until "Scan again".

use std::sync::Mutex;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::hardware::HardwareProfile;
use tauri::{AppHandle, Manager, Runtime, State};

#[derive(Default)]
pub struct HardwareCache(Mutex<Option<HardwareProfile>>);

fn model_root<R: Runtime>(app: &AppHandle<R>) -> Result<String, SayAIError> {
    // Until settings storage (T-046) the model folder is the default one.
    app.path()
        .app_data_dir()
        .map(|d| d.join("models").to_string_lossy().into_owned())
        .map_err(|e| SayAIError::new(ErrorCode::InvalidPath, e.to_string()))
}

async fn scan<R: Runtime>(app: &AppHandle<R>) -> Result<HardwareProfile, SayAIError> {
    let root = model_root(app)?;
    // No GPU backend is compiled into the app yet (whisper Vulkan build: T-053).
    tauri::async_runtime::spawn_blocking(move || sayai_platform::hardware::probe(&root, &[]))
        .await
        .map_err(|e| SayAIError::new(ErrorCode::Internal, format!("hardware scan failed: {e}")))
}

/// Cached profile, scanning on first use. Shared by every command that needs the profile.
pub async fn cached_profile<R: Runtime>(
    app: &AppHandle<R>,
    cache: &HardwareCache,
) -> Result<HardwareProfile, SayAIError> {
    if let Some(p) = cache.0.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return Ok(p);
    }
    let profile = scan(app).await?;
    *cache.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(profile.clone());
    Ok(profile)
}

/// Cached profile, scanning on first use.
#[tauri::command]
pub async fn get_hardware_profile<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<HardwareProfile, SayAIError> {
    cached_profile(&app, &cache).await
}

/// "Scan again": always probes and refreshes the cache.
#[tauri::command]
pub async fn rescan_hardware<R: Runtime>(
    app: AppHandle<R>,
    cache: State<'_, HardwareCache>,
) -> Result<HardwareProfile, SayAIError> {
    let profile = scan(&app).await?;
    *cache.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(profile.clone());
    Ok(profile)
}
