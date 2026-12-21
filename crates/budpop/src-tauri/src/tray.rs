use budpop_bt::ShapeFamily;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::flyout;
use crate::popup::{self, PopupPayload, PopupReason};
use crate::{show_dashboard, AppState};

const MENU_OPEN: &str = "open";
const MENU_TEST: &str = "test";
const MENU_QUIT: &str = "quit";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, MENU_OPEN, "Open BudPop", true, None::<&str>)?,
            &MenuItem::with_id(app, MENU_TEST, "Show test popup", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("budpop")
        .tooltip("BudPop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_dashboard(app),
            MENU_TEST => show_test_popup(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // A left click shows the battery flyout; the dashboard stays one
            // click away in it and in the menu.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                flyout::toggle(tray.app_handle(), &rect);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Shows the first connected headset, or a sample one.
pub fn show_test_popup(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let headset = state
        .engine()
        .and_then(|e| e.headsets().into_iter().next())
        .unwrap_or_else(|| popup::sample_headset(ShapeFamily::Stem));
    popup::show(
        app,
        PopupPayload::new(headset, &settings, PopupReason::Preview),
    );
}
