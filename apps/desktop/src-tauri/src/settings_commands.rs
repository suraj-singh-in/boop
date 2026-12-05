//! Settings and secret commands (T-049, SECURITY_PRIVACY §4).
//!
//! Secrets go straight to the credential vault; the UI only ever gets
//! `{ exists, mask }` back. Nothing here logs or returns a secret value.

use std::sync::{Arc, Mutex};

use sayai_core::error::{ErrorCode, SayAIError};
use sayai_core::secrets::SecretStatus;
use sayai_core::settings::AppSettings;
use sayai_platform::secrets::{self as vault, SecretStore};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::hotkeys::HotkeyManager;
use crate::model_root::SettingsState;
use crate::session::coordinator::Coordinator;

pub const SETTINGS_CHANGED: &str = "settings_changed";

/// The vault, shared so tests can swap in a memory store.
pub struct Secrets(pub Arc<dyn SecretStore>);

fn internal(e: impl std::fmt::Display) -> SayAIError {
    SayAIError::new(ErrorCode::Internal, e.to_string())
}

#[tauri::command]
pub fn get_settings(settings: State<'_, SettingsState>) -> AppSettings {
    settings.get()
}

/// Validates and saves; re-registers the hotkey if it changed. If the new hotkey can't
/// be registered (taken by another app), the old settings stay and the old hotkey is
/// restored, so the user is never left without a trigger.
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    hotkeys: State<'_, Mutex<HotkeyManager>>,
    coordinator: State<'_, Arc<Coordinator>>,
    next: AppSettings,
) -> Result<AppSettings, SayAIError> {
    next.validate()?;
    let previous = settings.get();
    if next.hotkeys != previous.hotkeys {
        let mut manager = hotkeys.lock().unwrap_or_else(|p| p.into_inner());
        let handler = crate::trigger_handler(&app, &coordinator, next.hotkeys.mode);
        let applied = manager
            .apply(&app, &next.hotkeys, handler)
            .and_then(|()| {
                manager.apply_note(
                    &app,
                    next.hotkeys.note.as_deref(),
                    crate::note_handler(&coordinator),
                )
            })
            .and_then(|()| {
                manager.apply_command(
                    &app,
                    next.hotkeys.command.as_deref(),
                    crate::command_handler(&coordinator),
                )
            });
        if let Err(e) = applied {
            // Shown to the user as a short message; the log keeps the reason.
            tracing::warn!(err = %e, "hotkey change failed; previous hotkeys restored");
            let restore = crate::trigger_handler(&app, &coordinator, previous.hotkeys.mode);
            // Best effort: the previous bindings worked a moment ago.
            let _ = manager.apply(&app, &previous.hotkeys, restore);
            let _ = manager.apply_note(
                &app,
                previous.hotkeys.note.as_deref(),
                crate::note_handler(&coordinator),
            );
            let _ = manager.apply_command(
                &app,
                previous.hotkeys.command.as_deref(),
                crate::command_handler(&coordinator),
            );
            return Err(e);
        }
    }
    // If anything below fails, the hotkeys registered above go back to the old ones,
    // so the keys that work always match the settings that are saved.
    let restore_hotkeys = || {
        if next.hotkeys != previous.hotkeys {
            let mut manager = hotkeys.lock().unwrap_or_else(|p| p.into_inner());
            let handler = crate::trigger_handler(&app, &coordinator, previous.hotkeys.mode);
            let _ = manager.apply(&app, &previous.hotkeys, handler);
            let _ = manager.apply_note(
                &app,
                previous.hotkeys.note.as_deref(),
                crate::note_handler(&coordinator),
            );
            let _ = manager.apply_command(
                &app,
                previous.hotkeys.command.as_deref(),
                crate::command_handler(&coordinator),
            );
        }
    };
    let login_changed = next.ui.launch_at_login != previous.ui.launch_at_login;
    if login_changed {
        if let Err(e) = apply_launch_at_login(&app, next.ui.launch_at_login) {
            restore_hotkeys();
            return Err(e);
        }
    }
    if let Err(e) = settings.replace(next.clone()) {
        restore_hotkeys();
        if login_changed {
            let _ = apply_launch_at_login(&app, previous.ui.launch_at_login);
        }
        return Err(e);
    }
    if let Some(gate) = app.try_state::<Arc<crate::policy::PolicyGate>>() {
        gate.set_local_only(next.local_only);
    }
    // UI windows refresh from this; no listener yet is fine.
    let _ = app.emit(SETTINGS_CHANGED, &next);
    // Onboarding just finished: the tray appears now.
    if next.ui.onboarding_completed && !previous.ui.onboarding_completed {
        if let Err(err) = crate::build_app_tray(&app) {
            tracing::warn!(%err, "tray unavailable");
        }
    }
    crate::tray::refresh_menu(&app);
    // Mini bar on/off or a new overlay position applies right away.
    crate::overlay::refresh_idle(&app);
    Ok(next)
}

/// Adds or removes Boop from the apps Windows starts at sign-in.
pub fn apply_launch_at_login(app: &AppHandle, enabled: bool) -> Result<(), SayAIError> {
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    let already = launcher.is_enabled().unwrap_or(false);
    let result = match (enabled, already) {
        (true, false) => launcher.enable(),
        (false, true) => launcher.disable(),
        _ => Ok(()),
    };
    result.map_err(|e| {
        SayAIError::new(
            ErrorCode::SettingsInvalid,
            format!("Windows refused to change launch at login: {e}"),
        )
    })
}

