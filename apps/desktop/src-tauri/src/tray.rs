//! System tray: menu, icon states and tooltip (UI_SPEC S18, ARCHITECTURE §10).

use std::sync::Arc;

use sayai_core::domain::CaptureStatus;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Id of the single tray icon.
pub const TRAY_ID: &str = "sayai-tray";

/// Which icon the tray shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,
    Recording,
    Processing,
    Error,
}

/// Menu item ids, so `lib.rs` can route clicks.
pub mod menu_id {
    pub const OPEN: &str = "open";
    pub const NEW_NOTE: &str = "new_note";
    pub const LOCAL_ONLY: &str = "local_only";
    pub const QUIT: &str = "quit";
}

const LANG_PREFIX: &str = "lang:";
const MODEL_PREFIX: &str = "model:";
const NO_MODELS_ID: &str = "model_none";

/// Languages always offered in the tray, in order.
const COMMON_LANGUAGES: [&str; 4] = ["en", "hi", "hinglish", "auto"];

/// A click on a dynamic (language or model) item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicChoice {
    Language(String),
    Model(String),
}

/// Parses `lang:<code>` / `model:<artifact id>`; empty payloads are rejected.
pub fn parse_dynamic_id(id: &str) -> Option<DynamicChoice> {
    if let Some(code) = id.strip_prefix(LANG_PREFIX) {
        return (!code.is_empty()).then(|| DynamicChoice::Language(code.to_string()));
    }
    let artifact = id.strip_prefix(MODEL_PREFIX)?;
    (!artifact.is_empty()).then(|| DynamicChoice::Model(artifact.to_string()))
}

/// Menu id for a language code.
pub fn language_item_id(code: &str) -> String {
    format!("{LANG_PREFIX}{code}")
}

/// Menu id for a model artifact.
pub fn model_item_id(artifact_id: &str) -> String {
    format!("{MODEL_PREFIX}{artifact_id}")
}

/// Human label for a language code; unknown codes show as given.
pub fn language_label(code: &str) -> String {
    match code {
        "en" => "English",
        "hi" => "Hindi",
        "hinglish" => "Hinglish (Roman script)",
        "auto" => "Detect automatically",
        "es" => "Spanish",
        "fr" => "French",
        "de" => "German",
        "pt" => "Portuguese",
        "it" => "Italian",
        "nl" => "Dutch",
        "ja" => "Japanese",
        "zh" => "Chinese",
        other => return other.to_string(),
    }
    .to_string()
}

/// The language codes to list: the common ones, plus the current one if it is another.
pub fn language_options(current: &str) -> Vec<String> {
    let mut codes: Vec<String> = COMMON_LANGUAGES.iter().map(|c| c.to_string()).collect();
    if !current.is_empty() && !codes.iter().any(|c| c == current) {
        codes.push(current.to_string());
    }
    codes
}

/// Display name for an installed model: catalogue name, or "Custom: …" for dropped-in files.
fn model_label(artifact_id: &str) -> String {
    if crate::model_manager::custom::is_custom_id(artifact_id) {
        return crate::model_manager::custom::custom_display_name(artifact_id);
    }
    crate::models::shipped_catalogue()
        .ok()
        .and_then(|c| {
            crate::model_manager::find(&c, artifact_id)
                .ok()
                .map(|a| a.display_name.clone())
        })
        .unwrap_or_else(|| artifact_id.to_string())
}

/// What a menu click asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    OpenMain,
    NewNote,
    ToggleLocalOnly,
    Quit,
}

const ICON_IDLE: &[u8] = include_bytes!("../icons/tray-idle.png");
const ICON_RECORDING: &[u8] = include_bytes!("../icons/tray-recording.png");
const ICON_PROCESSING: &[u8] = include_bytes!("../icons/tray-processing.png");
const ICON_ERROR: &[u8] = include_bytes!("../icons/tray-error.png");

/// Maps a capture status to the tray icon state.
pub fn tray_state_for(status: CaptureStatus) -> TrayState {
    match status {
        CaptureStatus::Starting | CaptureStatus::Capturing | CaptureStatus::Paused => {
            TrayState::Recording
        }
        CaptureStatus::Finalizing | CaptureStatus::Processing | CaptureStatus::Inserting => {
            TrayState::Processing
        }
        CaptureStatus::Failed => TrayState::Error,
        CaptureStatus::Idle | CaptureStatus::Completed | CaptureStatus::Cancelled => {
            TrayState::Idle
        }
    }
}

/// Tooltip text for a tray state.
pub fn tooltip(state: TrayState) -> &'static str {
    match state {
        TrayState::Idle => "Boop",
        TrayState::Recording => "Boop — listening",
        TrayState::Processing => "Boop — transcribing",
        TrayState::Error => "Boop — needs attention",
    }
}

