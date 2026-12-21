//! Xiaomi / Redmi specific advertisements.
//!
//! Xiaomi earbuds advertise manufacturer data under their own company id.
//! The battery layout is not publicly documented and varies between models,
//! so it is decoded from captures of real devices (see `capture`). Until a
//! layout is confirmed for a model, BudPop relies on Fast Pair or on the
//! battery level Windows reports for the connected device.

use crate::state::Battery;

pub const COMPANY_ID: u16 = 0x038F;

/// Battery values decoded from a Xiaomi advertisement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XiaomiBattery {
    pub left: Battery,
    pub right: Battery,
    pub case: Battery,
}

/// Known advertisement layouts. Each entry describes where the battery bytes
/// live for a family of payloads, identified by a fixed prefix.
struct Layout {
    prefix: &'static [u8],
    left: usize,
    right: usize,
    case: usize,
}

/// Confirmed layouts. Filled in from device captures.
const LAYOUTS: &[Layout] = &[];

fn decode(byte: u8) -> Battery {
    let level = byte & 0x7F;
    Battery::new((level <= 100).then_some(level), byte & 0x80 != 0)
}

pub fn parse(data: &[u8]) -> Option<XiaomiBattery> {
    LAYOUTS.iter().find_map(|layout| {
        if !data.starts_with(layout.prefix) {
            return None;
        }
        let max = layout.left.max(layout.right).max(layout.case);
        (data.len() > max).then(|| XiaomiBattery {
            left: decode(data[layout.left]),
            right: decode(data[layout.right]),
            case: decode(data[layout.case]),
        })
    })
}

/// Heuristic check on the device name shown by Windows.
pub fn is_xiaomi_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["redmi", "xiaomi", "mi true wireless", "mi buds", "poco"]
        .iter()
        .any(|needle| lower.contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_names() {
        assert!(is_xiaomi_name("Redmi Buds 8 Lite"));
        assert!(is_xiaomi_name("Xiaomi Buds 5"));
        assert!(!is_xiaomi_name("WH-1000XM5"));
    }

    #[test]
    fn unknown_layout_returns_none() {
        assert!(parse(&[0x01, 0x02, 0x03]).is_none());
    }
}
