//! Capture overlay window (UI_SPEC §6, ARCHITECTURE §10): a small pill shown
//! bottom-centre of the monitor with the cursor, above the taskbar, that never takes
//! focus — keystrokes must keep going to the app the user is dictating into.

use sayai_core::domain::CaptureStatus;
use tauri::{AppHandle, Manager, PhysicalPosition, Runtime};

pub const OVERLAY_LABEL: &str = "overlay";
/// Gap between the pill and the taskbar, in logical pixels.
const BOTTOM_MARGIN: f64 = 24.0;
/// How long "Inserted"/"Cancelled" stays visible.
pub const HIDE_DELAY_MS: u64 = 1_500;

/// What the overlay should do when the capture status changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayAction {
    Show,
    HideAfter(u64),
    /// Error and copied states stay until the next capture or a click.
    Keep,
    Hide,
}

pub fn overlay_action(status: CaptureStatus) -> OverlayAction {
    use CaptureStatus as S;
    match status {
        S::Starting | S::Capturing | S::Paused | S::Finalizing | S::Processing | S::Inserting => {
            OverlayAction::Show
        }
        S::Completed | S::Cancelled => OverlayAction::HideAfter(HIDE_DELAY_MS),
        S::Failed => OverlayAction::Keep,
        S::Idle => OverlayAction::Hide,
    }
}

/// Top-left position for a window of `size` centred at the bottom of `work_area`
/// (all physical pixels; `scale` is the monitor's DPI scale).
pub fn bottom_centre(work_area: (i32, i32, u32, u32), size: (u32, u32), scale: f64) -> (i32, i32) {
    let (wx, wy, ww, wh) = work_area;
    let (w, h) = size;
    let x = wx + (i64::from(ww) - i64::from(w)).max(0) as i32 / 2;
    let margin = (BOTTOM_MARGIN * scale).round() as i32;
    let y = wy + wh as i32 - h as i32 - margin;
    (x, y.max(wy))
}

/// Moves the overlay to the cursor's monitor and shows it without activating it.
pub fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(win) = app.get_webview_window(OVERLAY_LABEL) else {
        return Ok(());
    };
    let cursor = app.cursor_position()?;
    let monitor = match app.monitor_from_point(cursor.x, cursor.y)? {
        Some(m) => Some(m),
        None => win.primary_monitor()?,
    };
    if let Some(m) = monitor {
        let wa = m.work_area();
        let size = win.outer_size()?;
        let (x, y) = bottom_centre(
            (wa.position.x, wa.position.y, wa.size.width, wa.size.height),
            (size.width, size.height),
            m.scale_factor(),
        );
        win.set_position(PhysicalPosition::new(x, y))?;
    }
    show_no_activate(&win)
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    match app.get_webview_window(OVERLAY_LABEL) {
        Some(win) => win.hide(),
        None => Ok(()),
    }
}

/// Windows: mark the window no-activate + tool window (no taskbar/Alt-Tab), then show
/// it with `SW_SHOWNOACTIVATE` so the foreground app keeps keyboard focus.
#[cfg(windows)]
fn show_no_activate<R: Runtime>(win: &tauri::WebviewWindow<R>) -> tauri::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };
    let hwnd = win.hwnd()?.0;
    // SAFETY: hwnd is our own live window; these calls only change its style/z-order.
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize;
        if ex != wanted {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn show_no_activate<R: Runtime>(win: &tauri::WebviewWindow<R>) -> tauri::Result<()> {
    win.show()
}

#[cfg(test)]
mod tests {
    use super::*;
    use CaptureStatus as S;

    #[test]
    fn visibility_per_status() {
        assert_eq!(overlay_action(S::Starting), OverlayAction::Show);
        assert_eq!(overlay_action(S::Capturing), OverlayAction::Show);
        assert_eq!(overlay_action(S::Processing), OverlayAction::Show);
        assert_eq!(overlay_action(S::Inserting), OverlayAction::Show);
        assert_eq!(
            overlay_action(S::Completed),
            OverlayAction::HideAfter(1_500)
        );
        assert_eq!(
            overlay_action(S::Cancelled),
            OverlayAction::HideAfter(1_500)
        );
        assert_eq!(overlay_action(S::Failed), OverlayAction::Keep);
        assert_eq!(overlay_action(S::Idle), OverlayAction::Hide);
    }

    #[test]
    fn centred_above_taskbar_at_100_percent() {
        // 1920×1040 work area (40 px taskbar), 280×56 pill.
        assert_eq!(
            bottom_centre((0, 0, 1920, 1040), (280, 56), 1.0),
            (820, 960)
        );
    }

    #[test]
    fn scales_margin_with_dpi() {
        // 150 %: 560×84 physical pill, 36 px margin.
        assert_eq!(
            bottom_centre((0, 0, 2880, 1560), (420, 84), 1.5),
            (1230, 1440)
        );
    }

    #[test]
    fn secondary_monitor_offset_and_tiny_screens() {
        assert_eq!(
            bottom_centre((1920, -200, 1280, 984), (280, 56), 1.0),
            (2420, 704)
        );
        // Pill wider than the work area: pinned to the left/top edge, not negative.
        assert_eq!(bottom_centre((0, 0, 200, 50), (280, 56), 1.0), (0, 0));
    }
}