/// Maps a menu item id to the command it triggers.
pub fn command_for(menu_id: &str) -> Option<TrayCommand> {
    match menu_id {
        menu_id::OPEN => Some(TrayCommand::OpenMain),
        menu_id::NEW_NOTE => Some(TrayCommand::NewNote),
        menu_id::LOCAL_ONLY => Some(TrayCommand::ToggleLocalOnly),
        menu_id::QUIT => Some(TrayCommand::Quit),
        _ => None,
    }
}

fn icon_for(state: TrayState) -> tauri::Result<Image<'static>> {
    let bytes = match state {
        TrayState::Idle => ICON_IDLE,
        TrayState::Recording => ICON_RECORDING,
        TrayState::Processing => ICON_PROCESSING,
        TrayState::Error => ICON_ERROR,
    };
    Image::from_bytes(bytes).map(|i| i.to_owned())
}

/// Builds the tray with the idle icon, tooltip and menu. `on_command` receives menu clicks;
/// a left click on the icon calls it with `OpenMain`.
pub fn build_tray<R: Runtime>(
    app: &AppHandle<R>,
    local_only: bool,
    on_command: impl Fn(&AppHandle<R>, TrayCommand) + Send + Sync + 'static,
) -> tauri::Result<()> {
    let menu = build_menu(app, local_only)?;

    let on_command = Arc::new(on_command);
    let on_menu = Arc::clone(&on_command);
    let on_click = on_command;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_for(TrayState::Idle)?)
        .tooltip(tooltip(TrayState::Idle))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id: &str = event.id().as_ref();
            if let Some(choice) = parse_dynamic_id(id) {
                apply_choice(app, choice);
            } else if let Some(cmd) = command_for(id) {
                on_menu(app, cmd);
            }
        })
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                on_click(tray.app_handle(), TrayCommand::OpenMain);
            }
        })
        .build(app)?;
    Ok(())
}

fn build_menu<R: Runtime>(app: &AppHandle<R>, local_only: bool) -> tauri::Result<Menu<R>> {
    let open = MenuItem::with_id(app, menu_id::OPEN, "Open Boop", true, None::<&str>)?;
    let new_note = MenuItem::with_id(app, menu_id::NEW_NOTE, "New note", true, None::<&str>)?;
    let local = CheckMenuItem::with_id(
        app,
        menu_id::LOCAL_ONLY,
        "Local-only",
        true,
        local_only,
        None::<&str>,
    )?;
    let language = language_submenu(app)?;
    let model = model_submenu(app)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, menu_id::QUIT, "Quit", true, None::<&str>)?;
    Menu::with_items(
        app,
        &[&open, &new_note, &local, &language, &model, &sep, &quit],
    )
}

fn language_submenu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    let current = app
        .try_state::<crate::model_root::SettingsState>()
        .map(|s| s.get().language)
        .unwrap_or_default();
    let sub = Submenu::with_id(app, "language_menu", "Language", true)?;
    for code in language_options(&current) {
        let item = CheckMenuItem::with_id(
            app,
            language_item_id(&code),
            language_label(&code),
            true,
            code == current,
            None::<&str>,
        )?;
        sub.append(&item)?;
    }
    Ok(sub)
}

fn model_submenu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    let installed = app
        .try_state::<Arc<crate::model_manager::ModelManager>>()
        .and_then(|m| m.list().ok())
        .unwrap_or_default();
    let sub = Submenu::with_id(app, "model_menu", "Model", true)?;
    let mut any = false;
    for m in installed
        .iter()
        .filter(|m| m.status == sayai_core::models_api::InstalledModelStatus::Installed)
    {
        any = true;
        let item = CheckMenuItem::with_id(
            app,
            model_item_id(&m.artifact_id),
            model_label(&m.artifact_id),
            true,
            m.is_active,
            None::<&str>,
        )?;
        sub.append(&item)?;
    }
    if !any {
        let none = MenuItem::with_id(
            app,
            NO_MODELS_ID,
            "No models installed",
            false,
            None::<&str>,
        )?;
        sub.append(&none)?;
    }
    Ok(sub)
}

/// Rebuilds the tray menu from current settings and installed models. No-op without a tray.
pub fn refresh_menu<R: Runtime>(app: &AppHandle<R>) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let local_only = app
        .try_state::<crate::model_root::SettingsState>()
        .map(|s| s.get().local_only)
        .unwrap_or(false);
    // A failed rebuild keeps the old menu; the next change retries.
    if let Ok(menu) = build_menu(app, local_only) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// True when the chosen language has a made-for-it model that is not installed yet.
fn needs_model_offer(language: &str, installed: bool) -> bool {
    language == sayai_stt::provider::HINGLISH && !installed
}

fn hinglish_model_installed<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<Arc<crate::model_manager::ModelManager>>()
        .is_some_and(|m| {
            m.installed_model_for_language(sayai_stt::provider::HINGLISH)
                .is_some()
        })
}

