//! Correlates connected headsets with nearby BLE advertisements.
//!
//! Headsets advertise from rotating random addresses, so an advertisement
//! cannot be tied to a paired device by address. Instead the tracker matches
//! on brand, model and signal strength: the headset in use is normally the
//! closest one, so its advertisements are the strongest.

use std::collections::BTreeMap;

use crate::advert::RawAdvertisement;
use crate::catalog::{self, Identity};
use crate::protocols::{apple, fast_pair, xiaomi};
use crate::state::{Battery, BatterySource, Brand, HeadsetState};

/// How long an observation stays usable for a device that connects later.
const OBSERVATION_TTL_MS: u64 = 15_000;
/// Minimum signal when the model is known and must match.
const MIN_RSSI_KNOWN_MODEL: i16 = -80;
/// Minimum signal when matching on brand only (stricter, avoids neighbours).
const MIN_RSSI_BRAND_ONLY: i16 = -68;
/// Advertisements weaker than the strongest recent one by more than this are
/// assumed to come from another, farther headset.
const RSSI_WINDOW: i16 = 12;
const ANCHOR_TTL_MS: u64 = 10_000;

/// A paired headset that just connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub id: String,
    pub name: String,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
}

#[derive(Debug, Clone, Copy)]
enum Observation {
    Apple(apple::ProximityStatus),
    FastPair(fast_pair::FastPairBattery),
    Xiaomi(xiaomi::XiaomiBattery),
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    at_ms: u64,
    rssi: i16,
    observation: Observation,
}

#[derive(Debug, Clone)]
struct Tracked {
    state: HeadsetState,
    apple_model_id: Option<u16>,
    windows_level: Option<u8>,
    /// Strongest accepted signal and when it was seen.
    anchor: Option<(i16, u64)>,
}

#[derive(Debug, Default)]
pub struct Tracker {
    devices: BTreeMap<String, Tracked>,
    recent: Vec<Seen>,
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: &str) -> Option<&HeadsetState> {
        self.devices.get(id).map(|t| &t.state)
    }

    pub fn all(&self) -> Vec<HeadsetState> {
        self.devices.values().map(|t| t.state.clone()).collect()
    }

    pub fn is_connected(&self, id: &str) -> bool {
        self.devices.contains_key(id)
    }

    /// Registers a connected headset and fills it with any recent observation.
    pub fn on_connected(&mut self, device: ConnectedDevice, now_ms: u64) -> HeadsetState {
        let identity = catalog::identify(&device.name, device.vendor_id, device.product_id);
        let mut tracked = Tracked {
            state: initial_state(&device, &identity),
            apple_model_id: identity.apple_model_id,
            windows_level: None,
            anchor: None,
        };

        self.prune(now_ms);
        let mut candidates: Vec<Seen> = self.recent.clone();
        // Strongest first so the anchor is set by the closest headset.
        candidates.sort_by(|a, b| b.rssi.cmp(&a.rssi).then(b.at_ms.cmp(&a.at_ms)));
        if let Some(best) = candidates.iter().find(|s| accepts(&tracked, s, now_ms)) {
            let best = *best;
            // Prefer the newest observation of that same kind and model.
            let newest = candidates
                .iter()
                .filter(|s| accepts(&tracked, s, now_ms) && same_kind(s, &best))
                .max_by_key(|s| s.at_ms)
                .copied()
                .unwrap_or(best);
            tracked.anchor = Some((best.rssi, best.at_ms));
            apply(&mut tracked, &newest.observation);
        }

        let state = tracked.state.clone();
        self.devices.insert(device.id, tracked);
        state
    }

    pub fn on_disconnected(&mut self, id: &str) -> Option<HeadsetState> {
        self.devices.remove(id).map(|mut t| {
            t.state.connected = false;
            t.state
        })
    }

    /// Processes an advertisement and returns the headsets whose state changed.
    pub fn on_advertisement(&mut self, adv: &RawAdvertisement, now_ms: u64) -> Vec<HeadsetState> {
        self.prune(now_ms);
        let observations = observe(adv);
        let mut changed = Vec::new();

        for observation in observations {
            let seen = Seen {
                at_ms: now_ms,
                rssi: adv.rssi,
                observation,
            };
            self.recent.push(seen);

            for tracked in self.devices.values_mut() {
                if !accepts(tracked, &seen, now_ms) {
                    continue;
                }
                let before = tracked.state.clone();
                let anchor_expired = tracked.anchor.is_none_or(|(rssi, at)| {
                    now_ms.saturating_sub(at) > ANCHOR_TTL_MS || seen.rssi >= rssi
                });
                if anchor_expired {
                    tracked.anchor = Some((seen.rssi, now_ms));
                }
                apply(tracked, &seen.observation);
                if tracked.state != before
                    && !changed
                        .iter()
                        .any(|s: &HeadsetState| s.id == tracked.state.id)
                {
                    changed.push(tracked.state.clone());
                }
            }
        }
        changed
    }

    /// Stores the battery level Windows reports for the device (single value).
    pub fn set_windows_battery(&mut self, id: &str, level: Option<u8>) -> Option<HeadsetState> {
        let tracked = self.devices.get_mut(id)?;
        tracked.windows_level = level;
        if matches!(
            tracked.state.source,
            BatterySource::None | BatterySource::Windows
        ) {
            let before = tracked.state.clone();
            tracked.state.single = level;
            tracked.state.source = if level.is_some() {
                BatterySource::Windows
            } else {
                BatterySource::None
            };
            if tracked.state != before {
                return Some(tracked.state.clone());
            }
        }
        None
    }

    fn prune(&mut self, now_ms: u64) {
        self.recent
            .retain(|s| now_ms.saturating_sub(s.at_ms) <= OBSERVATION_TTL_MS);
    }
}

