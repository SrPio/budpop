//! Polls GameSir controllers over HID.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{Error, Owned, Result, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps, HIDP_CAPS,
    HIDP_STATUS_SUCCESS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use crate::gamepad::{GamepadEvent, GamepadTracker};
use crate::protocols::gamesir::{self, GameSirModel, Reading, REPORT_LEN};

/// How often to look for controllers that are off or were just plugged in.
const SEARCH_INTERVAL: Duration = Duration::from_secs(3);
/// How often the battery of a connected controller is refreshed.
const BATTERY_INTERVAL: Duration = Duration::from_secs(20);
/// A controller that is on answers within a few milliseconds.
const REPLY_TIMEOUT: Duration = Duration::from_millis(1000);

/// Watches known controllers from a background thread until dropped.
pub struct GamepadWatcher {
    stop: Arc<AtomicBool>,
}

impl GamepadWatcher {
    pub fn start(tx: Sender<GamepadEvent>) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        thread::Builder::new()
            .name("budpop-gamepads".into())
            .spawn(move || run(&tx, &stopped))?;
        Ok(Self { stop })
    }
}

impl Drop for GamepadWatcher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct Polled {
    model: &'static GameSirModel,
    tracker: GamepadTracker,
    /// Interfaces present at the last poll.
    paths: Vec<String>,
    next_poll: Instant,
}

fn run(tx: &Sender<GamepadEvent>, stop: &AtomicBool) {
    let mut gamepads: Vec<Polled> = gamesir::MODELS
        .iter()
        .map(|model| Polled {
            model,
            tracker: GamepadTracker::new(model),
            paths: Vec::new(),
            next_poll: Instant::now(),
        })
        .collect();

    while !stop.load(Ordering::Relaxed) {
        let present = hid_interfaces();
        for pad in &mut gamepads {
            let paths = matching(&present, pad.model);
            // Plugging or unplugging anything is worth an immediate check.
            if paths == pad.paths && Instant::now() < pad.next_poll {
                continue;
            }
            let reading = paths.iter().find_map(|path| query(path));
            pad.paths = paths;
            if let Some(event) = pad.tracker.on_poll(reading) {
                if tx.send(event).is_err() {
                    return;
                }
            }
            pad.next_poll = Instant::now()
                + if pad.tracker.is_stable() {
                    BATTERY_INTERVAL
                } else {
                    SEARCH_INTERVAL
                };
        }
        thread::sleep(SEARCH_INTERVAL);
    }
}

/// Interfaces of a model, in the order of its product ids. The gamepad
/// interfaces (`&ig_`) are left out: games use them and they never carry the
/// vendor collection.
fn matching(present: &[String], model: &GameSirModel) -> Vec<String> {
    model
        .product_ids
        .iter()
        .flat_map(|pid| {
            let id = format!("vid_{:04x}&pid_{pid:04x}", gamesir::VENDOR_ID);
            present.iter().filter(move |path| {
                let path = path.to_ascii_lowercase();
                path.contains(&id) && !path.contains("&ig_")
            })
        })
        .cloned()
        .collect()
}

/// Paths of every HID interface currently present.
fn hid_interfaces() -> Vec<String> {
    // SAFETY: the buffer passed to the list call has the size it is told.
    unsafe {
        let guid = HidD_GetHidGuid();
        let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        let mut len = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut len, &guid, PCWSTR::null(), flags) != CR_SUCCESS
        {
            return Vec::new();
        }
        let mut buffer = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&guid, PCWSTR::null(), &mut buffer, flags) != CR_SUCCESS {
            return Vec::new();
        }
        buffer
            .split(|c| *c == 0)
            .filter(|path| !path.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}

/// Asks a controller for its battery. `None` when the interface is not the
/// vendor collection, cannot be opened, or the controller is off.
fn query(path: &str) -> Option<Reading> {
    let device = open(path).ok()?;
    if !is_vendor_collection(*device) {
        return None;
    }
    let deadline = Instant::now() + REPLY_TIMEOUT;
    let mut request = gamesir::request();
    transfer(*device, Direction::Write, &mut request, deadline).ok()?;
    // Input state reports share the collection: skip them until the reply.
    let mut report = [0u8; REPORT_LEN];
    while Instant::now() < deadline {
        let len = transfer(*device, Direction::Read, &mut report, deadline).ok()?;
        if let Some(reading) = gamesir::parse(&report[..len]) {
            return Some(reading);
        }
    }
    None
}

fn open(path: &str) -> Result<Owned<HANDLE>> {
    // SAFETY: the path outlives the call and the handle is owned by the result.
    unsafe {
        CreateFileW(
            &HSTRING::from(path),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
        .map(|handle| Owned::new(handle))
    }
}

fn is_vendor_collection(device: HANDLE) -> bool {
    let mut data = PHIDP_PREPARSED_DATA::default();
    let mut caps = HIDP_CAPS::default();
    // SAFETY: the preparsed data is only used, and freed, when it was returned.
    unsafe {
        if !HidD_GetPreparsedData(device, &mut data) {
            return false;
        }
        let status = HidP_GetCaps(data, &mut caps);
        let _ = HidD_FreePreparsedData(data);
        status == HIDP_STATUS_SUCCESS
            && caps.UsagePage == gamesir::USAGE_PAGE
            && caps.InputReportByteLength as usize == REPORT_LEN
            && caps.OutputReportByteLength as usize == REPORT_LEN
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Read,
    Write,
}

/// Reads or writes one report, giving up at the deadline.
fn transfer(
    device: HANDLE,
    direction: Direction,
    buffer: &mut [u8],
    deadline: Instant,
) -> Result<usize> {
    // SAFETY: `buffer`, `overlapped` and the event outlive the operation: it is
    // always waited for, after cancelling it on timeout, before returning.
    unsafe {
        let event = Owned::new(CreateEventW(None, true, false, None)?);
        let mut overlapped = OVERLAPPED {
            hEvent: *event,
            ..Default::default()
        };
        let started = match direction {
            Direction::Read => ReadFile(device, Some(buffer), None, Some(&mut overlapped)),
            Direction::Write => WriteFile(device, Some(buffer), None, Some(&mut overlapped)),
        };
        if let Err(e) = started {
            if e.code() != Error::from(ERROR_IO_PENDING).code() {
                return Err(e);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if WaitForSingleObject(*event, left.as_millis() as u32) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(device, Some(&overlapped));
            }
        }
        let mut transferred = 0;
        GetOverlappedResult(device, &overlapped, &mut transferred, true)?;
        Ok(transferred as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_cable_before_receiver_and_skips_gamepad_interfaces() {
        let present: Vec<String> = [
            r"\\?\HID#VID_3537&PID_1098&MI_02#8&1&0&0000#{x}",
            r"\\?\HID#VID_3537&PID_1098&IG_00#9&1&0&0000#{x}",
            r"\\?\HID#VID_3537&PID_100F&MI_02#8&2&0&0000#{x}",
            r"\\?\HID#VID_046D&PID_C52B&MI_02#8&3&0&0000#{x}",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(
            matching(&present, &gamesir::MODELS[0]),
            [present[2].clone(), present[0].clone()]
        );
    }

    /// Needs a supported controller turned on:
    /// `cargo test -p budpop-bt -- --ignored --nocapture reads_real`
    #[test]
    #[ignore]
    fn reads_real_controller() {
        let present = hid_interfaces();
        let reading = matching(&present, &gamesir::MODELS[0])
            .iter()
            .find_map(|path| query(path));
        println!("{reading:?}");
        assert!(reading.is_some());
    }
}
