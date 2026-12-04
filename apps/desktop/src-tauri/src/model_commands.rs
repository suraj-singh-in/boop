//! Model manager IPC commands and events (T-037).

use std::path::PathBuf;
use std::sync::Arc;

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::models_api::{
    InstalledModel, ModelDownloadProgress, ModelInstallState, MODEL_DOWNLOAD_PROGRESS,
    MODEL_DOWNLOAD_STATE,
};
use tauri::{AppHandle, Emitter, Runtime, State};

use crate::model_manager::{find, DownloadEvents, ModelManager};
use crate::model_root::SettingsState;

/// Emits `model_download_progress` for byte updates and `model_download_state`
/// whenever the state is not plain downloading.
pub struct TauriDownloadEvents<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> DownloadEvents for TauriDownloadEvents<R> {
    fn progress(&self, event: &ModelDownloadProgress) {
        let name = if event.state == ModelInstallState::Downloading {
            MODEL_DOWNLOAD_PROGRESS
        } else {
            MODEL_DOWNLOAD_STATE
        };
        // No listener yet is fine; the UI asks for current state when it opens.
        let _ = self.0.emit(name, event);
    }
}

fn internal(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, e.to_string())
}

/// Starts downloading a catalogue model into the configured folder; returns the job id.
/// Progress and the final state arrive as events.
#[tauri::command]
pub async fn download_model(
    app: tauri::AppHandle,
    manager: State<'_, Arc<ModelManager>>,
    settings: State<'_, SettingsState>,
    policy: State<'_, Arc<crate::policy::PolicyGate>>,
    artifact_id: String,
) -> Result<String, SayAIError> {
    let catalogue = crate::models::shipped_catalogue()?;
    let artifact = find(&catalogue, &artifact_id)?.clone();
    let root = PathBuf::from(settings.get().model_root);
    // The user clicked Download, so this is allowed even in Local-only (ARCH §6.3).
    policy.check(crate::policy::NetworkOp::ModelDownload {
        user_initiated: true,
    })?;
    let (job_id, cancel) = manager.begin(&artifact, &root)?;

    let (m, job, version) = (
        Arc::clone(&manager),
        job_id.clone(),
        catalogue.catalogue_version.clone(),
    );
    tauri::async_runtime::spawn(async move {
        let free = {
            let r = root.to_string_lossy().into_owned();
            tauri::async_runtime::spawn_blocking(move || {
                sayai_platform::hardware::free_space(&r).value().copied()
            })
            .await
            .ok()
            .flatten()
        };
        // The outcome is reported through events and the job row.
        let _ = m.run(&job, &artifact, &version, &root, free, &cancel).await;
        crate::tray::refresh_menu(&app);
    });
    Ok(job_id)
}

#[tauri::command]
pub fn cancel_model_download(manager: State<'_, Arc<ModelManager>>, job_id: Option<String>) {
    manager.cancel(job_id.as_deref());
}

#[tauri::command]
pub async fn list_installed_models(
    manager: State<'_, Arc<ModelManager>>,
    settings: State<'_, SettingsState>,
) -> Result<Vec<InstalledModel>, SayAIError> {
    let m = Arc::clone(&manager);
    let root = PathBuf::from(settings.get().model_root);
    tauri::async_runtime::spawn_blocking(move || {
        // Files the user dropped into the folder show up as custom models.
        if let Ok(catalogue) = crate::models::shipped_catalogue() {
            let _ = m.adopt_custom(&catalogue, &root);
        }
        m.list()
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub fn activate_model(
    app: tauri::AppHandle,
    manager: State<'_, Arc<ModelManager>>,
    artifact_id: String,
) -> Result<(), SayAIError> {
    manager.activate(&artifact_id)?;
    crate::tray::refresh_menu(&app);
    Ok(())
}

#[tauri::command]
pub async fn delete_model(
    app: tauri::AppHandle,
    manager: State<'_, Arc<ModelManager>>,
    artifact_id: String,
) -> Result<(), SayAIError> {
    let m = Arc::clone(&manager);
    let result = tauri::async_runtime::spawn_blocking(move || m.delete(&artifact_id))
        .await
        .map_err(internal)?;
    crate::tray::refresh_menu(&app);
    result
}

/// Builds the model manager on the app's database and cleans up after a previous run
/// (interrupted downloads → failed, vanished files → missing).
pub fn init<R: Runtime>(
    app: &AppHandle<R>,
    db: crate::app_db::Db,
) -> Result<Arc<ModelManager>, SayAIError> {
    let manager = ModelManager::new(db, Arc::new(TauriDownloadEvents(app.clone())))?;
    manager.fail_interrupted_jobs()?;
    manager.reverify()?;
    Ok(Arc::new(manager))
}
