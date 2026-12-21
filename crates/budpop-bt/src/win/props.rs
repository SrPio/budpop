//! Helpers to read typed values out of WinRT property bags.

use windows::core::{IInspectable, Interface, GUID, HSTRING};
use windows::Foundation::IReference;
use windows_collections::{IIterable, IMapView};

pub fn keys(names: &[&str]) -> IIterable<HSTRING> {
    IIterable::from(names.iter().map(|n| HSTRING::from(*n)).collect::<Vec<_>>())
}

fn lookup(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<IInspectable> {
    let key = HSTRING::from(key);
    if !map.HasKey(&key).ok()? {
        return None;
    }
    map.Lookup(&key).ok()
}

pub fn get_bool(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<bool> {
    lookup(map, key)?
        .cast::<IReference<bool>>()
        .ok()?
        .Value()
        .ok()
}

pub fn get_guid(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<GUID> {
    lookup(map, key)?
        .cast::<IReference<GUID>>()
        .ok()?
        .Value()
        .ok()
}

pub fn get_u8(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<u8> {
    lookup(map, key)?
        .cast::<IReference<u8>>()
        .ok()?
        .Value()
        .ok()
}

pub fn get_u16(map: &IMapView<HSTRING, IInspectable>, key: &str) -> Option<u16> {
    lookup(map, key)?
        .cast::<IReference<u16>>()
        .ok()?
        .Value()
        .ok()
}
