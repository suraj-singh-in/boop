//! SayAI desktop shell: wires Tauri to the SayAI crates.

pub mod app_db;
pub mod benchmark;
pub mod devices;
pub mod hardware;
pub mod history_commands;
pub mod hotkeys;
pub mod mic_test;
pub mod model_commands;
pub mod model_manager;
pub mod model_root;
pub mod models;
pub mod notes_commands;
pub mod overlay;
pub mod policy;
pub mod session;
pub mod settings_commands;
pub mod speech_providers;
pub mod tray;

use std::sync::{Arc, Mutex};

use sayai_audio::{AudioSource, CpalSource};
use sayai_core::events::AUDIO_LEVEL;
use sayai_core::settings::AppSettings;
use sayai_platform::insertion::TextInserter;
use tauri::{AppHandle, Emitter, Manager};

use devices::{
    list_input_devices, set_input_device, start_mic_test, stop_mic_test, SelectedDevice,
};
use hotkeys::HotkeyManager;
use mic_test::MicTester;
use session::commands::{
    cancel_capture, get_capture_state, pause_capture, resume_capture, start_capture, stop_capture,
};
use session::coordinator::{Coordinator, CoordinatorDeps};
use session::tauri_sink::TauriSink;
use tray::TrayCommand;

/// Starts the Tauri application. Exits the process if the runtime cannot start.
pub fn run() {
    let result = tauri::Builder::default()
        // Shortcuts are registered from Rust (hotkeys.rs); the webview gets no permission.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        // Native "choose folder" dialog for the model folder (PathField).
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            setup(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_capture,
            stop_capture,
            cancel_capture,
            get_capture_state,
            pause_capture,
            resume_capture,
            list_input_devices,
            set_input_device,
            start_mic_test,
            stop_mic_test,
            hardware::get_hardware_profile,
            hardware::rescan_hardware,
            model_root::get_model_root,
            model_root::set_model_root,
            model_root::open_model_folder,
            settings_commands::get_settings,
            settings_commands::update_settings,
            settings_commands::set_secret,
            settings_commands::has_secret,
            settings_commands::delete_secret,
            model_commands::download_model,
            model_commands::cancel_model_download,
            model_commands::list_installed_models,
            model_commands::activate_model,
            model_commands::delete_model,
            models::get_model_recommendations,
            models::get_model_catalogue,
            benchmark::run_benchmark,
            history_commands::search_history,
            history_commands::get_usage_stats,
            history_commands::get_transcript,
            history_commands::update_transcript_text,
            history_commands::delete_transcript,
            history_commands::delete_all_history,
            history_commands::export_transcript,
            notes_commands::list_notes,
            notes_commands::get_note,
            notes_commands::create_note,
            notes_commands::update_note,
            notes_commands::delete_note,
            notes_commands::export_note,
            speech_providers::list_speech_providers,
            speech_providers::save_speech_provider,
            speech_providers::delete_speech_provider,
            speech_providers::test_speech_provider,
            speech_providers::select_speech_provider,
            speech_providers::accept_provider_disclosure
        ])
        .run(tauri::generate_context!());
    if let Err(err) = result {
        // No logger exists yet at this point; stderr is the only channel.
        eprintln!("SayAI failed to start: {err}");
        std::process::exit(1);
    }
}

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // The database lives in the app-data folder; models live in the chosen model folder.
    // A database from a newer SayAI is refused here and the app exits with the message.
    let db = app_db::open(&app.path().app_data_dir()?)?;
    // Saved settings, or first-run defaults with the suggested folder (ADR-016).
    let settings =
        app_db::load_or_init_settings(&db, sayai_platform::hardware::suggested_model_root)?;
    app_db::start_retention_task(Arc::clone(&db));

    let policy = Arc::new(policy::PolicyGate::new(settings.local_only));
    // Settings must be managed before anything that reads them at run time.
    app.manage(model_root::SettingsState::new(
        settings.clone(),
        Some(Arc::clone(&db)),
    ));
    let models = model_commands::init(app, Arc::clone(&db))?;
    // Configured speech providers by id, restored from the database at startup.
    let registry = Arc::new(sayai_stt::ProviderRegistry::new());
    // API keys live only in Windows Credential Manager (SECURITY_PRIVACY §4).
    let secrets = settings_commands::Secrets(Arc::new(sayai_platform::secrets::VaultStore));
    {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        if let Err(err) = speech_providers::load_registry(&conn, secrets.0.as_ref(), &registry) {
            eprintln!("SayAI could not load speech providers: {err}");
        }
    }

    let selected = SelectedDevice(Arc::new(Mutex::new(settings.input_device_id.clone())));
    let device = selected.clone();
    let providers = Arc::new(session::wiring::AppProviders::new(
        app.clone(),
        Arc::clone(&registry),
        Arc::clone(&models),
        Arc::clone(&db),
    ));
    // Adopt verified model files already on disk, make one active if none is, then
    // load it so the first dictation is fast. Hashing large models takes seconds, so
    // this runs in the background.
    {
        let (models, providers, root) = (
            Arc::clone(&models),
            Arc::clone(&providers),
            std::path::PathBuf::from(settings.model_root.clone()),
        );
        tauri::async_runtime::spawn(async move {
            let prep = tauri::async_runtime::spawn_blocking(move || {
                if let Ok(catalogue) = crate::models::shipped_catalogue() {
                    let _ = models.adopt_existing(&catalogue, &root);
                }
                let _ = models.ensure_active();
            });
            let _ = prep.await;
            providers.warm_up().await;
        });
    }
    let coordinator = Coordinator::new(CoordinatorDeps {
        source: Arc::new(move || Box::new(CpalSource::new(device.get())) as Box<dyn AudioSource>),
        providers: Arc::clone(&providers) as Arc<dyn session::coordinator::ProviderResolver>,
        inserter: inserter(&settings)?,
        events: Arc::new(TauriSink::new(app.clone())),
        runtime: tauri::async_runtime::handle().inner().clone(),
        policy: Arc::clone(&policy),
        history: Some(Arc::new(session::wiring::DbHistory {
            app: app.clone(),
            db: Arc::clone(&db),
        })),
    });

    let mut hotkeys = HotkeyManager::default();
    if let Err(err) = hotkeys.apply(
        app,
        &settings.hotkeys,
        trigger_handler(app, &coordinator, settings.hotkeys.mode),
    ) {
        // Settings shows the hotkey problem; the app still runs.
        eprintln!("SayAI hotkey unavailable: {err}");
    }

    tray::build_tray(app, settings.local_only, |app, command| match command {
        // "New note" opens the window until the notes screen (T-072) can stop a note.
        TrayCommand::OpenMain | TrayCommand::NewNote => show_main(app),
        // The check item toggles itself; persist it and update the policy gate.
        TrayCommand::ToggleLocalOnly => settings_commands::toggle_local_only(app),
        TrayCommand::Quit => app.exit(0),
    })?;

    let test_device = selected.clone();
    let level_app = app.clone();
    app.manage(MicTester::new(
        Arc::new(move || Box::new(CpalSource::new(test_device.get())) as Box<dyn AudioSource>),
        Arc::new(move |level| {
            let _ = level_app.emit(AUDIO_LEVEL, level);
        }),
    ));

    app.manage(models);
    // The speed test reuses the warm local provider.
    app.manage(providers);
    app.manage(hardware::HardwareCache::default());
    app.manage(policy);
    app.manage(registry);
    app.manage(secrets);
    // Commands that read or write history and notes take `State<app_db::Db>`.
    app.manage(db);
    app.manage(selected);
    app.manage(coordinator);
    app.manage(Mutex::new(hotkeys));
    Ok(())
}