/// Tray "Local-only" toggle: flip, save, update the gate, tell the UI.
pub fn toggle_local_only(app: &AppHandle) {
    let (Some(settings), Some(gate)) = (
        app.try_state::<SettingsState>(),
        app.try_state::<Arc<crate::policy::PolicyGate>>(),
    ) else {
        return;
    };
    // A failed save leaves the old value everywhere; the menu check re-syncs on next open.
    if let Ok(next) = settings.update(|s| s.local_only = !s.local_only) {
        gate.set_local_only(next.local_only);
        let _ = app.emit(SETTINGS_CHANGED, &next);
    }
}

/// Stores an API key in Windows Credential Manager; returns its display mask.
#[tauri::command]
pub async fn set_secret(
    secrets: State<'_, Secrets>,
    secret_ref: String,
    value: String,
) -> Result<String, SayAIError> {
    let store = Arc::clone(&secrets.0);
    tauri::async_runtime::spawn_blocking(move || {
        vault::set_secret(store.as_ref(), &secret_ref, &value)
    })
    .await
    .map_err(internal)?
}

#[tauri::command]
pub async fn has_secret(
    secrets: State<'_, Secrets>,
    secret_ref: String,
) -> Result<SecretStatus, SayAIError> {
    let store = Arc::clone(&secrets.0);
    tauri::async_runtime::spawn_blocking(move || vault::secret_status(store.as_ref(), &secret_ref))
        .await
        .map_err(internal)?
}

#[tauri::command]
pub async fn delete_secret(
    secrets: State<'_, Secrets>,
    secret_ref: String,
) -> Result<(), SayAIError> {
    let store = Arc::clone(&secrets.0);
    tauri::async_runtime::spawn_blocking(move || vault::delete_secret(store.as_ref(), &secret_ref))
        .await
        .map_err(internal)?
}

#[cfg(test)]
mod settings_cmd {
    use super::*;
    use sayai_platform::secrets::MemoryStore;

    #[test]
    fn replace_validates_and_persists() {
        let mut conn = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();
        let db = Arc::new(Mutex::new(conn));
        let state = SettingsState::new(
            AppSettings::defaults(r"D:\SayAI\models", "en"),
            Some(db.clone()),
        );

        let mut bad = state.get();
        bad.insertion.paste_restore_delay_ms = 5;
        assert_eq!(
            state.replace(bad).unwrap_err().code,
            ErrorCode::SettingsInvalid
        );

        let mut good = state.get();
        // Ctrl for dictation clashes with the Ctrl Command key until that is changed.
        good.hotkeys.dictate = "Ctrl".into();
        assert!(state.replace(good.clone()).is_err());
        good.hotkeys.command = None;
        state.replace(good).unwrap();
        let saved = sayai_store::repo::settings::load(&db.lock().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(saved.hotkeys.dictate, "Ctrl");
    }

    /// PRIV-04: after configuring a provider with a key, the key appears nowhere in the
    /// database, in returned values, or in error messages.
    #[test]
    fn secrets_priv_04_key_never_reaches_db_or_messages() {
        const KEY: &str = "sk-ant-api03-PRIV04FAKEKEY-0123456789-zz99";
        let store = MemoryStore::default();
        let mut conn = sayai_store::db::open_in_memory().unwrap();
        sayai_store::migrate::migrate(&mut conn, sayai_store::migrate::MIGRATIONS).unwrap();

        let mask = vault::set_secret(&store, "provider/claude", KEY).unwrap();
        assert!(!mask.contains("PRIV04"));
        let row = sayai_store::repo::providers::ProviderConfigRow {
            id: "claude".into(),
            provider_type: "ai".into(),
            kind: "anthropic".into(),
            display_name: "Claude".into(),
            config_json: serde_json::json!({ "model": "claude-sonnet-5-5" }),
            secret_ref: Some("provider/claude".into()),
            is_enabled: true,
            created_at: String::new(),
            updated_at: String::new(),
        };
        sayai_store::repo::providers::insert(&conn, &row).unwrap();
        // Someone trying to stash the key in config is refused, without echoing it.
        let mut leaky = row.clone();
        leaky.id = "leaky".into();
        leaky.config_json = serde_json::json!({ "auth": { "api_key": KEY } });
        let e = sayai_store::repo::providers::insert(&conn, &leaky).unwrap_err();
        assert!(!e.message.contains(KEY));
        sayai_store::repo::settings::save(&conn, &AppSettings::defaults(r"D:\m", "en")).unwrap();

        // Dump every table as text and look for any part of the key.
        let tables: Vec<String> = {
            let mut s = conn
                .prepare("SELECT name FROM sqlite_master WHERE type='table'")
                .unwrap();
            s.query_map([], |r| r.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        let mut dump = String::new();
        for t in tables {
            let mut s = conn.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
            let cols = s.column_count();
            let mut rows = s.query([]).unwrap();
            while let Some(r) = rows.next().unwrap() {
                for i in 0..cols {
                    if let Ok(v) = r.get::<_, rusqlite_value::Value>(i) {
                        dump.push_str(&format!("{v:?}|"));
                    }
                }
            }
        }
        assert!(!dump.is_empty());
        assert!(
            !dump.contains("PRIV04FAKEKEY"),
            "key leaked into the database"
        );
        assert!(
            dump.contains("provider/claude"),
            "only the reference is stored"
        );

        // Defence in depth: the log redaction layer masks the key if it ever appears.
        let line = format!("calling provider with Bearer {KEY}");
        assert!(!sayai_core::redact::redact(&line).contains("PRIV04FAKEKEY"));
    }

    // rusqlite's dynamic value type, reached through sayai-store's re-export.
    mod rusqlite_value {
        pub use sayai_store::rusqlite_types::Value;
    }
}
