use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PopupMode {
    /// Toast sized card with a still render of the model.
    #[default]
    Compact,
    /// Larger card with the animated 3D scene.
    Large,
}

impl PopupMode {
    /// Window size in logical pixels. Includes a transparent margin around
    /// the card so its shadow is not clipped.
    pub fn window_size(self) -> (f64, f64) {
        match self {
            PopupMode::Compact => (392.0, 136.0),
            PopupMode::Large => (316.0, 344.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub popup_mode: PopupMode,
    pub popup_duration_secs: u32,
    pub show_on_connect: bool,
    pub low_battery_alert: bool,
    pub low_battery_threshold: u8,
    /// Base color of the 3D model, CSS hex.
    pub model_color: String,
    pub launch_at_login: bool,
    /// Show the battery of each device on the taskbar.
    pub taskbar_indicators: bool,
    /// Switch PlayStation controllers to full reports over Bluetooth to read
    /// their battery. Off by default: it breaks DirectInput in other programs
    /// until the controller is turned off.
    pub playstation_bluetooth_battery: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            popup_mode: PopupMode::Compact,
            popup_duration_secs: 5,
            show_on_connect: true,
            low_battery_alert: true,
            low_battery_threshold: 20,
            model_color: "#f4f4f2".into(),
            launch_at_login: false,
            taskbar_indicators: true,
            playstation_bluetooth_battery: false,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)
    }

    pub fn sanitized(mut self) -> Self {
        self.popup_duration_secs = self.popup_duration_secs.clamp(2, 30);
        self.low_battery_threshold = self.low_battery_threshold.clamp(5, 50);
        let valid_color = self.model_color.len() == 7
            && self.model_color.starts_with('#')
            && self.model_color[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !valid_color {
            self.model_color = Settings::default().model_color;
        }
        self
    }
}

pub fn settings_path(config_dir: PathBuf) -> PathBuf {
    config_dir.join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_out_of_range_values() {
        let s = Settings {
            popup_duration_secs: 100,
            low_battery_threshold: 1,
            model_color: "red".into(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.popup_duration_secs, 30);
        assert_eq!(s.low_battery_threshold, 5);
        assert_eq!(s.model_color, "#f4f4f2");
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"popupMode":"large"}"#).unwrap();
        assert_eq!(s.popup_mode, PopupMode::Large);
        assert_eq!(s.popup_duration_secs, 5);
        assert!(!s.playstation_bluetooth_battery);
        assert!(s.taskbar_indicators);
    }
}
