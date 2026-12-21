//! Apple "proximity pairing" advertisements.
//!
//! AirPods and Beats broadcast their status in manufacturer data with the
//! Apple company id. Layout of the payload (company id stripped):
//!
//! | byte | meaning                                                    |
//! |------|------------------------------------------------------------|
//! | 0    | message type, `0x07` for proximity pairing                 |
//! | 1    | length of the remaining bytes                              |
//! | 2    | prefix (usually `0x01`)                                    |
//! | 3-4  | model id, little endian (e.g. `0x2014` AirPods Pro 2)      |
//! | 5    | status flags                                               |
//! | 6    | bud battery nibbles (primary / secondary)                  |
//! | 7    | high nibble: charging flags, low nibble: case battery      |
//! | 8    | lid state                                                  |
//! | 9    | color                                                      |
//! | 10.. | encrypted payload (ignored)                                |
//!
//! Battery nibbles are 0..=10 (x10 %), `0xF` means unknown/not present.

use crate::state::{Battery, Brand, ShapeFamily};

pub const COMPANY_ID: u16 = 0x004C;
const MESSAGE_PROXIMITY_PAIRING: u8 = 0x07;
const MIN_PAYLOAD_LEN: usize = 10;

const STATUS_PRIMARY_IN_EAR: u8 = 0x02;
const STATUS_SECONDARY_IN_EAR: u8 = 0x08;
const STATUS_PRIMARY_IS_LEFT: u8 = 0x20;

const CHARGING_PRIMARY: u8 = 0x01;
const CHARGING_SECONDARY: u8 = 0x02;
const CHARGING_CASE: u8 = 0x04;

const LID_CLOSED: u8 = 0x08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppleModel {
    pub id: u16,
    pub name: &'static str,
    pub brand: Brand,
    pub family: ShapeFamily,
    /// Whether the model ships with a charging case.
    pub has_case: bool,
}

const fn model(id: u16, name: &'static str, brand: Brand, family: ShapeFamily) -> AppleModel {
    AppleModel {
        id,
        name,
        brand,
        family,
        has_case: !matches!(family, ShapeFamily::Headphones),
    }
}

use Brand::{Apple, Beats};
use ShapeFamily::{Bean, Headphones, Stem};

pub const MODELS: &[AppleModel] = &[
    model(0x2002, "AirPods", Apple, Stem),
    model(0x200F, "AirPods (2nd gen)", Apple, Stem),
    model(0x2013, "AirPods (3rd gen)", Apple, Stem),
    model(0x2019, "AirPods 4", Apple, Stem),
    model(0x201B, "AirPods 4 (ANC)", Apple, Stem),
    model(0x200E, "AirPods Pro", Apple, Stem),
    model(0x2014, "AirPods Pro 2", Apple, Stem),
    model(0x2024, "AirPods Pro 2 (USB-C)", Apple, Stem),
    model(0x2027, "AirPods Pro 3", Apple, Stem),
    model(0x200A, "AirPods Max", Apple, Headphones),
    model(0x201F, "AirPods Max (USB-C)", Apple, Headphones),
    model(0x200B, "Powerbeats Pro", Beats, Bean),
    model(0x201D, "Powerbeats Pro 2", Beats, Bean),
    model(0x2012, "Beats Fit Pro", Beats, Bean),
    model(0x2011, "Beats Studio Buds", Beats, Bean),
    model(0x2016, "Beats Studio Buds+", Beats, Bean),
    model(0x2026, "Beats Solo Buds", Beats, Bean),
];

pub fn model_by_id(id: u16) -> Option<&'static AppleModel> {
    MODELS.iter().find(|m| m.id == id)
}

/// Decoded proximity pairing status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProximityStatus {
    pub model_id: u16,
    pub left: Battery,
    pub right: Battery,
    pub case: Battery,
    pub left_in_ear: bool,
    pub right_in_ear: bool,
    pub lid_open: bool,
    /// True when the advertisement was sent by the left bud.
    pub primary_is_left: bool,
}

impl ProximityStatus {
    pub fn model(&self) -> Option<&'static AppleModel> {
        model_by_id(self.model_id)
    }
}

fn nibble_level(nibble: u8) -> Option<u8> {
    (nibble <= 10).then_some(nibble * 10)
}

