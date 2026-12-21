//! Google Fast Pair advertisements (service data UUID `0xFE2C`).
//!
//! Many Android oriented earbuds (Redmi, Pixel Buds, Sony, JBL, ...) use it.
//! - Discoverable mode: the service data is the 24-bit model id.
//! - Not discoverable: one flags byte followed by length/type fields. A field
//!   header is `0bLLLL_TTTT` (length, type). Battery fields (type 3 = show UI,
//!   type 4 = hide UI) carry three bytes: left, right, case. Each byte is
//!   `0bC_LLLLLLL` where `C` is the charging flag and `L` the level 0..=100;
//!   `0x7F` means unknown.

use crate::state::Battery;

pub const SERVICE_UUID: u16 = 0xFE2C;

const FIELD_BATTERY_SHOW_UI: u8 = 0b0011;
const FIELD_BATTERY_HIDE_UI: u8 = 0b0100;
const LEVEL_UNKNOWN: u8 = 0x7F;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastPairBattery {
    pub left: Battery,
    pub right: Battery,
    pub case: Battery,
    /// The device asks the host to show its battery UI.
    pub show_ui: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastPairAdvert {
    /// Device is in pairing mode and announces its model.
    Discoverable { model_id: u32 },
    /// Device is paired; may carry battery values.
    NotDiscoverable { battery: Option<FastPairBattery> },
}

fn decode_battery(byte: u8) -> Battery {
    let level = byte & 0x7F;
    Battery::new(
        (level != LEVEL_UNKNOWN && level <= 100).then_some(level),
        byte & 0x80 != 0,
    )
}

pub fn parse(data: &[u8]) -> Option<FastPairAdvert> {
    if data.len() == 3 {
        let model_id = u32::from_be_bytes([0, data[0], data[1], data[2]]);
        return Some(FastPairAdvert::Discoverable { model_id });
    }
    let (_flags, mut rest) = data.split_first()?;
    let mut battery = None;

    while let Some((&header, tail)) = rest.split_first() {
        let len = (header >> 4) as usize;
        let kind = header & 0x0F;
        if tail.len() < len {
            break;
        }
        let (field, next) = tail.split_at(len);
        if matches!(kind, FIELD_BATTERY_SHOW_UI | FIELD_BATTERY_HIDE_UI) && len == 3 {
            battery = Some(FastPairBattery {
                left: decode_battery(field[0]),
                right: decode_battery(field[1]),
                case: decode_battery(field[2]),
                show_ui: kind == FIELD_BATTERY_SHOW_UI,
            });
        }
        rest = next;
    }

    Some(FastPairAdvert::NotDiscoverable { battery })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advert::from_hex;

    #[test]
    fn discoverable_model_id() {
        assert_eq!(
            parse(&from_hex("0a 2b 3c").unwrap()),
            Some(FastPairAdvert::Discoverable { model_id: 0x0A2B3C })
        );
    }

    #[test]
    fn battery_after_account_filter_and_salt() {
        // flags, account key filter (len 4, type 0), salt (len 1, type 1),
        // battery show UI (len 3, type 3): left 80 % charging, right 75 %, case unknown.
        let data = from_hex("00 40 11223344 11 aa 33 d0 4b 7f").unwrap();
        let Some(FastPairAdvert::NotDiscoverable { battery: Some(b) }) = parse(&data) else {
            panic!("battery expected");
        };
        assert_eq!(b.left, Battery::new(Some(80), true));
        assert_eq!(b.right, Battery::new(Some(75), false));
        assert_eq!(b.case, Battery::UNKNOWN);
        assert!(b.show_ui);
    }

    #[test]
    fn not_discoverable_without_battery() {
        assert_eq!(
            parse(&from_hex("00 00").unwrap()),
            Some(FastPairAdvert::NotDiscoverable { battery: None })
        );
        assert!(parse(&[]).is_none());
    }

    #[test]
    fn truncated_field_is_ignored() {
        let data = from_hex("00 40 11 22").unwrap();
        assert_eq!(
            parse(&data),
            Some(FastPairAdvert::NotDiscoverable { battery: None })
        );
    }
}