/// What the dictation hotkey does: start/stop capture via the coordinator. Used at
/// startup and when settings change the hotkey.
pub fn trigger_handler(
    app: &AppHandle,
    coordinator: &Arc<Coordinator>,
    mode: sayai_core::settings::HotkeyMode,
) -> hotkeys::SignalHandler {
    let target = Arc::clone(coordinator);
    let app = app.clone();
    Arc::new(move |signal| {
        // Dictation wins over a running microphone test: one stream, one level feed.
        if signal == sayai_core::trigger::TriggerSignal::Pressed {
            if let Some(tester) = app.try_state::<MicTester>() {
                tester.stop();
            }
        }
        target.handle_trigger(mode, signal);
    })
}

fn show_main<R: tauri::Runtime>(app: &AppHandle<R>) {
    if let Some(win) = app.get_webview_window("main") {
        // Best effort: a window mid-close can refuse these.
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg(windows)]
fn inserter(
    settings: &AppSettings,
) -> Result<Arc<Mutex<dyn TextInserter + Send>>, Box<dyn std::error::Error>> {
    let inserter =
        sayai_platform::insertion::windows::windows_inserter(settings.insertion.clone())?;
    Ok(Arc::new(Mutex::new(inserter)))
}

#[cfg(not(windows))]
fn inserter(
    _settings: &AppSettings,
) -> Result<Arc<Mutex<dyn TextInserter + Send>>, Box<dyn std::error::Error>> {
    Ok(Arc::new(Mutex::new(
        sayai_platform::insertion::MockInserter::default(),
    )))
}

#[cfg(test)]
mod tests {
    // Scripts, the installer and the credential-vault service name rely on these values.
    #[test]
    fn app_identity_matches_spec() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], "app.sayai.desktop");
        assert_eq!(conf["productName"], "SayAI");
    }
}
