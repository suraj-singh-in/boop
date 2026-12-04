//! Capture overlay window (UI_SPEC §6, ARCHITECTURE §10): a small pill shown
//! at the configured corner or edge of the monitor with the cursor, above the taskbar, that never takes
//! focus — keystrokes must keep going to the app the user is dictating into.

use crate::model_root::SettingsState;
use sayai_core::domain::CaptureStatus;
use sayai_core::settings::OverlayPosition;
use tauri::{AppHandle, Manager, PhysicalPosition, Runtime};

pub const OVERLAY_LABEL: &str = "overlay";
/// Gap between the pill and the work-area edge, in logical pixels.
const EDGE_MARGIN: f64 = 24.0;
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

/// Top-left position for a window of `size` in `work_area` (all physical pixels;
/// `scale` is the monitor's DPI scale). `None` when the overlay is hidden. The result
/// never leaves the work area, even when the window is larger than it.
pub fn overlay_origin(
    position: OverlayPosition,
    work_area: (i32, i32, u32, u32),
    size: (u32, u32),
    scale: f64,
) -> Option<(i32, i32)> {
    let (wx, wy, ww, wh) = work_area;
    let (w, h) = size;
    let margin = (EDGE_MARGIN * scale).round() as i64;
    let (wx, wy) = (i64::from(wx), i64::from(wy));
    let (ww, wh, w, h) = (i64::from(ww), i64::from(wh), i64::from(w), i64::from(h));
    let left = wx + margin;
    let right = wx + ww - w - margin;
    let centre = wx + (ww - w).max(0) / 2;
    let top = wy + margin;
    let bottom = wy + wh - h - margin;
    let (x, y) = match position {
        OverlayPosition::Hidden => return None,
        OverlayPosition::BottomCenter => (centre, bottom),
        OverlayPosition::TopCenter => (centre, top),
        OverlayPosition::BottomLeft => (left, bottom),
        OverlayPosition::BottomRight => (right, bottom),
        OverlayPosition::TopLeft => (left, top),
        OverlayPosition::TopRight => (right, top),
    };
    let x = x.clamp(wx, wx.max(wx + ww - w));
    let y = y.clamp(wy, wy.max(wy + wh - h));
    Some((x as i32, y as i32))
}

/// Moves the overlay to the cursor's monitor and shows it without activating it.
pub fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let Some(win) = app.get_webview_window(OVERLAY_LABEL) else {
        return Ok(());
    };
    let position = app
        .try_state::<SettingsState>()
        .map_or(OverlayPosition::BottomCenter, |s| s.get().overlay.position);
    if position == OverlayPosition::Hidden {
        return win.hide();
    }
    let cursor = app.cursor_position()?;
    let monitor = match app.monitor_from_point(cursor.x, cursor.y)? {
        Some(m) => Some(m),
        None => win.primary_monitor()?,
    };
    if let Some(m) = monitor {
        let wa = m.work_area();
        let size = win.outer_size()?;
        let origin = overlay_origin(
            position,
            (wa.position.x, wa.position.y, wa.size.width, wa.size.height),
            (size.width, size.height),
            m.scale_factor(),
        );
        if let Some((x, y)) = origin {
            win.set_position(PhysicalPosition::new(x, y))?;
        }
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

    use OverlayPosition as P;
    const WA: (i32, i32, u32, u32) = (0, 0, 1920, 1040);

    #[test]
    fn bottom_centre_above_taskbar_at_100_percent() {
        assert_eq!(
            overlay_origin(P::BottomCenter, WA, (280, 56), 1.0),
            Some((820, 960))
        );
    }

    #[test]
    fn all_positions_on_offset_monitor_at_125_percent() {
        // Second monitor at x=1920, 350x70 physical pill, margin 30 px.
        let wa = (1920, 0, 1920, 1040);
        let s = (350, 70);
        let o = |p| overlay_origin(p, wa, s, 1.25);
        assert_eq!(o(P::BottomCenter), Some((2705, 940)));
        assert_eq!(o(P::TopCenter), Some((2705, 30)));
        assert_eq!(o(P::BottomLeft), Some((1950, 940)));
        assert_eq!(o(P::BottomRight), Some((3460, 940)));
        assert_eq!(o(P::TopLeft), Some((1950, 30)));
        assert_eq!(o(P::TopRight), Some((3460, 30)));
    }

    #[test]
    fn hidden_has_no_position() {
        assert_eq!(overlay_origin(P::Hidden, WA, (280, 56), 1.0), None);
    }

    #[test]
    fn tiny_work_area_stays_inside() {
        let all = [
            P::BottomCenter,
            P::TopCenter,
            P::BottomLeft,
            P::BottomRight,
            P::TopLeft,
            P::TopRight,
        ];
        for p in all {
            // Work area smaller than the pill: pinned to its top-left corner.
            assert_eq!(
                overlay_origin(p, (100, -50, 200, 50), (280, 56), 1.5),
                Some((100, -50)),
                "{p:?}"
            );
            // Pill fits but the margins don't: still inside.
            let (x, y) = overlay_origin(p, (0, 0, 300, 70), (280, 56), 1.0).unwrap();
            assert!(
                (0..=20).contains(&x) && (0..=14).contains(&y),
                "{p:?} {x},{y}"
            );
        }
    }
}
