use std::sync::mpsc::Sender;

use windows::core::Result;
use windows::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementWatcher,
    BluetoothLEAdvertisementWatcherStatus, BluetoothLEScanningMode,
};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, IBuffer};

use crate::advert::RawAdvertisement;
use crate::now_ms;

/// AD type for "Service Data - 16-bit UUID".
const AD_SERVICE_DATA_16: u8 = 0x16;

/// Streams every received BLE advertisement into a channel while alive.
pub struct AdvertisementWatcher {
    inner: BluetoothLEAdvertisementWatcher,
    token: i64,
}

impl AdvertisementWatcher {
    pub fn start(tx: Sender<RawAdvertisement>) -> Result<Self> {
        let inner = BluetoothLEAdvertisementWatcher::new()?;
        // Active scanning also returns scan responses, which carry device names.
        inner.SetScanningMode(BluetoothLEScanningMode::Active)?;
        let token = inner.Received(&TypedEventHandler::new(
            move |_, args: windows::core::Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
                if let Ok(args) = args.ok() {
                    if let Ok(adv) = convert(args) {
                        // The receiver may be gone during shutdown; nothing to do then.
                        let _ = tx.send(adv);
                    }
                }
                Ok(())
            },
        ))?;
        inner.Start()?;
        Ok(Self { inner, token })
    }

    /// False when the radio is off or the watcher was aborted by the system.
    pub fn is_running(&self) -> bool {
        matches!(
            self.inner.Status(),
            Ok(BluetoothLEAdvertisementWatcherStatus::Started
                | BluetoothLEAdvertisementWatcherStatus::Created)
        )
    }
}

impl Drop for AdvertisementWatcher {
    fn drop(&mut self) {
        let _ = self.inner.Stop();
        let _ = self.inner.RemoveReceived(self.token);
    }
}

fn read_buffer(buffer: &IBuffer) -> Result<Vec<u8>> {
    let len = buffer.Length()? as usize;
    let mut bytes = vec![0u8; len];
    if len > 0 {
        DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    }
    Ok(bytes)
}

fn convert(args: &BluetoothLEAdvertisementReceivedEventArgs) -> Result<RawAdvertisement> {
    let advertisement = args.Advertisement()?;

    let mut manufacturer_data = Vec::new();
    for entry in advertisement.ManufacturerData()? {
        manufacturer_data.push((entry.CompanyId()?, read_buffer(&entry.Data()?)?));
    }

    let mut service_data = Vec::new();
    for section in advertisement.DataSections()? {
        if section.DataType()? != AD_SERVICE_DATA_16 {
            continue;
        }
        let data = read_buffer(&section.Data()?)?;
        if data.len() >= 2 {
            service_data.push((u16::from_le_bytes([data[0], data[1]]), data[2..].to_vec()));
        }
    }

    Ok(RawAdvertisement {
        address: args.BluetoothAddress()?,
        rssi: args.RawSignalStrengthInDBm()?,
        local_name: advertisement
            .LocalName()
            .map(|n| n.to_string())
            .unwrap_or_default(),
        manufacturer_data,
        service_data,
        timestamp_ms: now_ms(),
    })
}
