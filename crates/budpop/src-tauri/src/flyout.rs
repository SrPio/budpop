//! The tray flyout: a small battery panel that opens above the tray icon,
//! like the Windows quick settings, and closes when it loses focus.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Rect, WebviewWindow};

use crate::AppState;

pub const LABEL: &str = "flyout";
/// Asks the page to refresh, measure itself and call `show_flyout`.
pub const EVENT_OPEN: &str = "flyout:open";
/// Width of the window in logical pixels, transparent margin included.
const WIDTH: f64 = 384.0;
/// Gap between the window and the taskbar, in logical pixels.
const GAP: f64 = 4.0;
/// A tray click this soon after the flyout closed on losing focus is the same
/// click that closed it: it must not open it again.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct FlyoutState {
    /// Tray icon bounds (physical pixels) from the last click.
    anchor: Mutex<Option<(f64, f64, f64, f64)>>,
    closed_at: Mutex<Option<Instant>>,
}

/// Applies the window styles the flyout needs. Call once at startup.
pub fn prepare(window: &WebviewWindow) {
    #[cfg(windows)]
    crate::popup::win32::make_tool_window(window, true);
}

/// Opens the flyout, or closes it when it is already open.
pub fn toggle(app: &AppHandle, icon: &Rect) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let state = app.state::<AppState>();
    if window.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    let just_closed = state
        .flyout
        .closed_at
        .lock()
        .unwrap()
        .is_some_and(|at| at.elapsed() < REOPEN_GUARD);
    if just_closed {
        return;
    }

    let scale = window.scale_factor().unwrap_or(1.0);
    let pos = icon.position.to_physical::<f64>(scale);
    let size = icon.size.to_physical::<f64>(scale);
    *state.flyout.anchor.lock().unwrap() = Some((pos.x, pos.y, size.width, size.height));
    let _ = app.emit_to(LABEL, EVENT_OPEN, ());
}

/// Opens the flyout without a tray icon to anchor to: it then sits in the
/// bottom right corner of the screen.
pub fn open(app: &AppHandle) {
    *app.state::<AppState>().flyout.anchor.lock().unwrap() = None;
    let _ = app.emit_to(LABEL, EVENT_OPEN, ());
}

/// Sizes the window to the page height (logical pixels), places it next to
/// the tray icon and shows it with focus.
pub fn show(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = PhysicalSize::new(
        (WIDTH * scale).round() as u32,
        (height.clamp(80.0, 640.0) * scale).round() as u32,
    );
    let (w, h) = (size.width as i32, size.height as i32);
    let gap = (GAP * scale).round() as i32;
    let (left, top, right, bottom) = crate::popup::work_area(&window);

    let anchor = *app.state::<AppState>().flyout.anchor.lock().unwrap();
    let (x, y) = match anchor {
        Some((ix, iy, iw, ih)) => {
            let (cx, cy) = ((ix + iw / 2.0) as i32, (iy + ih / 2.0) as i32);
            // Open towards the screen from wherever the taskbar is.
            if cy >= bottom {
                (cx - w / 2, bottom - h - gap)
            } else if cy < top {
                (cx - w / 2, top + gap)
            } else if cx >= right {
                (right - w - gap, cy - h / 2)
            } else {
                (left + gap, cy - h / 2)
            }
        }
        None => (right - w - gap, bottom - h - gap),
    };
    let x = x.clamp(left + gap, (right - w - gap).max(left));
    let y = y.clamp(top + gap, (bottom - h - gap).max(top));

    let _ = window.set_size(size);
    let _ = window.set_position(PhysicalPosition::new(x, y));
    if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            *app.state::<AppState>().flyout.closed_at.lock().unwrap() = Some(Instant::now());
        }
    }
}
