use std::sync::Mutex;

use budpop_bt::{Battery, HeadsetState, ShapeFamily};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::i18n::{tr, Language};
use crate::popup::{self, PopupPayload, PopupReason};
use crate::{show_dashboard, AppState};

const TRAY_ID: &str = "budpop";
const MENU_OPEN: &str = "open";
const MENU_TEST: &str = "test";
const MENU_QUIT: &str = "quit";
/// Prefix of the menu items that show a connected headset.
const MENU_HEADSET: &str = "headset:";

/// Battery lines of the menu currently installed, to rebuild only on change.
static SHOWN: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let lines = battery_lines(app);
    let menu = build_menu(app, &lines)?;
    *SHOWN.lock().unwrap() = Some(lines);

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("BudPop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_OPEN => show_dashboard(app),
            MENU_TEST => show_test_popup(app),
            MENU_QUIT => app.exit(0),
            id => {
                if let Some(headset) = id.strip_prefix(MENU_HEADSET) {
                    if let Some(engine) = app.state::<AppState>().engine() {
                        engine.show_popup(headset.to_string(), PopupReason::Preview);
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_dashboard(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Updates the battery lines of the tray menu. Call whenever a headset
/// changes; the menu is only rebuilt when its text would change.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let lines = battery_lines(&handle);
        let mut shown = SHOWN.lock().unwrap();
        if shown.as_ref() == Some(&lines) {
            return;
        }
        let Some(tray) = handle.tray_by_id(TRAY_ID) else {
            return;
        };
        if let Ok(menu) = build_menu(&handle, &lines) {
            if tray.set_menu(Some(menu)).is_ok() {
                *shown = Some(lines);
            }
        }
    });
}

/// `(headset id, menu text)` for every connected headset.
fn battery_lines(app: &AppHandle) -> Vec<(String, String)> {
    let headsets = app
        .try_state::<AppState>()
        .and_then(|state| state.engine())
        .map(|engine| engine.headsets())
        .unwrap_or_default();
    headsets
        .iter()
        .filter(|h| h.connected)
        .map(|h| (h.id.clone(), menu_text(h, Language::current())))
        .collect()
}

/// "Model<TAB>L 80% · R 70% · Case 50% ⚡": Windows draws the part after the
/// tab right aligned, in the column used for shortcuts.
fn menu_text(headset: &HeadsetState, language: Language) -> String {
    format!(
        "{}\t{}",
        language.model_name(&headset.model),
        battery_summary(headset, language)
    )
}

fn battery_summary(headset: &HeadsetState, language: Language) -> String {
    let is_gamepad = matches!(
        headset.family,
        ShapeFamily::Gamepad | ShapeFamily::PlayStation
    );
    let single = match headset.single {
        Some(level) if headset.single_approximate => Some(language.battery_step(level).into()),
        Some(level) => Some(format!("{level}%")),
        None if headset.single_charging => Some(language.tr("Charging", "Cargando").into()),
        // Some controllers never tell.
        None if is_gamepad => Some(language.tr("Connected", "Conectado").into()),
        None => None,
    };
    if let Some(text) = single {
        let bolt = if headset.single_charging { " ⚡" } else { "" };
        return format!("{text}{bolt}");
    }
    let part = |label: &str, battery: &Battery| {
        battery.level.map(|level| {
            let bolt = if battery.charging { " ⚡" } else { "" };
            format!("{label} {level}%{bolt}")
        })
    };
    let parts: Vec<String> = [
        part(language.tr("L", "I"), &headset.left),
        part(language.tr("R", "D"), &headset.right),
        part(language.tr("Case", "Estuche"), &headset.case),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        language
            .tr("Reading battery…", "Leyendo batería…")
            .to_string()
    } else {
        parts.join(" · ")
    }
}

fn build_menu(app: &AppHandle, lines: &[(String, String)]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    if lines.is_empty() {
        menu.append(&MenuItem::new(
            app,
            tr("No devices connected", "Sin dispositivos conectados"),
            false,
            None::<&str>,
        )?)?;
    }
    for (id, text) in lines {
        // Clicking a headset shows its popup again.
        let item_id = format!("{MENU_HEADSET}{id}");
        menu.append(&MenuItem::with_id(app, item_id, text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_OPEN,
        tr("Open BudPop", "Abrir BudPop"),
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_TEST,
        tr("Show test popup", "Mostrar aviso de prueba"),
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(
        app,
        MENU_QUIT,
        tr("Quit", "Salir"),
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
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

#[cfg(test)]
mod tests {
    use super::*;
    use budpop_bt::{BatterySource, Brand};

    fn headset(left: Battery, right: Battery, case: Battery, single: Option<u8>) -> HeadsetState {
        HeadsetState {
            id: "id".into(),
            name: "REDMI Buds 8 Lite".into(),
            brand: Brand::Xiaomi,
            model: "REDMI Buds 8 Lite".into(),
            family: ShapeFamily::Bean,
            left,
            right,
            case,
            single,
            single_charging: false,
            single_approximate: false,
            left_in_ear: None,
            right_in_ear: None,
            lid_open: None,
            source: BatterySource::FastPair,
            connected: true,
        }
    }

    #[test]
    fn summarises_each_part() {
        let h = headset(
            Battery::new(Some(100), true),
            Battery::new(Some(90), false),
            Battery::new(Some(50), true),
            None,
        );
        assert_eq!(
            menu_text(&h, Language::English),
            "REDMI Buds 8 Lite\tL 100% ⚡ · R 90% · Case 50% ⚡"
        );
        assert_eq!(
            menu_text(&h, Language::Spanish),
            "REDMI Buds 8 Lite\tI 100% ⚡ · D 90% · Estuche 50% ⚡"
        );
    }

    #[test]
    fn single_and_missing_levels() {
        let unknown = Battery::UNKNOWN;
        assert_eq!(
            battery_summary(
                &headset(unknown, unknown, unknown, Some(60)),
                Language::English
            ),
            "60%"
        );
        assert_eq!(
            battery_summary(&headset(unknown, unknown, unknown, None), Language::English),
            "Reading battery…"
        );
        let mut pad = headset(unknown, unknown, unknown, Some(60));
        pad.single_charging = true;
        assert_eq!(battery_summary(&pad, Language::English), "60% ⚡");
        pad.single = None;
        assert_eq!(battery_summary(&pad, Language::Spanish), "Cargando ⚡");
        pad.single_charging = false;
        pad.family = ShapeFamily::PlayStation;
        assert_eq!(battery_summary(&pad, Language::English), "Connected");
        pad.single = Some(55);
        pad.single_approximate = true;
        assert_eq!(battery_summary(&pad, Language::Spanish), "Media");
        let left_only = headset(Battery::new(Some(40), false), unknown, unknown, None);
        assert_eq!(battery_summary(&left_only, Language::English), "L 40%");
    }
}