/// Saves a language or activates a model from a tray click, then re-syncs menu and UI.
fn apply_choice<R: Runtime>(app: &AppHandle<R>, choice: DynamicChoice) {
    match choice {
        DynamicChoice::Language(code) => {
            if let Some(settings) = app.try_state::<crate::model_root::SettingsState>() {
                let mut next = settings.get();
                next.language = code;
                // Same path as Settings: validate, persist, tell the UI.
                if settings.replace(next.clone()).is_ok() {
                    let _ = app.emit(crate::settings_commands::SETTINGS_CHANGED, &next);
                    // The window offers the Hinglish model download (it watches the language).
                    if needs_model_offer(&next.language, hinglish_model_installed(app)) {
                        crate::show_main(app);
                    }
                }
            }
        }
        DynamicChoice::Model(artifact_id) => {
            if let Some(manager) = app.try_state::<Arc<crate::model_manager::ModelManager>>() {
                // Failure (model vanished) just leaves the previous model active.
                let _ = manager.activate(&artifact_id);
            }
        }
    }
    refresh_menu(app);
}

/// Swaps icon and tooltip. No-op if the tray does not exist.
pub fn set_tray_state<R: Runtime>(app: &AppHandle<R>, state: TrayState) -> tauri::Result<()> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    tray.set_icon(Some(icon_for(state)?))?;
    tray.set_tooltip(Some(tooltip(state)))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_status() {
        use CaptureStatus::*;
        let cases = [
            (Idle, TrayState::Idle),
            (Starting, TrayState::Recording),
            (Capturing, TrayState::Recording),
            (Paused, TrayState::Recording),
            (Finalizing, TrayState::Processing),
            (Processing, TrayState::Processing),
            (Inserting, TrayState::Processing),
            (Completed, TrayState::Idle),
            (Cancelled, TrayState::Idle),
            (Failed, TrayState::Error),
        ];
        for (status, want) in cases {
            assert_eq!(tray_state_for(status), want, "{status:?}");
        }
    }

    #[test]
    fn picking_hinglish_without_its_model_opens_the_window() {
        assert!(needs_model_offer("hinglish", false));
        assert!(!needs_model_offer("hinglish", true));
        assert!(!needs_model_offer("en", false));
    }

    #[test]
    fn tooltips() {
        assert_eq!(tooltip(TrayState::Idle), "Boop");
        assert_eq!(tooltip(TrayState::Recording), "Boop — listening");
        assert_eq!(tooltip(TrayState::Processing), "Boop — transcribing");
        assert_eq!(tooltip(TrayState::Error), "Boop — needs attention");
    }

    #[test]
    fn commands() {
        assert_eq!(command_for(menu_id::OPEN), Some(TrayCommand::OpenMain));
        assert_eq!(command_for(menu_id::NEW_NOTE), Some(TrayCommand::NewNote));
        assert_eq!(
            command_for(menu_id::LOCAL_ONLY),
            Some(TrayCommand::ToggleLocalOnly)
        );
        assert_eq!(command_for(menu_id::QUIT), Some(TrayCommand::Quit));
        assert_eq!(command_for("nope"), None);
    }

    #[test]
    fn parses_dynamic_ids() {
        assert_eq!(
            parse_dynamic_id("lang:hi"),
            Some(DynamicChoice::Language("hi".into()))
        );
        assert_eq!(
            parse_dynamic_id("model:custom:ggml-x.bin"),
            Some(DynamicChoice::Model("custom:ggml-x.bin".into()))
        );
        assert_eq!(parse_dynamic_id("lang:"), None);
        assert_eq!(parse_dynamic_id("model:"), None);
        assert_eq!(parse_dynamic_id("open"), None);
        assert_eq!(
            parse_dynamic_id(&language_item_id("auto")),
            Some(DynamicChoice::Language("auto".into()))
        );
        assert_eq!(
            parse_dynamic_id(&model_item_id("a")),
            Some(DynamicChoice::Model("a".into()))
        );
        assert_eq!(command_for("lang:en"), None);
    }

    #[test]
    fn language_labels() {
        for (code, label) in [
            ("en", "English"),
            ("hi", "Hindi"),
            ("hinglish", "Hinglish (Roman script)"),
            ("auto", "Detect automatically"),
            ("es", "Spanish"),
            ("fr", "French"),
            ("de", "German"),
            ("pt", "Portuguese"),
            ("it", "Italian"),
            ("nl", "Dutch"),
            ("ja", "Japanese"),
            ("zh", "Chinese"),
            ("ko", "ko"),
        ] {
            assert_eq!(language_label(code), label);
        }
    }

    #[test]
    fn language_options_add_current_when_uncommon() {
        assert_eq!(language_options("en"), ["en", "hi", "hinglish", "auto"]);
        assert_eq!(
            language_options("fr"),
            ["en", "hi", "hinglish", "auto", "fr"]
        );
    }

    #[test]
    fn embedded_icons_decode() {
        for s in [
            TrayState::Idle,
            TrayState::Recording,
            TrayState::Processing,
            TrayState::Error,
        ] {
            let img = icon_for(s).expect("icon decodes");
            assert_eq!((img.width(), img.height()), (32, 32));
        }
    }
}
