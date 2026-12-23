//! Battery query of GameSir controllers, sent over their vendor HID channel.
//!
//! The 2.4 GHz receiver looks like a wired Xbox 360 controller to Windows, so
//! XInput always reports a full, wired pad. The real level is only available
//! on a separate HID collection (usage page `0xFF7A`, 64 byte reports without
//! report ids):
//!
//! - Request: `01 01`, padded with zeros.
//! - Reply: starts with `01`; byte 18 holds the level in percent, or `0xFF`
//!   while charging, when the controller stops measuring it.
//! - Other reports on the same collection (`F4` ...) are input state.
//!
//! A receiver whose controller is off does not answer.
//!
//! Buffers here include the leading report id byte Windows adds (always 0).

pub const VENDOR_ID: u16 = 0x3537;
pub const USAGE_PAGE: u16 = 0xFF7A;
/// Report size, including the report id byte.
pub const REPORT_LEN: usize = 65;

const STATE_REPORT: u8 = 0x01;
const KIND_OFFSET: usize = 1;
const LEVEL_OFFSET: usize = 19;
const LEVEL_CHARGING: u8 = 0xFF;

/// A controller known to answer this query.
#[derive(Debug, PartialEq, Eq)]
pub struct GameSirModel {
    pub id: &'static str,
    pub name: &'static str,
    /// USB product ids: the cable first, then the receiver.
    pub product_ids: &'static [u16],
}

pub const MODELS: &[GameSirModel] = &[GameSirModel {
    id: "gamesir:nova-lite-2",
    name: "GameSir Nova Lite 2",
    product_ids: &[0x100F, 0x1098],
}];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Level(u8),
    /// On the charger; the controller hides its level.
    Charging,
}

pub fn request() -> [u8; REPORT_LEN] {
    let mut report = [0; REPORT_LEN];
    report[KIND_OFFSET] = STATE_REPORT;
    report[KIND_OFFSET + 1] = 0x01;
    report
}

/// Battery carried by an input report, `None` for any other report.
pub fn parse(report: &[u8]) -> Option<Reading> {
    if report.get(KIND_OFFSET) != Some(&STATE_REPORT) {
        return None;
    }
    match *report.get(LEVEL_OFFSET)? {
        LEVEL_CHARGING => Some(Reading::Charging),
        level @ 0..=100 => Some(Reading::Level(level)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advert::from_hex;

    #[test]
    fn reads_level() {
        // Captured from a Nova Lite 2 receiver; GameSir Connect showed 81%.
        let reply = "00 01 e3 d9 84 79 03 01 00 00 00 28 00 00 00 00 00 04 02 51 00 00";
        assert_eq!(parse(&from_hex(reply).unwrap()), Some(Reading::Level(81)));
    }

    #[test]
    fn reads_charging() {
        let reply = "00 01 c1 77 ab 55 03 01 00 00 00 31 00 00 00 00 00 04 02 ff 00 00";
        assert_eq!(parse(&from_hex(reply).unwrap()), Some(Reading::Charging));
    }

    #[test]
    fn ignores_other_reports() {
        let mut input = [0u8; REPORT_LEN];
        input[1] = 0xF4;
        input[LEVEL_OFFSET] = 50;
        assert_eq!(parse(&input), None);
        assert_eq!(parse(&[0, 1, 0]), None);
        assert_eq!(parse(&[]), None);

        let mut invalid = request();
        invalid[LEVEL_OFFSET] = 101;
        assert_eq!(parse(&invalid), None);
    }

    #[test]
    fn request_layout() {
        let r = request();
        assert_eq!(&r[..4], &[0, 1, 1, 0]);
        assert_eq!(r.len(), 65);
    }
}
