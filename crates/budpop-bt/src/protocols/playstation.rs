//! Battery field of the input reports of PlayStation controllers.
//!
//! Over USB they send the full report (`0x01`, 64 bytes). Over Bluetooth they
//! start with a short `0x01` report without battery, and only send the full one
//! (`0x31` DualSense, `0x11` DualShock 4) once a program reads their
//! calibration. That lasts until the controller is turned off and breaks
//! DirectInput in other programs, so BudPop only asks for it when told to.
//!
//! Layouts follow `drivers/hid/hid-playstation.c` in the Linux kernel. Offsets
//! here include the report id byte.

use crate::gamepad::Reading;

pub const VENDOR_ID: u16 = 0x054C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    DualShock4,
    DualSense,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PlayStationModel {
    pub product_id: u16,
    pub name: &'static str,
    pub generation: Generation,
}

pub const MODELS: &[PlayStationModel] = &[
    PlayStationModel {
        product_id: 0x05C4,
        name: "DualShock 4",
        generation: Generation::DualShock4,
    },
    PlayStationModel {
        product_id: 0x09CC,
        name: "DualShock 4",
        generation: Generation::DualShock4,
    },
    // Sony's USB wireless adaptor.
    PlayStationModel {
        product_id: 0x0BA0,
        name: "DualShock 4",
        generation: Generation::DualShock4,
    },
    PlayStationModel {
        product_id: 0x0CE6,
        name: "DualSense",
        generation: Generation::DualSense,
    },
    PlayStationModel {
        product_id: 0x0DF2,
        name: "DualSense Edge",
        generation: Generation::DualSense,
    },
];

pub fn model(product_id: u16) -> Option<&'static PlayStationModel> {
    MODELS.iter().find(|m| m.product_id == product_id)
}

