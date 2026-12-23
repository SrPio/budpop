//! Turns periodic battery readings of a controller into connection and
//! battery changes.

use crate::protocols::gamesir::{GameSirModel, Reading};
use crate::state::{Battery, BatterySource, Brand, HeadsetState, ShapeFamily};

/// Consecutive unanswered polls before the controller counts as off. One is
/// tolerated so a lost packet, or switching between the receiver and the
/// cable, does not look like a new connection.
const MAX_MISSES: u8 = 2;
/// The reported level wobbles by a couple of points. A battery in use cannot
/// go up, so smaller rises than this are ignored.
const MIN_RISE: u8 = 5;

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
    model: &'static GameSirModel,
    state: Option<HeadsetState>,
    misses: u8,
    polled: bool,
}

impl GamepadTracker {
    pub fn new(model: &'static GameSirModel) -> Self {
        Self {
            model,
            state: None,
            misses: 0,
            polled: false,
        }
    }

    /// True while the controller is on and answered the last poll.
    pub fn is_stable(&self) -> bool {
        self.state.is_some() && self.misses == 0
    }

    /// Processes the result of a poll, `None` when nothing answered.
    pub fn on_poll(&mut self, reading: Option<Reading>) -> Option<GamepadEvent> {
        let initial = !std::mem::replace(&mut self.polled, true);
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
            let mut state = initial_state(self.model);
            apply(&mut state, reading);
            self.state = Some(state.clone());
            return Some(GamepadEvent::Connected { state, initial });
        };
        let before = state.clone();
        apply(state, reading);
        (*state != before).then(|| GamepadEvent::Updated(state.clone()))
    }
}

fn apply(state: &mut HeadsetState, reading: Reading) {
    match reading {
        // Keep the last known level: none is reported while charging.
        Reading::Charging => state.single_charging = true,
        Reading::Level(level) => {
            let wobble = !state.single_charging
                && state
                    .single
                    .is_some_and(|last| level > last && level - last < MIN_RISE);
            if !wobble {
                state.single = Some(level);
            }
            state.single_charging = false;
        }
    }
}

fn initial_state(model: &GameSirModel) -> HeadsetState {
    HeadsetState {
        id: model.id.into(),
        name: model.name.into(),
        brand: Brand::GameSir,
        model: model.name.into(),
        family: ShapeFamily::Gamepad,
        left: Battery::UNKNOWN,
        right: Battery::UNKNOWN,
        case: Battery::UNKNOWN,
        single: None,
        single_charging: false,
        left_in_ear: None,
        right_in_ear: None,
        lid_open: None,
        source: BatterySource::GameSir,
        connected: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocols::gamesir::MODELS;

    fn tracker() -> GamepadTracker {
        GamepadTracker::new(&MODELS[0])
    }

    fn level(t: &GamepadTracker) -> Option<u8> {
        t.state.as_ref().unwrap().single
    }

    #[test]
    fn initial_only_on_the_first_poll() {
        let mut t = tracker();
        assert!(matches!(
            t.on_poll(Some(Reading::Level(80))),
            Some(GamepadEvent::Connected { initial: true, .. })
        ));

        let mut t = tracker();
        assert_eq!(t.on_poll(None), None);
        assert!(matches!(
            t.on_poll(Some(Reading::Level(80))),
            Some(GamepadEvent::Connected { initial: false, .. })
        ));
    }

    #[test]
    fn ignores_small_rises_only() {
        let mut t = tracker();
        t.on_poll(Some(Reading::Level(81)));
        assert_eq!(t.on_poll(Some(Reading::Level(83))), None);
        assert!(t.on_poll(Some(Reading::Level(80))).is_some());
        assert_eq!(level(&t), Some(80));
        t.on_poll(Some(Reading::Level(85)));
        assert_eq!(level(&t), Some(85));
    }

    #[test]
    fn charging_keeps_the_last_level() {
        let mut t = tracker();
        t.on_poll(Some(Reading::Level(40)));
        let Some(GamepadEvent::Updated(s)) = t.on_poll(Some(Reading::Charging)) else {
            panic!("expected an update");
        };
        assert_eq!((s.single, s.single_charging), (Some(40), true));
        // Any level is accepted once unplugged, even a small rise.
        t.on_poll(Some(Reading::Level(42)));
        assert_eq!(level(&t), Some(42));
        assert!(!t.state.as_ref().unwrap().single_charging);
    }

    #[test]
    fn charging_without_a_known_level() {
        let mut t = tracker();
        let Some(GamepadEvent::Connected { state, .. }) = t.on_poll(Some(Reading::Charging)) else {
            panic!("expected a connection");
        };
        assert_eq!((state.single, state.single_charging), (None, true));
    }

    #[test]
    fn disconnects_after_two_misses() {
        let mut t = tracker();
        t.on_poll(Some(Reading::Level(50)));
        assert_eq!(t.on_poll(None), None);
        assert!(!t.is_stable());
        assert_eq!(t.on_poll(Some(Reading::Level(50))), None);
        assert_eq!(t.on_poll(None), None);
        assert_eq!(
            t.on_poll(None),
            Some(GamepadEvent::Disconnected {
                id: MODELS[0].id.into()
            })
        );
        assert_eq!(t.on_poll(None), None);
    }
}
