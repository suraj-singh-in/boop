//! Boop desktop shell: wires Tauri to the Boop crates.

pub mod ai_actions;
#[cfg(test)]
mod ai_cmd_tests;
pub mod ai_providers;
pub mod app_db;
pub mod audio_files;
pub mod benchmark;
pub mod cli;
pub mod devices;
pub mod diagnostics;
pub mod hardware;
pub mod history_commands;
pub mod hotkeys;
pub mod import_audio;
pub mod logging;
pub mod mic_test;
pub mod model_commands;
pub mod model_manager;
pub mod model_root;
pub mod models;
pub mod notes_commands;
pub mod ollama_setup;
pub mod overlay;
pub mod permissions;
pub mod policy;
pub mod session;
pub mod settings_commands;
pub mod sounds;
pub mod speech_providers;
pub mod tray;
pub mod updates;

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
        // One Boop at a time: a second copy would install a second Caps Lock hook and
        // paste twice. Starting it again just brings the running window forward.
        // Registered first, as the plugin requires.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            run_cli(app, cli::parse_command(&args));
        }))
        // Shortcuts are registered from Rust (hotkeys.rs); the webview gets no permission.
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        // Native "choose folder" dialog for the model folder (PathField).
        .plugin(tauri_plugin_dialog::init())
        // "Launch at login" writes the Windows Run entry; only Rust uses it.
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() != "main" {
                    return;
                }
                // Before onboarding is done there is no tray to come back from, so
                // closing the window quits.
                let to_tray = window
                    .app_handle()
                    .try_state::<model_root::SettingsState>()
                    .is_none_or(|s| {
                        let ui = s.get().ui;
                        ui.close_to_tray && ui.onboarding_completed
                    });
                match close_action(to_tray) {
                    CloseAction::HideToTray => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    CloseAction::Quit => window.app_handle().exit(0),
                }
            }
        })
        .setup(|app| {
            setup(app.handle())?;
            // Mini bar: the overlay stays visible as a small translucent bar.
            overlay::start_hover_watch(app.handle().clone());
            // Once the event loop runs (window and monitors ready), show the idle bar.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1_500));
                overlay::refresh_idle(&handle);
            });
            // T-117: signed auto-updates, only in builds configured with a real key.
            if updates::init(app.handle()) {
                updates::check_in_background(app.handle().clone());
            }
            // T-113: --start-hidden (e.g. from a start-up shortcut) stays in the tray.
            let args: Vec<String> = std::env::args().collect();
            let onboarded = app
                .try_state::<model_root::SettingsState>()
                .is_some_and(|s| s.get().ui.onboarding_completed);
            // Before onboarding there is no tray to come back from: always show the window.
            if cli::parse_startup(&args).start_hidden && onboarded {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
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
            diagnostics::get_diagnostics,
            diagnostics::open_folder,
            permissions::mac_permissions,
            hardware::get_hardware_profile,
            hardware::rescan_hardware,
            hardware::list_gpus,
            ollama_setup::ollama_status,
            ollama_setup::install_ollama,
            ollama_setup::pull_ollama_model,
            ollama_setup::suggest_ai_model,
            model_root::get_model_root,
            model_root::set_model_root,
            model_root::open_model_folder,
            sounds::preview_cue,
            audio_files::get_session_audio,
            import_audio::import_audio,
            import_audio::cancel_import,
            updates::check_for_update,
            updates::install_update,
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
            speech_providers::accept_provider_disclosure,
            ai_providers::list_ai_providers,
            ai_providers::save_ai_provider,
            ai_providers::delete_ai_provider,
            ai_providers::accept_ai_disclosure,
            ai_providers::select_ai_provider,
            ai_providers::test_ai_provider,
            ai_providers::list_ai_models,
            ai_actions::run_text_action,
            ai_actions::cancel_text_action,
            ai_actions::list_ai_results
        ])
        .run(tauri::generate_context!());
    if let Err(err) = result {
        // No logger exists yet at this point; stderr is the only channel.
        eprintln!("Boop failed to start: {err}");
        std::process::exit(1);
    }
}

