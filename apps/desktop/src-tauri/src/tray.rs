//! System tray: menu, icon states and tooltip (UI_SPEC S18, ARCHITECTURE §10).

use std::sync::Arc;

use sayai_core::domain::CaptureStatus;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Runtime};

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
        TrayState::Idle => "SayAI",
        TrayState::Recording => "SayAI — listening",
        TrayState::Processing => "SayAI — transcribing",
        TrayState::Error => "SayAI — needs attention",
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
    let open = MenuItem::with_id(app, menu_id::OPEN, "Open SayAI", true, None::<&str>)?;
    let new_note = MenuItem::with_id(app, menu_id::NEW_NOTE, "New note", true, None::<&str>)?;
    let local = CheckMenuItem::with_id(
        app,
        menu_id::LOCAL_ONLY,
        "Local-only",
        true,
        local_only,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, menu_id::QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &new_note, &local, &sep, &quit])?;

    let on_command = Arc::new(on_command);
    let on_menu = Arc::clone(&on_command);
    let on_click = on_command;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon_for(TrayState::Idle)?)
        .tooltip(tooltip(TrayState::Idle))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            if let Some(cmd) = command_for(event.id().as_ref()) {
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
    fn tooltips() {
        assert_eq!(tooltip(TrayState::Idle), "SayAI");
        assert_eq!(tooltip(TrayState::Recording), "SayAI — listening");
        assert_eq!(tooltip(TrayState::Processing), "SayAI — transcribing");
        assert_eq!(tooltip(TrayState::Error), "SayAI — needs attention");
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
