//! Keeps the Windows startup entry in line with the "launch at login" setting.

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::settings::Settings;

/// Restores the startup entry when the setting is on but the entry is gone.
/// The uninstaller deletes it, also while upgrading by hand, and the settings
/// file survives that. Call once at startup.
pub fn restore(app: &AppHandle, settings: &Settings) {
    // A development build must not register its own path.
    if cfg!(debug_assertions) {
        return;
    }
    if !should_restore(
        settings.launch_at_login,
        is_registered(app),
        is_blocked_by_user(app),
    ) {
        return;
    }
    match app.autolaunch().enable() {
        Ok(()) => log::info!("restored the missing startup entry"),
        Err(e) => log::error!("cannot restore the startup entry: {e}"),
    }
}

/// `enable` also clears a block set in Task Manager, so a blocked entry has to
/// be left alone.
fn should_restore(wanted: bool, registered: bool, blocked: bool) -> bool {
    wanted && !registered && !blocked
}

#[cfg(windows)]
fn is_registered(app: &AppHandle) -> bool {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    let name = &app.package_info().name;
    [CURRENT_USER, LOCAL_MACHINE]
        .iter()
        .any(|root| root.open(RUN).and_then(|k| k.get_string(name)).is_ok())
}

/// Whether the user turned the entry off in Task Manager or Windows Settings.
#[cfg(windows)]
fn is_blocked_by_user(app: &AppHandle) -> bool {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    let name = &app.package_info().name;
    [CURRENT_USER, LOCAL_MACHINE].iter().any(|root| {
        root.open(APPROVED)
            .and_then(|k| k.get_value(name))
            .is_ok_and(|value| is_blocked_value(&value))
    })
}

/// Windows stores an odd first byte (usually 3) for entries that are off.
#[cfg(any(windows, test))]
fn is_blocked_value(value: &[u8]) -> bool {
    value.first().is_some_and(|flags| flags & 1 == 1)
}

#[cfg(not(windows))]
fn is_registered(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(true)
}

#[cfg(not(windows))]
fn is_blocked_by_user(_app: &AppHandle) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_only_a_wanted_missing_entry() {
        assert!(should_restore(true, false, false));
        assert!(!should_restore(false, false, false));
        assert!(!should_restore(true, true, false));
        assert!(!should_restore(true, false, true));
    }

    #[test]
    fn reads_the_task_manager_state() {
        assert!(!is_blocked_value(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(is_blocked_value(&[3, 0, 0, 0, 9, 8, 7, 6, 5, 4, 3, 2]));
        assert!(!is_blocked_value(&[]));
    }
}
