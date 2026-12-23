//! Finds game controllers and polls their battery.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Devices::Enumeration::DeviceInformation;

use super::battery::windows_battery_level;
use super::devices::is_connected;
use super::props::{get_guid, keys};
use super::{hid, xinput};
use crate::gamepad::{GamepadEvent, GamepadInfo, GamepadTracker, Reading};
use crate::protocols::gamesir::{self, GameSirModel};
use crate::protocols::playstation::{self, PlayStationModel, Report};
use crate::protocols::xbox;
use crate::state::{BatterySource, Brand, ShapeFamily};

/// How often to look for controllers that are off or were just plugged in.
const SEARCH_INTERVAL: Duration = Duration::from_secs(3);
/// How often the battery of a connected controller is refreshed.
const BATTERY_INTERVAL: Duration = Duration::from_secs(20);
/// A controller that is on answers within a few milliseconds.
const REPLY_TIMEOUT: Duration = Duration::from_millis(1000);

const KEY_CONTAINER_ID: &str = "System.Devices.ContainerId";

/// Watches known controllers from a background thread until dropped.
pub struct GamepadWatcher {
    stop: Arc<AtomicBool>,
}

impl GamepadWatcher {
    /// `full_reports` allows switching PlayStation controllers to full reports
    /// over Bluetooth (see `protocols::playstation`). It can change any time.
    pub fn start(tx: Sender<GamepadEvent>, full_reports: Arc<AtomicBool>) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        thread::Builder::new()
            .name("budpop-gamepads".into())
            .spawn(move || run(&tx, &full_reports, &stopped))?;
        Ok(Self { stop })
    }
}

impl Drop for GamepadWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// How to reach a controller.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    GameSir {
        model: &'static GameSirModel,
        paths: Vec<String>,
    },
    PlayStation {
        model: &'static PlayStationModel,
        path: String,
        bluetooth: bool,
    },
    XboxBluetooth {
        name: &'static str,
        container: String,
    },
    XInput {
        slot: u32,
        name: &'static str,
        brand: Brand,
    },
}

impl Source {
    fn info(&self) -> GamepadInfo {
        match self {
            Source::GameSir { model, .. } => GamepadInfo {
                id: model.id.into(),
                name: model.name,
                brand: Brand::GameSir,
                family: ShapeFamily::Gamepad,
                source: BatterySource::Controller,
                min_rise: 5,
            },
            Source::PlayStation { model, path, .. } => GamepadInfo {
                id: path.to_ascii_lowercase(),
                name: model.name,
                brand: Brand::PlayStation,
                family: ShapeFamily::PlayStation,
                source: BatterySource::Controller,
                // Levels come in steps of 10: ignore a single step up.
                min_rise: 11,
            },
            Source::XboxBluetooth { name, container } => GamepadInfo {
                id: format!("xbox:{container}"),
                name,
                brand: Brand::Xbox,
                family: ShapeFamily::Gamepad,
                source: BatterySource::Windows,
                min_rise: 1,
            },
            Source::XInput { slot, name, brand } => GamepadInfo {
                id: format!("xinput:{slot}"),
                name,
                brand: *brand,
                family: ShapeFamily::Gamepad,
                source: BatterySource::Windows,
                min_rise: 1,
            },
        }
    }

    /// Battery right now, `None` when the controller is off.
    fn poll(&self, full_reports: bool) -> Option<Reading> {
        match self {
            Source::GameSir { paths, .. } => paths.iter().find_map(|path| query_gamesir(path)),
            Source::PlayStation {
                model,
                path,
                bluetooth,
            } => query_playstation(model, path, *bluetooth, full_reports),
            Source::XboxBluetooth { container, .. } => {
                if !is_connected(container) {
                    return None;
                }
                Some(windows_battery_level(container).map_or(Reading::UNKNOWN, Reading::level))
            }
            Source::XInput { slot, .. } => xinput::battery(*slot),
        }
    }
}

struct Polled {
    source: Source,
    tracker: GamepadTracker,
    next_poll: Instant,
}

