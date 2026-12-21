use windows::Devices::Enumeration::DeviceInformationKind;

use super::devices::container_nodes;
use super::props::get_u8;

/// PKEY of the battery level Windows shows in Bluetooth settings
/// (reported by headsets over the hands-free profile).
const KEY_BATTERY_LEVEL: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";

/// Battery level Windows knows for a headset, as a single percentage.
/// Blocking: call it from a worker thread.
pub fn windows_battery_level(container_id: &str) -> Option<u8> {
    container_nodes(
        container_id,
        DeviceInformationKind::Device,
        &[KEY_BATTERY_LEVEL],
    )
    .iter()
    .find_map(|props| get_u8(props, KEY_BATTERY_LEVEL))
    .map(|level| level.min(100))
}
