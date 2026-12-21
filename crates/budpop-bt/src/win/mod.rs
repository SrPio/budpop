//! Windows Runtime based watchers.

mod battery;
mod devices;
mod props;
mod watcher;

pub use battery::windows_battery_level;
pub use devices::{resolve_device, DeviceEvent, DeviceWatcher, ResolvedDevice};
pub use watcher::AdvertisementWatcher;
