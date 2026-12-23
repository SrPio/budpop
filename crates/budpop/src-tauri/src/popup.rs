//! The connection popup window: placement, showing without stealing focus.

use budpop_bt::{Battery, BatterySource, Brand, HeadsetState, ShapeFamily};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::settings::{PopupMode, Settings};
use crate::AppState;

pub const LABEL: &str = "popup";
pub const EVENT_SHOW: &str = "popup:show";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PopupReason {
    Connected,
    LowBattery,
    Preview,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopupPayload {
    pub headset: HeadsetState,
    pub mode: PopupMode,
    pub duration_ms: u32,
    pub model_color: String,
    pub reason: PopupReason,
}

impl PopupPayload {
    pub fn new(headset: HeadsetState, settings: &Settings, reason: PopupReason) -> Self {
        Self {
            headset,
            mode: settings.popup_mode,
            duration_ms: settings.popup_duration_secs * 1000,
            model_color: settings.model_color.clone(),
            reason,
        }
    }
}

/// Applies the window styles the popup needs. Call once at startup.
pub fn prepare(window: &WebviewWindow) {
    #[cfg(windows)]
    win32::make_tool_window(window);
}

pub fn show(app: &AppHandle, payload: PopupPayload) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let state = app.state::<AppState>();
    *state.pending_popup.lock().unwrap() = Some(payload.clone());

    place_bottom_right(&window, payload.mode);
    // The page may still be loading on the very first show; it then picks the
    // payload up through `take_pending_popup` once mounted.
    let _ = app.emit_to(LABEL, EVENT_SHOW, &payload);

    #[cfg(windows)]
    win32::show_no_activate(&window);
    #[cfg(not(windows))]
    let _ = window.show();
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        #[cfg(windows)]
        win32::hide(&window);
        #[cfg(not(windows))]
        let _ = window.hide();
    }
}

/// Places the window in the bottom right corner of the primary work area
/// (the screen minus the taskbar), where Windows shows its own notifications.
fn place_bottom_right(window: &WebviewWindow, mode: PopupMode) {
    let scale = window
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    let (w, h) = mode.window_size();
    let size = PhysicalSize::new((w * scale).round() as u32, (h * scale).round() as u32);
    let _ = window.set_size(size);

    let (left, top, right, bottom) = work_area(window);
    let x = (right - size.width as i32).max(left);
    let y = (bottom - size.height as i32).max(top);
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

#[cfg(windows)]
fn work_area(_window: &WebviewWindow) -> (i32, i32, i32, i32) {
    win32::primary_work_area()
}

#[cfg(not(windows))]
fn work_area(window: &WebviewWindow) -> (i32, i32, i32, i32) {
    window
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x, p.y, p.x + s.width as i32, p.y + s.height as i32)
        })
        .unwrap_or((0, 0, 1920, 1080))
}

/// Sample headset used for previews when nothing is connected.
pub fn sample_headset(family: ShapeFamily) -> HeadsetState {
    let (brand, model) = match family {
        ShapeFamily::Stem => (Brand::Apple, "AirPods Pro 2"),
        ShapeFamily::Bean => (Brand::Xiaomi, "Redmi Buds 8 Lite"),
        ShapeFamily::Headphones => (Brand::Apple, "AirPods Max"),
        ShapeFamily::Gamepad => (Brand::Xbox, "Xbox Wireless Controller"),
        ShapeFamily::PlayStation => (Brand::PlayStation, "DualSense"),
    };
    let has_case = matches!(family, ShapeFamily::Stem | ShapeFamily::Bean);
    let is_gamepad = matches!(family, ShapeFamily::Gamepad | ShapeFamily::PlayStation);
    let bud = |level| {
        if is_gamepad {
            Battery::UNKNOWN
        } else {
            Battery::new(Some(level), false)
        }
    };
    HeadsetState {
        id: "preview".into(),
        name: model.into(),
        brand,
        model: model.into(),
        family,
        left: bud(80),
        right: bud(70),
        case: if has_case {
            Battery::new(Some(50), true)
        } else {
            Battery::UNKNOWN
        },
        single: is_gamepad.then_some(80),
        single_charging: false,
        single_approximate: false,
        left_in_ear: (!is_gamepad).then_some(false),
        right_in_ear: (!is_gamepad).then_some(false),
        lid_open: Some(has_case),
        source: if is_gamepad {
            BatterySource::Controller
        } else {
            BatterySource::Apple
        },
        connected: true,
    }
}

#[cfg(windows)]
mod win32 {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW,
        GWL_EXSTYLE, HWND_TOPMOST, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SW_HIDE, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };

    fn hwnd(window: &WebviewWindow) -> Option<HWND> {
        window.hwnd().ok().map(|h| HWND(h.0))
    }

    /// No taskbar button, never activated by clicks.
    pub fn make_tool_window(window: &WebviewWindow) {
        let Some(hwnd) = hwnd(window) else { return };
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let extra = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
        }
    }

    /// Shows the window on top of everything without taking keyboard focus.
    pub fn show_no_activate(window: &WebviewWindow) {
        let Some(hwnd) = hwnd(window) else { return };
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Counterpart of `show_no_activate`. `WebviewWindow::hide` does nothing
    /// here: the window was shown behind its back, so it believes it is still
    /// hidden, and an invisible window would keep blocking clicks.
    pub fn hide(window: &WebviewWindow) {
        let Some(hwnd) = hwnd(window) else { return };
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }

    /// Work area of the primary monitor in physical pixels.
    pub fn primary_work_area() -> (i32, i32, i32, i32) {
        let mut rect = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut rect as *mut RECT as *mut core::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        if ok.is_ok() {
            (rect.left, rect.top, rect.right, rect.bottom)
        } else {
            (0, 0, 1920, 1040)
        }
    }
}
