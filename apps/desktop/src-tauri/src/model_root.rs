//! Model folder commands (ADR-016): show the current and suggested folder, and let
//! the user pick another one. Existing installs keep their absolute paths (MOD-04).

use std::path::Path;
use std::sync::Mutex;

use sayai_core::error::SayAIError;
use sayai_core::model_root::ModelRootInfo;
use sayai_core::models_preflight::validate_model_root;
use sayai_core::settings::AppSettings;
use tauri::State;

use crate::hardware::HardwareCache;

/// The app's settings, in memory and (when a database is attached) saved on change.
pub struct SettingsState {
    current: Mutex<AppSettings>,
    db: Option<crate::app_db::Db>,
}

impl SettingsState {
    pub fn new(settings: AppSettings, db: Option<crate::app_db::Db>) -> Self {
        Self {
            current: Mutex::new(settings),
            db,
        }
    }

    pub fn get(&self) -> AppSettings {
        self.current
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Changes settings atomically: `change` sees the current value and the result is
    /// validated and saved under one lock, so two concurrent changes can't undo each
    /// other (a get-then-replace could). Returns the saved settings.
    pub fn update(&self, change: impl FnOnce(&mut AppSettings)) -> Result<AppSettings, SayAIError> {
        let mut guard = self.current.lock().unwrap_or_else(|p| p.into_inner());
        let mut next = guard.clone();
        change(&mut next);
        next.validate()?;
        if let Some(db) = &self.db {
            crate::app_db::save_settings(db, &next)?;
        }
        *guard = next.clone();
        Ok(next)
    }

    /// Validates, saves, then updates memory — a failed save changes nothing.
    pub fn replace(&self, next: AppSettings) -> Result<(), SayAIError> {
        next.validate()?;
        let mut guard = self.current.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(db) = &self.db {
            crate::app_db::save_settings(db, &next)?;
        }
        *guard = next;
        Ok(())
    }

    fn set_model_root(&self, root: String) -> Result<(), SayAIError> {
        let mut next = self.get();
        next.model_root = root;
        self.replace(next)
    }
}

fn info(current: String) -> ModelRootInfo {
    let free = sayai_platform::hardware::free_space(&current);
    ModelRootInfo {
        free_bytes: free.value().copied(),
        suggested: sayai_platform::hardware::suggested_model_root(),
        current,
    }
}

#[tauri::command]
pub async fn get_model_root(
    settings: State<'_, SettingsState>,
) -> Result<ModelRootInfo, SayAIError> {
    let current = settings.get().model_root;
    tauri::async_runtime::spawn_blocking(move || info(current))
        .await
        .map_err(|e| SayAIError::new(sayai_core::error::ErrorCode::Internal, e.to_string()))
}

/// Uses `path` for future downloads after checking it is absolute, a folder (created
/// if missing) and writable. Free space is checked per download, not here.
#[tauri::command]
pub async fn set_model_root(
    settings: State<'_, SettingsState>,
    cache: State<'_, HardwareCache>,
    path: String,
) -> Result<ModelRootInfo, SayAIError> {
    let candidate = path.trim().to_string();
    let checked = candidate.clone();
    let check = tauri::async_runtime::spawn_blocking(move || {
        // Pure checks first, so a relative path never creates anything on disk.
        validate_model_root(
            &checked,
            &sayai_core::models_preflight::RootCheck {
                exists: true,
                is_dir: true,
                writable: true,
            },
        )?;
        let check = sayai_models::preflight::check_root(Path::new(&checked));
        validate_model_root(&checked, &check)?;
        Ok::<_, SayAIError>(info(checked))
    })
    .await
    .map_err(|e| SayAIError::new(sayai_core::error::ErrorCode::Internal, e.to_string()))??;
    settings.set_model_root(candidate)?;
    // Free disk space in the hardware profile refers to the model folder.
    cache.clear();
    Ok(check)
}

/// Opens the current model folder in File Explorer (Models page). Only the configured
/// folder is ever opened, never a path sent by the UI.
#[tauri::command]
pub fn open_model_folder(settings: State<'_, SettingsState>) -> Result<(), SayAIError> {
    let root = settings.get().model_root;
    if !Path::new(&root).is_dir() {
        return Err(SayAIError::new(
            sayai_core::error::ErrorCode::ModelFileMissing,
            "The model folder does not exist yet. It is created with the first download.",
        ));
    }
    #[cfg(windows)]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(&root)
        .spawn()
        .map(|_| ())
        .map_err(|e| SayAIError::new(sayai_core::error::ErrorCode::Internal, e.to_string()))
}

#[cfg(test)]
mod model_root_tests {
    use super::*;

    fn state() -> SettingsState {
        SettingsState::new(AppSettings::defaults(r"D:\SayAI\models", "en"), None)
    }

    #[test]
    fn update_changes_atomically_and_rejects_invalid_changes() {
        let s = state();
        let saved = s.update(|x| x.local_only = true).unwrap();
        assert!(saved.local_only && s.get().local_only);
        // Two concurrent toggles can't undo each other: each sees the latest value.
        std::thread::scope(|t| {
            t.spawn(|| s.update(|x| x.ui.close_to_tray = false).unwrap());
            t.spawn(|| s.update(|x| x.local_only = false).unwrap());
        });
        assert!(!s.get().ui.close_to_tray && !s.get().local_only);
        // An invalid change leaves everything as it was.
        assert!(s
            .update(|x| x.insertion.paste_restore_delay_ms = 5)
            .is_err());
        assert_ne!(s.get().insertion.paste_restore_delay_ms, 5);
    }

    #[test]
    fn accepts_an_absolute_folder() {
        let s = state();
        s.set_model_root(r"E:\models\sayai".into()).unwrap();
        assert_eq!(s.get().model_root, r"E:\models\sayai");
    }

    #[test]
    fn rejects_a_relative_folder_and_keeps_the_old_one() {
        let s = state();
        let err = s.set_model_root("models".into()).unwrap_err();
        assert_eq!(err.code, sayai_core::error::ErrorCode::SettingsInvalid);
        assert_eq!(s.get().model_root, r"D:\SayAI\models");
    }

    #[test]
    fn info_reports_free_space_for_an_existing_folder() {
        let tmp = std::env::temp_dir().to_string_lossy().into_owned();
        let i = info(tmp.clone());
        assert_eq!(i.current, tmp);
        assert!(!i.suggested.is_empty());
        if cfg!(windows) {
            assert!(i.free_bytes.is_some_and(|b| b > 0));
        }
    }
}