fn run(tx: &Sender<GamepadEvent>, full_reports: &AtomicBool, stop: &AtomicBool) {
    let mut gamepads: BTreeMap<String, Polled> = BTreeMap::new();
    let mut containers = HashMap::new();
    let mut initial = true;
    let mut last_full = full_reports.load(Ordering::Relaxed);

    while !stop.load(Ordering::Relaxed) {
        let full = full_reports.load(Ordering::Relaxed);
        let setting_changed = std::mem::replace(&mut last_full, full) != full;

        let mut found: BTreeMap<String, Source> = discover(&hid::interfaces(), &mut containers)
            .into_iter()
            .map(|source| (source.info().id, source))
            .collect();
        for (id, source) in &found {
            gamepads.entry(id.clone()).or_insert_with(|| Polled {
                source: source.clone(),
                tracker: GamepadTracker::new(source.info()),
                next_poll: Instant::now(),
            });
        }

        for (id, pad) in &mut gamepads {
            let reading = match found.remove(id) {
                Some(source) => {
                    // A new way to reach it is worth an immediate check.
                    let changed = std::mem::replace(&mut pad.source, source) != pad.source;
                    if !changed && !setting_changed && Instant::now() < pad.next_poll {
                        continue;
                    }
                    pad.source.poll(full)
                }
                None => None,
            };
            if let Some(event) = pad.tracker.on_poll(reading, initial) {
                if tx.send(event).is_err() {
                    return;
                }
            }
            pad.next_poll = Instant::now()
                + if pad.tracker.is_settled() {
                    BATTERY_INTERVAL
                } else {
                    SEARCH_INTERVAL
                };
        }
        gamepads.retain(|_, pad| pad.tracker.is_connected());
        initial = false;
        thread::sleep(SEARCH_INTERVAL);
    }
}

/// Controllers that may be on, given the HID interfaces present.
fn discover(present: &[String], containers: &mut HashMap<String, String>) -> Vec<Source> {
    let mut sources = hid_sources(present);
    containers.retain(|path, _| present.contains(path));

    for path in present {
        let Some(name) = hid::device_ids(path)
            .filter(|ids| ids.vendor == xbox::VENDOR_ID && ids.bluetooth)
            .and_then(|ids| xbox::bluetooth_name(ids.product))
        else {
            continue;
        };
        if !containers.contains_key(path) {
            let Some(container) = container_id(path) else {
                continue;
            };
            containers.insert(path.clone(), container);
        }
        // A controller has several interfaces; they share its container and
        // therefore its id, so duplicates collapse later.
        sources.push(Source::XboxBluetooth {
            name,
            container: containers[path].clone(),
        });
    }

    for slot in 0..xinput::SLOTS {
        if xinput::battery(slot).is_none() {
            continue;
        }
        let (vendor, product) = xinput::ids(slot).unwrap_or_default();
        let is_xbox = vendor == xbox::VENDOR_ID;
        if is_xbox && xbox::bluetooth_name(product).is_some() {
            continue;
        }
        sources.push(Source::XInput {
            slot,
            name: if is_xbox {
                "Xbox Wireless Controller"
            } else {
                "XInput Controller"
            },
            brand: if is_xbox { Brand::Xbox } else { Brand::Other },
        });
    }
    sources
}

/// Controllers read directly over HID.
fn hid_sources(present: &[String]) -> Vec<Source> {
    let mut sources: Vec<Source> = gamesir::MODELS
        .iter()
        .map(|model| Source::GameSir {
            model,
            paths: gamesir_paths(present, model),
        })
        .filter(|source| !matches!(source, Source::GameSir { paths, .. } if paths.is_empty()))
        .collect();
    sources.extend(present.iter().filter_map(|path| {
        let ids = hid::device_ids(path).filter(|ids| ids.vendor == playstation::VENDOR_ID)?;
        Some(Source::PlayStation {
            model: playstation::model(ids.product)?,
            path: path.clone(),
            bluetooth: ids.bluetooth,
        })
    }));
    sources
}

/// Interfaces of a model, in the order of its product ids. The gamepad
/// interfaces (`&ig_`) are left out: games use them and they never carry the
/// vendor collection.
fn gamesir_paths(present: &[String], model: &GameSirModel) -> Vec<String> {
    model
        .product_ids
        .iter()
        .flat_map(|pid| {
            present.iter().filter(move |path| {
                hid::device_ids(path)
                    .is_some_and(|ids| ids.vendor == gamesir::VENDOR_ID && ids.product == *pid)
                    && !path.to_ascii_lowercase().contains("&ig_")
            })
        })
        .cloned()
        .collect()
}

/// PnP container of an interface, "{GUID}".
fn container_id(path: &str) -> Option<String> {
    let info = DeviceInformation::CreateFromIdAsyncAdditionalProperties(
        &HSTRING::from(path),
        &keys(&[KEY_CONTAINER_ID]),
    )
    .and_then(|op| op.join())
    .ok()?;
    let guid = get_guid(&info.Properties().ok()?, KEY_CONTAINER_ID)?;
    Some(format!("{{{guid:?}}}"))
}