/// Parses the manufacturer data payload of an Apple advertisement.
pub fn parse(data: &[u8]) -> Option<ProximityStatus> {
    if data.len() < MIN_PAYLOAD_LEN || data[0] != MESSAGE_PROXIMITY_PAIRING {
        return None;
    }
    let declared = data[1] as usize;
    if declared + 2 > data.len() || declared + 2 < MIN_PAYLOAD_LEN {
        return None;
    }

    let model_id = u16::from_le_bytes([data[3], data[4]]);
    let status = data[5];
    let pods = data[6];
    let flags = data[7] >> 4;
    let case_nibble = data[7] & 0x0F;
    let lid = data[8];

    let primary_is_left = status & STATUS_PRIMARY_IS_LEFT != 0;
    let (primary_nibble, secondary_nibble) = (pods & 0x0F, pods >> 4);

    let primary = Battery::new(nibble_level(primary_nibble), flags & CHARGING_PRIMARY != 0);
    let secondary = Battery::new(
        nibble_level(secondary_nibble),
        flags & CHARGING_SECONDARY != 0,
    );
    let primary_in_ear = status & STATUS_PRIMARY_IN_EAR != 0;
    let secondary_in_ear = status & STATUS_SECONDARY_IN_EAR != 0;

    let (left, right, left_in_ear, right_in_ear) = if primary_is_left {
        (primary, secondary, primary_in_ear, secondary_in_ear)
    } else {
        (secondary, primary, secondary_in_ear, primary_in_ear)
    };

    let has_case = model_by_id(model_id).is_none_or(|m| m.has_case);
    let case = if has_case {
        Battery::new(nibble_level(case_nibble), flags & CHARGING_CASE != 0)
    } else {
        Battery::UNKNOWN
    };

    Some(ProximityStatus {
        model_id,
        left,
        right,
        case,
        left_in_ear,
        right_in_ear,
        lid_open: has_case && lid & LID_CLOSED == 0,
        primary_is_left,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advert::from_hex;

    fn payload(head: &str) -> Vec<u8> {
        // Pad with a zeroed encrypted section, as real advertisements carry 17 bytes there
        // (declared length 0x19 + 2 header bytes = 27 bytes in total).
        let mut bytes = from_hex(head).unwrap();
        bytes.extend(std::iter::repeat(0).take(17));
        bytes
    }

    #[test]
    fn parses_airpods_pro_2_left_primary() {
        // status 0x2B: left is primary, both buds in ear.
        // pods 0x97: primary(left)=7, secondary(right)=9.
        // byte 7 0x25: secondary charging, case 50 %.
        let data = payload("07 19 01 14 20 2b 97 25 00 00");
        let status = parse(&data).unwrap();
        assert_eq!(status.model_id, 0x2014);
        assert_eq!(status.model().unwrap().name, "AirPods Pro 2");
        assert_eq!(status.left, Battery::new(Some(70), false));
        assert_eq!(status.right, Battery::new(Some(90), true));
        assert_eq!(status.case, Battery::new(Some(50), false));
        assert!(status.left_in_ear && status.right_in_ear);
        assert!(status.lid_open);
        assert!(status.primary_is_left);
    }

    #[test]
    fn parses_right_primary_with_unknown_case() {
        // status 0x03: right is primary and in ear.
        // pods 0xA4: primary(right)=4 -> 40 %, secondary(left)=10 -> 100 %.
        // byte 7 0x5F: primary + case charging flags, case unknown.
        let data = payload("07 19 01 0f 20 03 a4 5f 08 00");
        let status = parse(&data).unwrap();
        assert_eq!(status.model().unwrap().name, "AirPods (2nd gen)");
        assert_eq!(status.right, Battery::new(Some(40), true));
        assert_eq!(status.left, Battery::new(Some(100), false));
        assert_eq!(status.case.level, None);
        assert!(status.right_in_ear);
        assert!(!status.left_in_ear);
        assert!(!status.lid_open);
    }

    #[test]
    fn headphones_have_no_case() {
        let data = payload("07 19 01 0a 20 20 ff 08 00 00");
        let status = parse(&data).unwrap();
        assert_eq!(status.case, Battery::UNKNOWN);
        assert!(!status.lid_open);
    }

    #[test]
    fn rejects_other_messages() {
        assert!(parse(&payload("10 05 01 14 20 2b 97 25 00 00")).is_none());
        assert!(parse(&[0x07, 0x19, 0x01]).is_none());
        // Declared length larger than the payload.
        assert!(parse(&from_hex("07 30 01 14 20 2b 97 25 00 00").unwrap()).is_none());
    }

    #[test]
    fn unknown_model_still_parses() {
        let status = parse(&payload("07 19 01 99 99 20 55 05 00 00")).unwrap();
        assert!(status.model().is_none());
        assert_eq!(status.left.level, Some(50));
    }
}
