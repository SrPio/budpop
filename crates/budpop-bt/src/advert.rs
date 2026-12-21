use serde::{Deserialize, Serialize};

/// A Bluetooth LE advertisement reduced to the fields BudPop cares about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawAdvertisement {
    /// Advertiser address. Most headsets use a rotating random address.
    pub address: u64,
    pub rssi: i16,
    pub local_name: String,
    /// Manufacturer specific data, keyed by Bluetooth SIG company id.
    /// The payload excludes the two company id bytes.
    pub manufacturer_data: Vec<(u16, Vec<u8>)>,
    /// Service data for 16-bit UUIDs. The payload excludes the UUID bytes.
    pub service_data: Vec<(u16, Vec<u8>)>,
    pub timestamp_ms: u64,
}

impl RawAdvertisement {
    pub fn manufacturer(&self, company_id: u16) -> Option<&[u8]> {
        self.manufacturer_data
            .iter()
            .find(|(id, _)| *id == company_id)
            .map(|(_, data)| data.as_slice())
    }

    pub fn service(&self, uuid16: u16) -> Option<&[u8]> {
        self.service_data
            .iter()
            .find(|(id, _)| *id == uuid16)
            .map(|(_, data)| data.as_slice())
    }
}

/// Lowercase hex encoding without separators.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Parses hex text, ignoring whitespace, `:` and `-` separators.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = text
        .bytes()
        .filter(|c| !matches!(c, b' ' | b':' | b'-' | b'\n' | b'\r' | b'\t'))
        .collect();
    if !clean.len().is_multiple_of(2) {
        return None;
    }
    clean
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let bytes = vec![0x07, 0x19, 0x01, 0xff];
        assert_eq!(to_hex(&bytes), "071901ff");
        assert_eq!(from_hex("07 19:01-FF").unwrap(), bytes);
        assert!(from_hex("abc").is_none());
        assert!(from_hex("zz").is_none());
    }
}
