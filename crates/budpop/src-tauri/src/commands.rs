use budpop_bt::{HeadsetState, ShapeFamily};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::engine::EngineStatus;
use crate::i18n::{tr, Language};
use crate::popup::{self, PopupPayload, PopupReason};
use crate::settings::{PopupMode, Settings};
use crate::{show_dashboard, taskbar, AppState};

/// Language the interface must be shown in.
#[tauri::command]
pub fn get_language() -> Language {
    Language::current()
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let settings = settings.sanitized();

    let autolaunch = app.autolaunch();
    let enabled = autolaunch.is_enabled().unwrap_or(false);
    if settings.launch_at_login != enabled {
        let result = if settings.launch_at_login {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        result.map_err(|e| {
            format!(
                "{}: {e}",
                tr(
                    "Cannot change launch at login",
                    "No se puede cambiar el inicio automático"
                )
            )
        })?;
    }

    settings.save(&state.settings_path).map_err(|e| {
        format!(
            "{}: {e}",
            tr("Cannot save settings", "No se pueden guardar los ajustes")
        )
    })?;
    if let Some(engine) = state.engine() {
        engine.set_playstation_full_reports(settings.playstation_bluetooth_battery);
    }
    *state.settings.write().unwrap() = settings.clone();
    taskbar::refresh(&app);
    Ok(settings)
}

#[tauri::command]
pub fn get_headsets(state: State<AppState>) -> Vec<HeadsetState> {
    state.engine().map(|e| e.headsets()).unwrap_or_default()
}

#[tauri::command]
pub fn get_status(state: State<AppState>) -> EngineStatus {
    state.engine().map(|e| e.status()).unwrap_or_default()
}

/// Previews the popup with sample data, in the given mode and shape.
#[tauri::command]
pub fn show_test_popup(
    app: AppHandle,
    state: State<AppState>,
    mode: Option<PopupMode>,
    family: Option<ShapeFamily>,
) {
    let mut settings = state.settings();
    if let Some(mode) = mode {
        settings.popup_mode = mode;
    }
    let headset = popup::sample_headset(family.unwrap_or(ShapeFamily::Stem));
    popup::show(
        &app,
        PopupPayload::new(headset, &settings, PopupReason::Preview),
    );
}

/// Shows the popup for a connected headset.
#[tauri::command]
pub fn show_headset_popup(state: State<AppState>, id: String) {
    if let Some(engine) = state.engine() {
        engine.show_popup(id, PopupReason::Preview);
    }
}

#[tauri::command]
pub fn hide_popup(app: AppHandle) {
    popup::hide(&app);
}

#[tauri::command]
pub fn take_pending_popup(state: State<AppState>) -> Option<PopupPayload> {
    state.pending_popup.lock().unwrap().take()
}

#[tauri::command]
pub fn open_dashboard(app: AppHandle) {
    popup::hide(&app);
    show_dashboard(&app);
}

#[tauri::command]
pub fn start_capture(state: State<AppState>, seconds: u64) -> Result<String, String> {
    let engine = state
        .engine()
        .ok_or_else(|| tr("Engine not running", "El motor no está en ejecución"))?;
    engine
        .start_capture(seconds)
        .map(|path| path.display().to_string())
}

#[tauri::command]
pub fn capture_note(state: State<AppState>, text: String) {
    if let Some(engine) = state.engine() {
        engine.capture_note(text);
    }
}

#[tauri::command]
pub fn open_captures_folder(state: State<AppState>) -> Result<(), String> {
    std::fs::create_dir_all(&state.captures_dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer")
        .arg(&state.captures_dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