/// Keeps the log writer alive (dropping it flushes and closes the file).
pub struct LogGuard(pub Option<tracing_appender::non_blocking::WorkerGuard>);

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(dir) = app.path().app_log_dir() {
        app.manage(LogGuard(logging::init(&dir)));
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Boop starting");
    // The database lives in the app-data folder; models live in the chosen model folder.
    // A database from a newer Boop is refused here and the app exits with the message.
    let db = app_db::open(&app.path().app_data_dir()?)?;
    // Saved settings, or first-run defaults with the suggested folder (ADR-016).
    let settings =
        app_db::load_or_init_settings(&db, sayai_platform::hardware::suggested_model_root)?;
    app_db::start_retention_task(Arc::clone(&db), audio_files::audio_dir(app));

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
            tracing::warn!(%err, "could not load speech providers");
        }
    }

    // AI providers: Ollama (built in) and saved ones whose key can be read.
    let ai_registry = Arc::new(sayai_ai::AiRegistry::new());
    {
        let conn = db.lock().unwrap_or_else(|p| p.into_inner());
        if let Err(err) = ai_providers::load_registry(&conn, secrets.0.as_ref(), &ai_registry) {
            tracing::warn!(%err, "could not load AI providers");
        }
    }
    app.manage(Arc::clone(&ai_registry));
    app.manage(Arc::new(ai_actions::RunningActions::default()));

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
                    let _ = models.adopt_custom(&catalogue, &root);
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
        polisher: Some(Arc::new(session::wiring::AppPolisher {
            app: app.clone(),
            db: Arc::clone(&db),
            registry: Arc::clone(&ai_registry),
            policy: Arc::clone(&policy),
        })),
        control: Some(Arc::new(Mutex::new(Box::new(BoopAwareControl {
            app: app.clone(),
            inner: sayai_platform::control::system_control(),
        })))),
        commander: Some(Arc::new(session::wiring::AppCommander {
            app: app.clone(),
            db: Arc::clone(&db),
            registry: Arc::clone(&ai_registry),
            policy: Arc::clone(&policy),
        })),
    });

    let mut hotkeys = HotkeyManager::default();
    if let Err(err) = hotkeys.apply(
        app,
        &settings.hotkeys,
        trigger_handler(app, &coordinator, settings.hotkeys.mode),
    ) {
        // Settings shows the hotkey problem; the app still runs.
        tracing::warn!(%err, "dictation hotkey unavailable");
    }
    if let Err(err) = hotkeys.apply_note(
        app,
        settings.hotkeys.note.as_deref(),
        note_handler(&coordinator),
    ) {
        tracing::warn!(%err, "notes hotkey unavailable");
    }
    if let Err(err) = hotkeys.apply_command(
        app,
        settings.hotkeys.command.as_deref(),
        command_handler(&coordinator),
    ) {
        tracing::warn!(%err, "command hotkey unavailable");
    }

    // The tray appears once onboarding is done (a first run shows only the setup).
    if settings.ui.onboarding_completed {
        build_app_tray(app)?;
    }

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
    app.manage(import_audio::ImportState::default());
    app.manage(hardware::HardwareCache::default());
    app.manage(policy);
    app.manage(registry);
    app.manage(secrets);
    // Commands that read or write history and notes take `State<app_db::Db>`.
    app.manage(db);
    app.manage(selected);
    app.manage(coordinator);
    app.manage(Mutex::new(hotkeys));
    // Keep the Windows login entry in step with the saved setting (e.g. after reinstall).
    if let Err(err) = settings_commands::apply_launch_at_login(app, settings.ui.launch_at_login) {
        tracing::warn!(%err, "could not update launch at login");
    }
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

/// What closing the main window does (Settings → General → "Close to tray").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    /// Keep running in the tray so the hotkey still works.
    HideToTray,
    Quit,
}

pub fn close_action(close_to_tray: bool) -> CloseAction {
    if close_to_tray {
        CloseAction::HideToTray
    } else {
        CloseAction::Quit
    }
}

/// Voice control, plus "open Boop" (it isn't in the Start menu when run from a build
/// folder): that brings Boop's own window forward.
struct BoopAwareControl<R: tauri::Runtime> {
    app: AppHandle<R>,
    inner: Box<dyn sayai_platform::control::ComputerControl>,
}

impl<R: tauri::Runtime> BoopAwareControl<R> {
    fn is_me(&self, name: &str) -> bool {
        let me = [sayai_platform::control::apps::AppEntry {
            name: self.app.package_info().name.clone(),
            path: std::path::PathBuf::new(),
        }];
        sayai_platform::control::apps::best_match(name, &me).is_some()
    }
}

