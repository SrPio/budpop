use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use windows::core::IInspectable;
use windows::core::{Ref, Result, HSTRING};
use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice, BluetoothMajorClass};
use windows::Devices::Enumeration::{
    DeviceInformation, DeviceInformationKind, DeviceInformationUpdate,
    DeviceWatcher as WinDeviceWatcher,
};
use windows::Foundation::TypedEventHandler;
use windows_collections::IMapView;

use super::props::{get_bool, get_guid, get_u16, keys};
use crate::tracker::ConnectedDevice;

/// Association endpoint protocol id of classic Bluetooth (BR/EDR) devices.
const BLUETOOTH_PROTOCOL_ID: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
const KEY_IS_CONNECTED: &str = "System.Devices.Aep.IsConnected";
const KEY_CONTAINER_ID: &str = "System.Devices.Aep.ContainerId";
const KEY_DEVICE_CONTAINER_ID: &str = "System.Devices.ContainerId";
const KEY_VENDOR_ID: &str = "System.DeviceInterface.Bluetooth.VendorId";
const KEY_PRODUCT_ID: &str = "System.DeviceInterface.Bluetooth.ProductId";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    /// A paired device connected. `initial` is true for devices that were
    /// already connected when the watcher started.
    Connected {
        id: String,
        initial: bool,
    },
    Disconnected {
        id: String,
    },
    /// Initial enumeration finished.
    Ready,
}

/// Details of a connected device, resolved off the event thread.
#[derive(Debug, Clone)]
pub struct ResolvedDevice {
    pub device: ConnectedDevice,
    /// PnP container shared by all device nodes of the headset, "{GUID}".
    pub container_id: Option<String>,
    pub is_audio: bool,
}

/// Watches paired classic Bluetooth devices and reports connection changes.
pub struct DeviceWatcher {
    inner: WinDeviceWatcher,
    tokens: [i64; 4],
}

type ConnectionMap = Arc<Mutex<HashMap<String, bool>>>;

impl DeviceWatcher {
    pub fn start(tx: Sender<DeviceEvent>) -> Result<Self> {
        let aqs = format!(
            "System.Devices.Aep.ProtocolId:=\"{BLUETOOTH_PROTOCOL_ID}\" AND \
             System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True"
        );
        let inner = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(
            &HSTRING::from(aqs),
            &keys(&[KEY_IS_CONNECTED]),
            DeviceInformationKind::AssociationEndpoint,
        )?;

        let known: ConnectionMap = Arc::default();
        let ready = Arc::new(Mutex::new(false));

        let added = {
            let (tx, known, ready) = (tx.clone(), known.clone(), ready.clone());
            inner.Added(&TypedEventHandler::new(
                move |_, info: Ref<DeviceInformation>| {
                    let info = info.ok()?;
                    let id = info.Id()?.to_string();
                    let connected =
                        get_bool(&info.Properties()?, KEY_IS_CONNECTED).unwrap_or(false);
                    known.lock().unwrap().insert(id.clone(), connected);
                    if connected {
                        let initial = !*ready.lock().unwrap();
                        let _ = tx.send(DeviceEvent::Connected { id, initial });
                    }
                    Ok(())
                },
            ))?
        };

        let updated = {
            let (tx, known) = (tx.clone(), known.clone());
            inner.Updated(&TypedEventHandler::new(
                move |_, update: Ref<DeviceInformationUpdate>| {
                    let update = update.ok()?;
                    let Some(connected) = get_bool(&update.Properties()?, KEY_IS_CONNECTED) else {
                        return Ok(());
                    };
                    let id = update.Id()?.to_string();
                    let previous = known.lock().unwrap().insert(id.clone(), connected);
                    if connected && previous != Some(true) {
                        let _ = tx.send(DeviceEvent::Connected { id, initial: false });
                    } else if !connected && previous == Some(true) {
                        let _ = tx.send(DeviceEvent::Disconnected { id });
                    }
                    Ok(())
                },
            ))?
        };

        let removed = {
            let (tx, known) = (tx.clone(), known.clone());
            inner.Removed(&TypedEventHandler::new(
                move |_, update: Ref<DeviceInformationUpdate>| {
                    let id = update.ok()?.Id()?.to_string();
                    if known.lock().unwrap().remove(&id) == Some(true) {
                        let _ = tx.send(DeviceEvent::Disconnected { id });
                    }
                    Ok(())
                },
            ))?
        };

        let completed = {
            let ready = ready.clone();
            inner.EnumerationCompleted(&TypedEventHandler::new(
                move |_, _: Ref<IInspectable>| {
                    *ready.lock().unwrap() = true;
                    let _ = tx.send(DeviceEvent::Ready);
                    Ok(())
                },
            ))?
        };

        inner.Start()?;
        Ok(Self {
            inner,
            tokens: [added, updated, removed, completed],
        })
    }
}

