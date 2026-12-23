//! Minimal access to HID devices: listing, opening and exchanging reports.

use std::time::Instant;

use windows::core::{Error, Owned, Result, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetFeature, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    HIDP_CAPS, HIDP_STATUS_SUCCESS, PHIDP_PREPARSED_DATA,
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

/// Paths of every HID interface currently present.
pub fn interfaces() -> Vec<String> {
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

/// USB or Bluetooth ids found in an interface path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIds {
    pub vendor: u16,
    pub product: u16,
    pub bluetooth: bool,
}

/// Reads `vid_054c&pid_0ce6` (USB) or `vid&0002054c_pid&0ce6` (Bluetooth,
/// where the vendor id follows the id of the authority that assigned it).
pub fn device_ids(path: &str) -> Option<DeviceIds> {
    let path = path.to_ascii_lowercase();
    let hex = |text: &str| u16::from_str_radix(text, 16).ok();
    if let Some((_, rest)) = path.split_once("vid_") {
        return Some(DeviceIds {
            vendor: hex(rest.get(..4)?)?,
            product: hex(rest.split_once("&pid_")?.1.get(..4)?)?,
            bluetooth: false,
        });
    }
    let (vendor, product) = path.split_once("vid&")?.1.split_once("_pid&")?;
    Some(DeviceIds {
        vendor: hex(vendor.get(vendor.len().checked_sub(4)?..)?)?,
        product: hex(product.get(..4)?)?,
        bluetooth: true,
    })
}

/// An open HID collection. Other programs can keep using it.
pub struct Device(Owned<HANDLE>);

pub fn open(path: &str) -> Result<Device> {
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
        .map(|handle| Device(Owned::new(handle)))
    }
}

impl Device {
    pub fn capabilities(&self) -> Option<HIDP_CAPS> {
        let mut data = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        // SAFETY: the preparsed data is only used, and freed, when returned.
        unsafe {
            if !HidD_GetPreparsedData(*self.0, &mut data) {
                return None;
            }
            let status = HidP_GetCaps(data, &mut caps);
            let _ = HidD_FreePreparsedData(data);
            (status == HIDP_STATUS_SUCCESS).then_some(caps)
        }
    }

    /// Reads one input report, giving up at the deadline.
    pub fn read(&self, buffer: &mut [u8], deadline: Instant) -> Result<usize> {
        transfer(*self.0, Direction::Read, buffer, deadline)
    }

    pub fn write(&self, report: &mut [u8], deadline: Instant) -> Result<usize> {
        transfer(*self.0, Direction::Write, report, deadline)
    }

    /// Reads a feature report into `buffer`, which must be as long as the
    /// longest feature report of the device.
    pub fn feature(&self, report_id: u8, buffer: &mut [u8]) -> bool {
        buffer[0] = report_id;
        // SAFETY: the buffer has the length it is told.
        unsafe { HidD_GetFeature(*self.0, buffer.as_mut_ptr().cast(), buffer.len() as u32) }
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
    fn reads_ids_from_paths() {
        let ids = |vendor, product, bluetooth| {
            Some(DeviceIds {
                vendor,
                product,
                bluetooth,
            })
        };
        assert_eq!(
            device_ids(r"\\?\HID#VID_054C&PID_0CE6&MI_03#8&1&0&0000#{x}"),
            ids(0x054C, 0x0CE6, false)
        );
        // Classic Bluetooth and Bluetooth LE.
        assert_eq!(
            device_ids(
                r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#8&1&0&0000#{x}"
            ),
            ids(0x054C, 0x0CE6, true)
        );
        assert_eq!(
            device_ids(
                r"\\?\hid#{00001812-0000-1000-8000-00805f9b34fb}_dev_vid&02045e_pid&0b13_rev&0517_0123456789ab&ig_00#9&1&0&0000#{x}"
            ),
            ids(0x045E, 0x0B13, true)
        );
        assert_eq!(device_ids(r"\\?\hid#intc816&col01#3&1&0&0000#{x}"), None);
        assert_eq!(device_ids("vid&1_pid&2"), None);
    }
}
