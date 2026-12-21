//! Resolves brand, model and shape of a paired headset from what Windows
//! knows about it (name and Bluetooth vendor/product ids).

use crate::protocols::{apple, xiaomi};
use crate::state::{Brand, ShapeFamily};

/// Bluetooth SIG company id assigned to Apple; also used as vendor id.
const APPLE_VENDOR_ID: u16 = apple::COMPANY_ID;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub brand: Brand,
    pub model: String,
    pub family: ShapeFamily,
    /// Apple model id when known, used to match proximity advertisements.
    pub apple_model_id: Option<u16>,
}

pub fn identify(name: &str, vendor_id: Option<u16>, product_id: Option<u16>) -> Identity {
    if vendor_id == Some(APPLE_VENDOR_ID) {
        if let Some(m) = product_id.and_then(apple::model_by_id) {
            return from_apple_model(m);
        }
    }

    let lower = name.to_lowercase();
    if lower.contains("airpods max") {
        return generic(Brand::Apple, "AirPods Max", ShapeFamily::Headphones);
    }
    if lower.contains("airpods") || vendor_id == Some(APPLE_VENDOR_ID) {
        return generic(Brand::Apple, "AirPods", ShapeFamily::Stem);
    }
    if lower.contains("beats") {
        return generic(Brand::Beats, "Beats", ShapeFamily::Bean);
    }
    if xiaomi::is_xiaomi_name(name) {
        return generic(Brand::Xiaomi, name.trim(), ShapeFamily::Bean);
    }
    generic(Brand::Other, name.trim(), ShapeFamily::Bean)
}

pub fn from_apple_model(m: &apple::AppleModel) -> Identity {
    Identity {
        brand: m.brand,
        model: m.name.to_string(),
        family: m.family,
        apple_model_id: Some(m.id),
    }
}

fn generic(brand: Brand, model: &str, family: ShapeFamily) -> Identity {
    Identity {
        brand,
        model: model.to_string(),
        family,
        apple_model_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_by_product_id_wins_over_name() {
        let id = identify("Living room", Some(0x004C), Some(0x2014));
        assert_eq!(id.brand, Brand::Apple);
        assert_eq!(id.model, "AirPods Pro 2");
        assert_eq!(id.apple_model_id, Some(0x2014));
    }

    #[test]
    fn by_name() {
        assert_eq!(
            identify("Ana's AirPods Pro", None, None).brand,
            Brand::Apple
        );
        assert_eq!(
            identify("AirPods Max", None, None).family,
            ShapeFamily::Headphones
        );
        let redmi = identify("Redmi Buds 8 Lite", None, None);
        assert_eq!(redmi.brand, Brand::Xiaomi);
        assert_eq!(redmi.model, "Redmi Buds 8 Lite");
        assert_eq!(redmi.family, ShapeFamily::Bean);
        assert_eq!(identify("Speaker", None, None).brand, Brand::Other);
    }
}
