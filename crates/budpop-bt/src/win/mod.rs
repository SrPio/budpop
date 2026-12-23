//! Windows Runtime based watchers.

mod battery;
mod devices;
mod gamepad;
mod hid;
mod props;
mod watcher;
mod xinput;

pub use battery::windows_battery_level;
pub use devices::{resolve_device, DeviceEvent, DeviceWatcher, ResolvedDevice};
pub use gamepad::GamepadWatcher;
pub use watcher::AdvertisementWatcher;