impl Drop for DeviceWatcher {
    fn drop(&mut self) {
        let _ = self.inner.Stop();
        let [added, updated, removed, completed] = self.tokens;
        let _ = self.inner.RemoveAdded(added);
        let _ = self.inner.RemoveUpdated(updated);
        let _ = self.inner.RemoveRemoved(removed);
        let _ = self.inner.RemoveEnumerationCompleted(completed);
    }
}

/// Collects name, class, container and vendor/product ids of a device.
/// Blocking: call it from a worker thread.
pub fn resolve_device(id: &str) -> Result<ResolvedDevice> {
    let device = BluetoothDevice::FromIdAsync(&HSTRING::from(id))?.join()?;
    let name = device.Name()?.to_string();
    let is_audio = device
        .ClassOfDevice()
        .and_then(|c| c.MajorClass())
        .map(|major| major == BluetoothMajorClass::AudioVideo)
        .unwrap_or(false);

    let container_id = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
        &HSTRING::from(id),
        &keys(&[KEY_CONTAINER_ID]),
        DeviceInformationKind::AssociationEndpoint,
    )
    .and_then(|op| op.join())
    .and_then(|info| info.Properties())
    .ok()
    .and_then(|props| get_guid(&props, KEY_CONTAINER_ID))
    .map(|guid| format!("{{{guid:?}}}"));

    let (vendor_id, product_id) = container_id
        .as_deref()
        .map(vendor_and_product)
        .unwrap_or_default();

    Ok(ResolvedDevice {
        device: ConnectedDevice {
            id: id.to_string(),
            name,
            vendor_id,
            product_id,
        },
        container_id,
        is_audio,
    })
}

/// Whether a paired Bluetooth device, classic or LE, is connected. Its device
/// nodes are no proof: those of LE devices stay present while it is off.
/// Blocking.
pub(super) fn is_connected(container_id: &str) -> bool {
    // Only the selectors built by Windows avoid a 30 second inquiry.
    [
        BluetoothLEDevice::GetDeviceSelectorFromPairingState(true),
        BluetoothDevice::GetDeviceSelectorFromPairingState(true),
    ]
    .into_iter()
    .flatten()
    .any(|aqs| {
        DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &aqs,
            &keys(&[KEY_IS_CONNECTED, KEY_CONTAINER_ID]),
            DeviceInformationKind::AssociationEndpoint,
        )
        .and_then(|op| op.join())
        .is_ok_and(|devices| {
            devices
                .into_iter()
                .filter_map(|info| info.Properties().ok())
                .any(|props| {
                    get_bool(&props, KEY_IS_CONNECTED) == Some(true)
                        && get_guid(&props, KEY_CONTAINER_ID)
                            .is_some_and(|guid| format!("{{{guid:?}}}") == container_id)
                })
        })
    })
}

/// Property bags of every device node, of the given kind, in a PnP container.
pub(super) fn container_nodes(
    container_id: &str,
    kind: DeviceInformationKind,
    properties: &[&str],
) -> Vec<IMapView<HSTRING, IInspectable>> {
    let aqs = format!("{KEY_DEVICE_CONTAINER_ID}:=\"{container_id}\"");
    let Ok(collection) = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
        &HSTRING::from(aqs),
        &keys(properties),
        kind,
    )
    .and_then(|op| op.join()) else {
        return Vec::new();
    };
    collection
        .into_iter()
        .filter_map(|info| info.Properties().ok())
        .collect()
}

fn vendor_and_product(container_id: &str) -> (Option<u16>, Option<u16>) {
    container_nodes(
        container_id,
        DeviceInformationKind::DeviceInterface,
        &[KEY_VENDOR_ID, KEY_PRODUCT_ID],
    )
    .iter()
    .find_map(|props| {
        let vendor = get_u16(props, KEY_VENDOR_ID)?;
        Some((Some(vendor), get_u16(props, KEY_PRODUCT_ID)))
    })
    .unwrap_or_default()
}