impl Generation {
    /// Feature report whose reading enables full reports over Bluetooth.
    pub fn calibration_report(self) -> u8 {
        match self {
            Generation::DualShock4 => 0x02,
            Generation::DualSense => 0x05,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Battery(Reading),
    /// Short Bluetooth report, without battery.
    Minimal,
    /// The wireless adaptor is plugged in but its controller is off.
    ControllerOff,
}

const USB_REPORT: u8 = 0x01;
const USB_REPORT_LEN: usize = 64;

/// Parses an input report. `None` for reports of an unknown kind.
pub fn parse(generation: Generation, report: &[u8], bluetooth: bool) -> Option<Report> {
    // Position of the fields shared by the USB and Bluetooth reports.
    let common = match (generation, *report.first()?) {
        (_, USB_REPORT) if bluetooth => return Some(Report::Minimal),
        (_, USB_REPORT) if report.len() >= USB_REPORT_LEN => 1,
        (Generation::DualSense, 0x31) if bluetooth => 2,
        (Generation::DualShock4, 0x11) if bluetooth => 3,
        _ => return None,
    };
    let fields = &report[common..];
    match generation {
        Generation::DualSense => {
            let (motion, status) = (fields.get(15..27)?, *fields.get(52)?);
            Some(Report::Battery(if is_virtual(motion) {
                Reading::UNKNOWN
            } else {
                dualsense_battery(status)
            }))
        }
        Generation::DualShock4 => {
            let (motion, status) = (fields.get(12..24)?, fields.get(29..31)?);
            const ADAPTOR_WITHOUT_CONTROLLER: u8 = 1 << 2;
            if common == 1 && status[1] & ADAPTOR_WITHOUT_CONTROLLER != 0 {
                return Some(Report::ControllerOff);
            }
            Some(Report::Battery(if is_virtual(motion) {
                Reading::UNKNOWN
            } else {
                dualshock4_battery(status[0])
            }))
        }
    }
}

/// Emulated controllers usually leave the motion sensors, and the battery, at
/// zero. Real sensors always measure gravity.
fn is_virtual(motion: &[u8]) -> bool {
    motion.iter().all(|b| *b == 0)
}

/// The level comes in steps of 10%; use the middle of each step.
fn percent(step: u8) -> u8 {
    (step * 10 + 5).min(100)
}

fn dualsense_battery(status: u8) -> Reading {
    let step = status & 0x0F;
    match status >> 4 {
        0x0 => Reading::level(percent(step)),
        0x1 => Reading::charging(Some(percent(step))),
        0x2 => Reading::charging(Some(100)),
        // Voltage, temperature or charging errors.
        _ => Reading::UNKNOWN,
    }
}

fn dualshock4_battery(status: u8) -> Reading {
    const CABLE: u8 = 1 << 4;
    let step = status & 0x0F;
    match (status & CABLE != 0, step) {
        (false, 0..=9) => Reading::level(percent(step)),
        (false, _) => Reading::level(100),
        (true, 0..=9) => Reading::charging(Some(percent(step))),
        (true, 10 | 11) => Reading::charging(Some(100)),
        (true, _) => Reading::UNKNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Generation::*;

    /// Report with some gravity on the accelerometer.
    fn report(id: u8, len: usize, motion_at: usize, status_at: usize, status: u8) -> Vec<u8> {
        let mut r = vec![0; len];
        r[0] = id;
        r[motion_at] = 0x20;
        r[status_at] = status;
        r
    }

    #[test]
    fn dualsense_usb_and_bluetooth() {
        let usb = report(0x01, 64, 24, 53, 0x07);
        assert_eq!(
            parse(DualSense, &usb, false),
            Some(Report::Battery(Reading::level(75)))
        );
        let bt = report(0x31, 78, 25, 54, 0x13);
        assert_eq!(
            parse(DualSense, &bt, true),
            Some(Report::Battery(Reading::charging(Some(35))))
        );
    }

    #[test]
    fn dualshock4_usb_and_bluetooth() {
        let usb = report(0x01, 64, 20, 30, 0x1B);
        assert_eq!(
            parse(DualShock4, &usb, false),
            Some(Report::Battery(Reading::charging(Some(100))))
        );
        // Windows pads Bluetooth reports to the longest one.
        let bt = report(0x11, 547, 22, 32, 0x04);
        assert_eq!(
            parse(DualShock4, &bt, true),
            Some(Report::Battery(Reading::level(45)))
        );
    }

    #[test]
    fn levels() {
        assert_eq!(dualsense_battery(0x0A), Reading::level(100));
        assert_eq!(dualsense_battery(0x00), Reading::level(5));
        assert_eq!(dualsense_battery(0x2A), Reading::charging(Some(100)));
        assert_eq!(dualsense_battery(0xB3), Reading::UNKNOWN);
        assert_eq!(dualshock4_battery(0x0B), Reading::level(100));
        assert_eq!(dualshock4_battery(0x1E), Reading::UNKNOWN);
    }

    #[test]
    fn minimal_bluetooth_report_has_no_battery() {
        let mut minimal = vec![0; 78];
        minimal[0] = 0x01;
        assert_eq!(parse(DualSense, &minimal, true), Some(Report::Minimal));
        assert_eq!(
            parse(DualShock4, &minimal[..10], true),
            Some(Report::Minimal)
        );
    }

    #[test]
    fn adaptor_without_controller() {
        let mut usb = report(0x01, 64, 20, 30, 0x08);
        usb[31] = 0x04;
        assert_eq!(parse(DualShock4, &usb, false), Some(Report::ControllerOff));
    }

    #[test]
    fn virtual_controllers_have_no_battery() {
        let mut usb = vec![0; 64];
        usb[0] = 0x01;
        assert_eq!(
            parse(DualShock4, &usb, false),
            Some(Report::Battery(Reading::UNKNOWN))
        );
    }

    #[test]
    fn rejects_short_and_unknown_reports() {
        assert_eq!(parse(DualSense, &[], false), None);
        assert_eq!(parse(DualSense, &[0x01; 20], false), None);
        assert_eq!(parse(DualSense, &[0x31; 40], true), None);
        assert_eq!(parse(DualSense, &[0x02; 64], false), None);
    }
}
