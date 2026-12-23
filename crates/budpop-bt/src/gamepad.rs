//! Turns periodic battery readings of a controller into connection and
//! battery changes.

use crate::state::{Battery, BatterySource, Brand, HeadsetState, ShapeFamily};

/// Consecutive unanswered polls before the controller counts as off. One is
/// tolerated so a lost packet, or switching between the receiver and the
/// cable, does not look like a new connection.
const MAX_MISSES: u8 = 2;

/// Battery of a controller at one point in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// `None` when the controller does not tell, for example while charging.
    pub level: Option<u8>,
    pub charging: bool,
    /// The level stands for a coarse step (empty, low, medium, full).
    pub approximate: bool,
}

impl Reading {
    /// The controller is on but says nothing about its battery.
    pub const UNKNOWN: Reading = Reading {
        level: None,
        charging: false,
        approximate: false,
    };

    pub fn level(level: u8) -> Self {
        Self {
            level: Some(level),
            ..Self::UNKNOWN
        }
    }

    pub fn charging(level: Option<u8>) -> Self {
        Self {
            level,
            charging: true,
            ..Self::UNKNOWN
        }
    }
}

/// What identifies a controller in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GamepadInfo {
    pub id: String,
    pub name: &'static str,
    pub brand: Brand,
    pub family: ShapeFamily,
    pub source: BatterySource,
    /// Reported levels wobble. A battery in use cannot go up, so rises smaller
    /// than this are ignored until the controller is charged or turned off.
    pub min_rise: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GamepadEvent {
    /// `initial` is true for controllers already on when BudPop started.
    Connected {
        state: HeadsetState,
        initial: bool,
    },
    Updated(HeadsetState),
    Disconnected {
        id: String,
    },
}

#[derive(Debug)]
pub struct GamepadTracker {
    info: GamepadInfo,
    state: Option<HeadsetState>,
    misses: u8,
}

impl GamepadTracker {
    pub fn new(info: GamepadInfo) -> Self {
        Self {
            info,
            state: None,
            misses: 0,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.state.is_some()
    }

    /// True while the controller answers and something is known about its
    /// battery, so there is no hurry to ask again.
    pub fn is_settled(&self) -> bool {
        self.misses == 0
            && self
                .state
                .as_ref()
                .is_some_and(|s| s.single.is_some() || s.single_charging)
    }

    /// Processes the result of a poll, `None` when nothing answered. `initial`
    /// marks the first look at the connected controllers.
    pub fn on_poll(&mut self, reading: Option<Reading>, initial: bool) -> Option<GamepadEvent> {
        let Some(reading) = reading else {
            self.misses = self.misses.saturating_add(1);
            if self.misses < MAX_MISSES {
                return None;
            }
            return self
                .state
                .take()
                .map(|s| GamepadEvent::Disconnected { id: s.id });
        };
        self.misses = 0;

        let Some(state) = &mut self.state else {
            let mut state = initial_state(&self.info);
            apply(&mut state, reading, self.info.min_rise);
            self.state = Some(state.clone());
            return Some(GamepadEvent::Connected { state, initial });
        };
        let before = state.clone();
        apply(state, reading, self.info.min_rise);
        (*state != before).then(|| GamepadEvent::Updated(state.clone()))
    }
}

fn apply(state: &mut HeadsetState, reading: Reading, min_rise: u8) {
    // Without a level, keep the last known one.
    if let Some(level) = reading.level {
        let in_use = !state.single_charging && !reading.charging;
        let wobble = in_use
            && state
                .single
                .is_some_and(|last| level > last && level - last < min_rise);
        if !wobble {
            state.single = Some(level);
        }
        state.single_approximate = reading.approximate;
    }
    state.single_charging = reading.charging;
}

fn initial_state(info: &GamepadInfo) -> HeadsetState {
    HeadsetState {
        id: info.id.clone(),
        name: info.name.into(),
        brand: info.brand,
        model: info.name.into(),
        family: info.family,
        left: Battery::UNKNOWN,
        right: Battery::UNKNOWN,
        case: Battery::UNKNOWN,
        single: None,
        single_charging: false,
        single_approximate: false,
        left_in_ear: None,
        right_in_ear: None,
        lid_open: None,
        source: info.source,
        connected: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracker() -> GamepadTracker {
        GamepadTracker::new(GamepadInfo {
            id: "pad".into(),
            name: "Pad",
            brand: Brand::Other,
            family: ShapeFamily::Gamepad,
            source: BatterySource::Controller,
            min_rise: 5,
        })
    }

    fn poll(t: &mut GamepadTracker, reading: Reading) -> Option<GamepadEvent> {
        t.on_poll(Some(reading), false)
    }

    fn state(t: &GamepadTracker) -> &HeadsetState {
        t.state.as_ref().unwrap()
    }

    #[test]
    fn connects_with_its_first_reading() {
        for initial in [true, false] {
            let event = tracker().on_poll(Some(Reading::level(80)), initial);
            let Some(GamepadEvent::Connected { state, initial: i }) = event else {
                panic!("expected a connection");
            };
            assert_eq!((state.single, i), (Some(80), initial));
        }
    }

    #[test]
    fn ignores_small_rises_only() {
        let mut t = tracker();
        poll(&mut t, Reading::level(81));
        assert_eq!(poll(&mut t, Reading::level(83)), None);
        assert!(poll(&mut t, Reading::level(80)).is_some());
        assert_eq!(state(&t).single, Some(80));
        poll(&mut t, Reading::level(85));
        assert_eq!(state(&t).single, Some(85));
    }

    #[test]
    fn charging_without_level_keeps_the_last_one() {
        let mut t = tracker();
        poll(&mut t, Reading::level(40));
        assert!(poll(&mut t, Reading::charging(None)).is_some());
        assert_eq!(
            (state(&t).single, state(&t).single_charging),
            (Some(40), true)
        );
        // Any level is accepted once unplugged, even a small rise.
        poll(&mut t, Reading::level(42));
        assert_eq!(
            (state(&t).single, state(&t).single_charging),
            (Some(42), false)
        );
    }

    #[test]
    fn charging_level_can_rise() {
        let mut t = tracker();
        poll(&mut t, Reading::level(40));
        poll(&mut t, Reading::charging(Some(41)));
        assert_eq!(state(&t).single, Some(41));
    }

    #[test]
    fn connected_without_a_known_level() {
        let mut t = tracker();
        poll(&mut t, Reading::UNKNOWN);
        assert_eq!(state(&t).single, None);
        assert!(t.is_connected() && !t.is_settled());
    }

    #[test]
    fn disconnects_after_two_misses() {
        let mut t = tracker();
        poll(&mut t, Reading::level(50));
        assert_eq!(t.on_poll(None, false), None);
        assert!(t.is_connected() && !t.is_settled());
        assert_eq!(poll(&mut t, Reading::level(50)), None);
        assert_eq!(t.on_poll(None, false), None);
        assert_eq!(
            t.on_poll(None, false),
            Some(GamepadEvent::Disconnected { id: "pad".into() })
        );
        assert_eq!(t.on_poll(None, false), None);
    }
}