/// Asks a GameSir controller for its battery. `None` when the interface is not
/// the vendor collection, cannot be opened, or the controller is off.
fn query_gamesir(path: &str) -> Option<Reading> {
    let device = hid::open(path).ok()?;
    let caps = device.capabilities()?;
    if caps.UsagePage != gamesir::USAGE_PAGE
        || caps.InputReportByteLength as usize != gamesir::REPORT_LEN
        || caps.OutputReportByteLength as usize != gamesir::REPORT_LEN
    {
        return None;
    }
    let deadline = Instant::now() + REPLY_TIMEOUT;
    device.write(&mut gamesir::request(), deadline).ok()?;
    // Input state reports share the collection: skip them until the reply.
    let mut report = [0u8; gamesir::REPORT_LEN];
    while Instant::now() < deadline {
        let len = device.read(&mut report, deadline).ok()?;
        if let Some(reading) = gamesir::parse(&report[..len]) {
            return Some(reading);
        }
    }
    None
}

/// Listens to a PlayStation controller. `None` when the interface is not the
/// gamepad, cannot be opened, or the controller is off.
fn query_playstation(
    model: &PlayStationModel,
    path: &str,
    bluetooth: bool,
    full_reports: bool,
) -> Option<Reading> {
    const GENERIC_DESKTOP: u16 = 0x01;
    const GAMEPAD: u16 = 0x05;

    let device = hid::open(path).ok()?;
    let caps = device.capabilities()?;
    if (caps.UsagePage, caps.Usage) != (GENERIC_DESKTOP, GAMEPAD) {
        return None;
    }
    let mut report = vec![0u8; caps.InputReportByteLength as usize];
    let mut switched = false;
    let mut deadline = Instant::now() + REPLY_TIMEOUT;
    while Instant::now() < deadline {
        let Ok(len) = device.read(&mut report, deadline) else {
            break;
        };
        match playstation::parse(model.generation, &report[..len], bluetooth) {
            Some(Report::Battery(reading)) => return Some(reading),
            Some(Report::ControllerOff) => return None,
            Some(Report::Minimal) if !full_reports => break,
            Some(Report::Minimal) if !switched => {
                switched = true;
                let mut feature = vec![0u8; (caps.FeatureReportByteLength as usize).max(64)];
                if !device.feature(model.generation.calibration_report(), &mut feature) {
                    break;
                }
                deadline = Instant::now() + REPLY_TIMEOUT;
            }
            _ => {}
        }
    }
    // It is there, but keeps its battery to itself.
    Some(Reading::UNKNOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAMESIR_RECEIVER: &str = r"\\?\HID#VID_3537&PID_1098&MI_02#8&1&0&0000#{x}";
    const GAMESIR_CABLE: &str = r"\\?\HID#VID_3537&PID_100F&MI_02#8&2&0&0000#{x}";
    const DUALSENSE_BT: &str =
        r"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0002054c_PID&0ce6#8&3&0&0000#{x}";

    #[test]
    fn finds_hid_controllers() {
        let present: Vec<String> = [
            GAMESIR_RECEIVER,
            r"\\?\HID#VID_3537&PID_1098&IG_00#9&1&0&0000#{x}",
            GAMESIR_CABLE,
            r"\\?\HID#VID_046D&PID_C52B&MI_02#8&3&0&0000#{x}",
            DUALSENSE_BT,
            r"\\?\HID#VID_054C&PID_0001#8&4&0&0000#{x}",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            hid_sources(&present),
            [
                Source::GameSir {
                    model: &gamesir::MODELS[0],
                    // The cable goes first.
                    paths: vec![GAMESIR_CABLE.into(), GAMESIR_RECEIVER.into()],
                },
                Source::PlayStation {
                    model: playstation::model(0x0CE6).unwrap(),
                    path: DUALSENSE_BT.into(),
                    bluetooth: true,
                },
            ]
        );
        assert!(hid_sources(&[]).is_empty());
    }

    /// Lists the controllers that are on right now:
    /// `cargo test -p budpop-bt -- --ignored --nocapture reads_real`
    #[test]
    #[ignore]
    fn reads_real_controllers() {
        let sources = discover(&hid::interfaces(), &mut HashMap::new());
        let start = Instant::now();
        assert!(!is_connected("{none}"));
        println!("Bluetooth check: {:?}", start.elapsed());
        for slot in 0..xinput::SLOTS {
            println!(
                "slot {slot}: {:x?} {:?}",
                xinput::ids(slot),
                xinput::battery(slot)
            );
        }
        let readings: Vec<_> = sources
            .iter()
            .filter_map(|s| Some((s.info().name, s.poll(false)?)))
            .collect();
        println!("{readings:?}");
        assert!(!readings.is_empty());
    }
}
