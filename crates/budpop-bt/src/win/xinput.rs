//! Battery of the controllers known to XInput.

use windows::core::w;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::UI::Input::XboxController::{
    XInputGetBatteryInformation, BATTERY_DEVTYPE_GAMEPAD, XINPUT_BATTERY_INFORMATION,
    XINPUT_CAPABILITIES,
};

use crate::gamepad::Reading;
use crate::protocols::xbox;

pub const SLOTS: u32 = 4;

/// Battery of the controller in a slot, `None` when the slot is empty or the
/// controller does not report a real battery.
pub fn battery(slot: u32) -> Option<Reading> {
    let mut info = XINPUT_BATTERY_INFORMATION::default();
    // SAFETY: `info` is valid for writes during the call.
    let status = unsafe { XInputGetBatteryInformation(slot, BATTERY_DEVTYPE_GAMEPAD, &mut info) };
    if status != 0 {
        return None;
    }
    xbox::xinput_battery(info.BatteryType.0, info.BatteryLevel.0)
}

/// Vendor and product id of the controller in a slot.
///
/// Uses `XInputGetCapabilitiesEx`, which Windows exports without a name since
/// Windows 8. SDL relies on it too.
pub fn ids(slot: u32) -> Option<(u16, u16)> {
    #[repr(C)]
    #[derive(Default)]
    struct CapabilitiesEx {
        capabilities: XINPUT_CAPABILITIES,
        vendor_id: u16,
        product_id: u16,
        version: u16,
        reserved1: u16,
        reserved2: u32,
    }
    type GetCapabilitiesEx = unsafe extern "system" fn(u32, u32, u32, *mut CapabilitiesEx) -> u32;
    const ORDINAL: usize = 108;

    let mut caps = CapabilitiesEx::default();
    // SAFETY: the function has had this signature in every xinput1_4.dll, and
    // the library stays loaded because the crate links to it.
    let status = unsafe {
        let library =
            LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let function = GetProcAddress(library, windows::core::PCSTR(ORDINAL as *const u8))?;
        let function: GetCapabilitiesEx = std::mem::transmute(function);
        function(1, slot, 0, &mut caps)
    };
    (status == 0).then_some((caps.vendor_id, caps.product_id))
}
