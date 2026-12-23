//! Bluetooth headset detection for BudPop.
//!
//! The crate is split in two layers:
//! - Platform independent parsing and state tracking (`protocols`, `tracker`, `catalog`),
//!   which is fully unit tested.
//! - Windows specific watchers (`win`) that feed raw advertisements and
//!   connection events into the tracker.

pub mod advert;
pub mod capture;
pub mod catalog;
pub mod gamepad;
pub mod protocols;
pub mod state;
pub mod tracker;

#[cfg(windows)]
pub mod win;

pub use advert::RawAdvertisement;
pub use gamepad::GamepadEvent;
pub use state::{Battery, BatterySource, Brand, HeadsetState, ShapeFamily};
pub use tracker::{ConnectedDevice, Tracker};

/// Milliseconds since the Unix epoch, used to timestamp observations.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}
