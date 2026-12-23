use serde::{Deserialize, Serialize};

/// Device manufacturer family, used to pick parsers and visuals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brand {
    Apple,
    Beats,
    Xiaomi,
    #[serde(rename = "gamesir")]
    GameSir,
    #[serde(rename = "playstation")]
    PlayStation,
    Xbox,
    Other,
}

/// Physical shape used to choose the 3D model shown in the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeFamily {
    /// Earbuds with a stem and a flip-lid case.
    Stem,
    /// Stemless earbuds with a pill shaped case.
    Bean,
    /// Over-ear headphones without a case.
    Headphones,
    /// Game controller with a single battery and offset sticks.
    Gamepad,
    /// Game controller with both sticks at the bottom.
    #[serde(rename = "playstation")]
    PlayStation,
}

/// Where the battery values currently shown come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatterySource {
    None,
    Apple,
    FastPair,
    Xiaomi,
    /// Asked to a game controller directly.
    Controller,
    Windows,
}

/// Battery of a single component (left bud, right bud or case).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    /// Charge level in percent, `None` when unknown or the component is absent.
    pub level: Option<u8>,
    pub charging: bool,
}

impl Battery {
    pub const UNKNOWN: Battery = Battery {
        level: None,
        charging: false,
    };

    pub fn new(level: Option<u8>, charging: bool) -> Self {
        Self { level, charging }
    }
}

/// Everything the UI needs to render a headset or a game controller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadsetState {
    /// Windows device id of the paired headset.
    pub id: String,
    /// Name as shown in Windows Bluetooth settings.
    pub name: String,
    pub brand: Brand,
    /// Human readable model name, e.g. "AirPods Pro 2".
    pub model: String,
    pub family: ShapeFamily,
    pub left: Battery,
    pub right: Battery,
    pub case: Battery,
    /// Single combined level, used when per-bud values are unavailable.
    pub single: Option<u8>,
    /// The combined battery is charging; its level may be unknown meanwhile.
    pub single_charging: bool,
    /// `single` stands for a coarse step (empty, low, medium, full).
    pub single_approximate: bool,
    pub left_in_ear: Option<bool>,
    pub right_in_ear: Option<bool>,
    pub lid_open: Option<bool>,
    pub source: BatterySource,
    pub connected: bool,
}

impl HeadsetState {
    /// True when at least one battery value is known.
    pub fn has_battery(&self) -> bool {
        self.left.level.is_some()
            || self.right.level.is_some()
            || self.case.level.is_some()
            || self.single.is_some()
    }

    /// Lowest known level among the buds (case excluded).
    pub fn lowest_bud_level(&self) -> Option<u8> {
        [self.left.level, self.right.level, self.single]
            .into_iter()
            .flatten()
            .min()
    }
}
