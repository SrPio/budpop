//! Xbox controllers: product ids and the coarse battery levels of XInput.

use crate::gamepad::Reading;

pub const VENDOR_ID: u16 = 0x045E;

/// Product ids used over Bluetooth, where Windows knows the exact level and
/// XInput does not report it.
const BLUETOOTH_PRODUCT_IDS: &[(u16, &str)] = &[
    (0x02E0, "Xbox Wireless Controller"),
    (0x02FD, "Xbox Wireless Controller"),
    (0x0B20, "Xbox Wireless Controller"),
    (0x0B13, "Xbox Wireless Controller"),
    (0x0B05, "Xbox Elite Controller Series 2"),
    (0x0B22, "Xbox Elite Controller Series 2"),
    (0x0B0C, "Xbox Adaptive Controller"),
    (0x0B21, "Xbox Adaptive Controller"),
];

/// Name of a controller connected over Bluetooth.
pub fn bluetooth_name(product_id: u16) -> Option<&'static str> {
    BLUETOOTH_PRODUCT_IDS
        .iter()
        .find(|(id, _)| *id == product_id)
        .map(|(_, name)| *name)
}

const TYPE_ALKALINE: u8 = 2;
const TYPE_NIMH: u8 = 3;

/// Battery reported by XInput, `None` when it has no usable level. "Wired" is
/// one of those cases: several wireless receivers also claim to be wired.
pub fn xinput_battery(battery_type: u8, level: u8) -> Option<Reading> {
    if !matches!(battery_type, TYPE_ALKALINE | TYPE_NIMH) {
        return None;
    }
    // Documented ranges: 0-10, 10-40, 40-70 and 70-100%.
    let level = match level {
        0 => 5,
        1 => 20,
        2 => 55,
        3 => 100,
        _ => return None,
    };
    Some(Reading {
        approximate: true,
        ..Reading::level(level)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_batteries_count() {
        assert_eq!(xinput_battery(1, 3), None); // Wired, also GameSir receivers.
        assert_eq!(xinput_battery(0, 0), None);
        assert_eq!(xinput_battery(0xFF, 0), None);
        assert_eq!(xinput_battery(2, 9), None);
        let low = xinput_battery(3, 1).unwrap();
        assert_eq!((low.level, low.approximate), (Some(20), true));
    }

    #[test]
    fn bluetooth_ids() {
        assert_eq!(bluetooth_name(0x0B13), Some("Xbox Wireless Controller"));
        assert_eq!(bluetooth_name(0x028E), None);
    }
}