fn initial_state(device: &ConnectedDevice, identity: &Identity) -> HeadsetState {
    HeadsetState {
        id: device.id.clone(),
        name: device.name.clone(),
        brand: identity.brand,
        model: identity.model.clone(),
        family: identity.family,
        left: Battery::UNKNOWN,
        right: Battery::UNKNOWN,
        case: Battery::UNKNOWN,
        single: None,
        single_charging: false,
        single_approximate: false,
        left_in_ear: None,
        right_in_ear: None,
        lid_open: None,
        source: BatterySource::None,
        connected: true,
    }
}

fn observe(adv: &RawAdvertisement) -> Vec<Observation> {
    let mut out = Vec::new();
    if let Some(status) = adv.manufacturer(apple::COMPANY_ID).and_then(apple::parse) {
        out.push(Observation::Apple(status));
    }
    if let Some(fast_pair::FastPairAdvert::NotDiscoverable { battery: Some(b) }) = adv
        .service(fast_pair::SERVICE_UUID)
        .and_then(fast_pair::parse)
    {
        out.push(Observation::FastPair(b));
    }
    if let Some(b) = adv.manufacturer(xiaomi::COMPANY_ID).and_then(xiaomi::parse) {
        out.push(Observation::Xiaomi(b));
    }
    out
}

fn is_apple_brand(brand: Brand) -> bool {
    matches!(brand, Brand::Apple | Brand::Beats)
}

fn same_kind(a: &Seen, b: &Seen) -> bool {
    match (&a.observation, &b.observation) {
        (Observation::Apple(x), Observation::Apple(y)) => x.model_id == y.model_id,
        (Observation::FastPair(_), Observation::FastPair(_)) => true,
        (Observation::Xiaomi(_), Observation::Xiaomi(_)) => true,
        _ => false,
    }
}

fn accepts(tracked: &Tracked, seen: &Seen, now_ms: u64) -> bool {
    if let Some((anchor_rssi, at)) = tracked.anchor {
        let fresh = now_ms.saturating_sub(at) <= ANCHOR_TTL_MS;
        if fresh && seen.rssi < anchor_rssi - RSSI_WINDOW {
            return false;
        }
    }
    let brand = tracked.state.brand;
    match &seen.observation {
        Observation::Apple(status) => {
            if !is_apple_brand(brand) {
                return false;
            }
            match tracked.apple_model_id {
                Some(id) => id == status.model_id && seen.rssi >= MIN_RSSI_KNOWN_MODEL,
                None => seen.rssi >= MIN_RSSI_BRAND_ONLY,
            }
        }
        Observation::FastPair(_) => !is_apple_brand(brand) && seen.rssi >= MIN_RSSI_BRAND_ONLY,
        Observation::Xiaomi(_) => brand == Brand::Xiaomi && seen.rssi >= MIN_RSSI_KNOWN_MODEL,
    }
}

