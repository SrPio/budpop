mod autostart;
mod commands;
mod engine;
mod i18n;
mod popup;
mod settings;
mod taskbar;
mod tray;

use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use engine::Engine;
use popup::PopupPayload;
use settings::Settings;

pub const DASHBOARD_LABEL: &str = "main";
const ARG_MINIMIZED: &str = "--minimized";
const ARG_CAPTURE: &str = "--capture";
/// `--preview`, `--preview=compact` or `--preview=large`: show a sample popup.
const ARG_PREVIEW: &str = "--preview";
const STARTUP_CAPTURE_SECS: u64 = 60;

pub struct AppState {
    settings: RwLock<Settings>,
    settings_path: PathBuf,
    captures_dir: PathBuf,
    engine: Mutex<Option<Engine>>,
    pending_popup: Mutex<Option<PopupPayload>>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }

    pub fn engine(&self) -> Option<Engine> {
        self.engine.lock().unwrap().clone()
    }
}

pub fn show_dashboard(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window(DASHBOARD_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Popup mode requested with `--preview`, if any. `Some(None)` keeps the
/// mode from the settings.
fn preview_arg(args: &[String]) -> Option<Option<settings::PopupMode>> {
    args.iter()
        .find_map(|arg| match arg.strip_prefix(ARG_PREVIEW)? {
            "" => Some(None),
            "=compact" => Some(Some(settings::PopupMode::Compact)),
            "=large" => Some(Some(settings::PopupMode::Large)),
            _ => None,
        })
}

fn show_preview(app: &tauri::AppHandle, mode: Option<settings::PopupMode>) {
    let state = app.state::<AppState>();
    let mut settings = state.settings();
    if let Some(mode) = mode {
        settings.popup_mode = mode;
    }
    let headset = popup::sample_headset(budpop_bt::ShapeFamily::Stem);
    popup::show(
        app,
        PopupPayload::new(headset, &settings, popup::PopupReason::Preview),
    );
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let start_minimized = args.iter().any(|a| a == ARG_MINIMIZED);
    let capture_on_start = args.iter().any(|a| a == ARG_CAPTURE);
    let preview_on_start = preview_arg(&args);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second launch either previews the popup or brings up the dashboard.
            match preview_arg(&args) {
                Some(mode) => show_preview(app, mode),
                None => show_dashboard(app),
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![ARG_MINIMIZED]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_language,
            commands::get_settings,
            commands::save_settings,
            commands::get_headsets,
            commands::get_status,
            commands::show_test_popup,
            commands::show_headset_popup,
            commands::hide_popup,
            commands::take_pending_popup,
            commands::open_dashboard,
            commands::start_capture,
            commands::capture_note,
            commands::open_captures_folder,
        ])
        .setup(move |app| {
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            let settings_path = settings::settings_path(config_dir);
            let settings = Settings::load(&settings_path);

            app.manage(AppState {
                settings: RwLock::new(settings),
                settings_path,
                captures_dir: data_dir.join("captures"),
                engine: Mutex::new(None),
                pending_popup: Mutex::new(None),
            });

            if let Some(window) = app.get_webview_window(popup::LABEL) {
                popup::prepare(&window);
            }
            autostart::restore(app.handle(), &app.state::<AppState>().settings());
            tray::create(app.handle())?;

            let state = app.state::<AppState>();
            let engine = Engine::start(app.handle().clone(), state.captures_dir.clone());
            if capture_on_start {
                match engine.start_capture(STARTUP_CAPTURE_SECS) {
                    Ok(path) => log::info!("capturing advertisements to {}", path.display()),
                    Err(e) => log::error!("cannot start capture: {e}"),
                }
            }
            *state.engine.lock().unwrap() = Some(engine);
            taskbar::start(app.handle());

            if let Some(mode) = preview_on_start {
                show_preview(app.handle(), mode);
            } else if !start_minimized || capture_on_start {
                show_dashboard(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the dashboard keeps BudPop running in the tray.
            if window.label() == DASHBOARD_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running BudPop");
}