impl<R: tauri::Runtime> sayai_platform::control::ComputerControl for BoopAwareControl<R> {
    fn knows_app(&self, name: &str) -> bool {
        self.is_me(name) || self.inner.knows_app(name)
    }

    fn perform(
        &mut self,
        action: &sayai_core::voice_control::ComputerAction,
    ) -> Result<String, sayai_core::error::SayAIError> {
        use sayai_core::voice_control::ComputerAction;
        if let ComputerAction::OpenApp { name } = action {
            // This app, by its own product name (tauri.conf.json), installed or not.
            if self.is_me(name) {
                show_main(&self.app);
                return Ok(format!("Opened {}", self.app.package_info().name));
            }
        }
        self.inner.perform(action)
    }
}

/// What the Command-mode hotkey does: hold to speak an instruction, release to apply it.
pub fn command_handler(coordinator: &Arc<Coordinator>) -> hotkeys::CommandHandler {
    let target = Arc::clone(coordinator);
    Arc::new(move |signal| target.handle_command_trigger(signal))
}

/// The tray icon and its menu. Created at start-up after onboarding, or when
/// onboarding finishes; a second call is a no-op.
pub(crate) fn build_app_tray(app: &AppHandle) -> tauri::Result<()> {
    if app.tray_by_id(tray::TRAY_ID).is_some() {
        return Ok(());
    }
    let local_only = app
        .try_state::<model_root::SettingsState>()
        .is_some_and(|s| s.get().local_only);
    tray::build_tray(app, local_only, |app, command| match command {
        // "New note" opens the window until the notes screen (T-072) can stop a note.
        TrayCommand::OpenMain | TrayCommand::NewNote => show_main(app),
        // The check item toggles itself; persist it and update the policy gate.
        TrayCommand::ToggleLocalOnly => settings_commands::toggle_local_only(app),
        TrayCommand::Quit => app.exit(0),
    })
}

/// What the notes hotkey does: start or stop a note recording.
pub fn note_handler(coordinator: &Arc<Coordinator>) -> hotkeys::NoteHandler {
    let target = Arc::clone(coordinator);
    Arc::new(move || target.toggle_note())
}

/// A second launch's command line (T-113): `--toggle`, `--start`, `--stop`, `--cancel`,
/// `--note`, or nothing (show the window).
fn run_cli<R: tauri::Runtime>(app: &AppHandle<R>, command: cli::CliCommand) {
    use cli::CliCommand;
    use sayai_core::domain::CaptureMode;
    let Some(coordinator) = app.try_state::<Arc<Coordinator>>() else {
        show_main(app);
        return;
    };
    let coordinator = Arc::clone(&coordinator);
    tracing::info!(target: "cli", command = ?command, "command line");
    match command {
        CliCommand::Show => show_main(app),
        CliCommand::Toggle if coordinator.is_busy() => coordinator.stop(),
        CliCommand::Toggle | CliCommand::Start => {
            // Already recording or no model: the coordinator reports it through events.
            let _ = coordinator.start(CaptureMode::Dictation);
        }
        CliCommand::Stop => coordinator.stop(),
        CliCommand::Cancel => coordinator.cancel(),
        CliCommand::Note => coordinator.toggle_note(),
    }
}

pub(crate) fn show_main<R: tauri::Runtime>(app: &AppHandle<R>) {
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

#[cfg(target_os = "macos")]
fn inserter(
    settings: &AppSettings,
) -> Result<Arc<Mutex<dyn TextInserter + Send>>, Box<dyn std::error::Error>> {
    let inserter = sayai_platform::insertion::macos::macos_inserter(settings.insertion.clone())?;
    Ok(Arc::new(Mutex::new(inserter)))
}

#[cfg(not(any(windows, target_os = "macos")))]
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
    fn closing_the_main_window_hides_to_tray_or_quits() {
        assert_eq!(super::close_action(true), super::CloseAction::HideToTray);
        assert_eq!(super::close_action(false), super::CloseAction::Quit);
    }

    #[test]
    fn app_identity_matches_spec() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], "app.sayai.desktop");
        assert_eq!(conf["productName"], "Boop");
    }
}