fn apply(tracked: &mut Tracked, observation: &Observation) {
    let state = &mut tracked.state;
    match observation {
        Observation::Apple(status) => {
            if tracked.apple_model_id.is_none() {
                if let Some(model) = status.model() {
                    let identity = catalog::from_apple_model(model);
                    state.brand = identity.brand;
                    state.model = identity.model;
                    state.family = identity.family;
                    tracked.apple_model_id = Some(model.id);
                }
            }
            state.left = status.left;
            state.right = status.right;
            state.case = status.case;
            state.left_in_ear = Some(status.left_in_ear);
            state.right_in_ear = Some(status.right_in_ear);
            state.lid_open = Some(status.lid_open);
            state.single = None;
            state.source = BatterySource::Apple;
        }
        Observation::FastPair(b) => {
            state.left = b.left;
            state.right = b.right;
            state.case = b.case;
            state.single = None;
            state.source = BatterySource::FastPair;
        }
        Observation::Xiaomi(b) => {
            state.left = b.left;
            state.right = b.right;
            state.case = b.case;
            state.single = None;
            state.source = BatterySource::Xiaomi;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advert::from_hex;
    use crate::state::ShapeFamily;

    fn apple_adv(head: &str, rssi: i16) -> RawAdvertisement {
        let mut data = from_hex(head).unwrap();
        data.extend(std::iter::repeat(0).take(17));
        RawAdvertisement {
            rssi,
            manufacturer_data: vec![(apple::COMPANY_ID, data)],
            ..Default::default()
        }
    }

    fn fast_pair_adv(hex: &str, rssi: i16) -> RawAdvertisement {
        RawAdvertisement {
            rssi,
            service_data: vec![(fast_pair::SERVICE_UUID, from_hex(hex).unwrap())],
            ..Default::default()
        }
    }

    fn device(id: &str, name: &str) -> ConnectedDevice {
        ConnectedDevice {
            id: id.into(),
            name: name.into(),
            vendor_id: None,
            product_id: None,
        }
    }

    const PRO2: &str = "07 19 01 14 20 2b 97 25 00 00";

    #[test]
    fn advertisement_before_connect_is_used() {
        let mut t = Tracker::new();
        t.on_advertisement(&apple_adv(PRO2, -50), 1_000);
        let s = t.on_connected(device("a", "My headphones"), 2_000);
        // Unknown brand by name: Apple advertisement must not be applied.
        assert_eq!(s.source, BatterySource::None);

        let s = t.on_connected(device("b", "Ana's AirPods"), 2_000);
        assert_eq!(s.model, "AirPods Pro 2");
        assert_eq!(s.family, ShapeFamily::Stem);
        assert_eq!(s.left.level, Some(70));
        assert_eq!(s.case.level, Some(50));
        assert_eq!(s.source, BatterySource::Apple);
    }

    #[test]
    fn updates_after_connect_and_reports_changes_once() {
        let mut t = Tracker::new();
        t.on_connected(device("b", "AirPods Pro"), 0);
        let changed = t.on_advertisement(&apple_adv(PRO2, -55), 100);
        assert_eq!(changed.len(), 1);
        assert!(t.on_advertisement(&apple_adv(PRO2, -55), 200).is_empty());
    }

    #[test]
    fn far_or_weaker_headsets_are_ignored() {
        let mut t = Tracker::new();
        t.on_connected(device("b", "AirPods"), 0);
        assert!(t.on_advertisement(&apple_adv(PRO2, -90), 10).is_empty());
        assert_eq!(t.on_advertisement(&apple_adv(PRO2, -45), 20).len(), 1);
        // A neighbour's identical model, much weaker, must not overwrite.
        let other = "07 19 01 14 20 2b 11 21 00 00";
        assert!(t.on_advertisement(&apple_adv(other, -75), 30).is_empty());
        assert_eq!(t.get("b").unwrap().left.level, Some(70));
    }

    #[test]
    fn fast_pair_goes_to_non_apple_devices() {
        let mut t = Tracker::new();
        t.on_connected(device("air", "AirPods"), 0);
        t.on_connected(device("redmi", "Redmi Buds 8 Lite"), 0);
        let changed = t.on_advertisement(&fast_pair_adv("00 33 d0 4b 64", -50), 10);
        assert_eq!(changed.len(), 1);
        let s = &changed[0];
        assert_eq!(s.id, "redmi");
        assert_eq!(s.left, Battery::new(Some(80), true));
        assert_eq!(s.case.level, Some(100));
        assert_eq!(s.source, BatterySource::FastPair);
    }

    #[test]
    fn windows_battery_is_a_fallback() {
        let mut t = Tracker::new();
        t.on_connected(device("redmi", "Redmi Buds 8 Lite"), 0);
        let s = t.set_windows_battery("redmi", Some(60)).unwrap();
        assert_eq!(s.single, Some(60));
        assert_eq!(s.source, BatterySource::Windows);

        t.on_advertisement(&fast_pair_adv("00 33 d0 4b 64", -50), 10);
        assert!(t.set_windows_battery("redmi", Some(50)).is_none());
        assert_eq!(t.get("redmi").unwrap().single, None);
    }

    #[test]
    fn disconnect_removes_device() {
        let mut t = Tracker::new();
        t.on_connected(device("b", "AirPods"), 0);
        let s = t.on_disconnected("b").unwrap();
        assert!(!s.connected);
        assert!(!t.is_connected("b"));
        assert!(t.on_disconnected("b").is_none());
    }
}
