//! Per-model OPOv1 profiles (Nord Buds 3 Pro / Nord Buds 4 Pro).

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct EqPresetOption {
    pub id: i32,
    pub name: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceModelProfile {
    pub product_id: &'static str,
    pub model_name: &'static str,
    pub short_label: &'static str,
    pub built_in_eq_presets: &'static [EqPresetOption],
    pub custom_eq_freqs: &'static [i32],
    pub custom_eq_min: i32,
    pub custom_eq_max: i32,
    pub custom_eq_limit: i32,
}

pub static NORD_BUDS_3_PRO: DeviceModelProfile = DeviceModelProfile {
    product_id: "064414",
    model_name: "OnePlus Nord Buds 3 Pro",
    short_label: "Nord Buds 3 Pro",
    built_in_eq_presets: &[
        EqPresetOption {
            id: 3,
            name: "Balanced",
        },
        EqPresetOption {
            id: 4,
            name: "Clear Vocals",
        },
        EqPresetOption {
            id: 5,
            name: "Bass",
        },
    ],
    custom_eq_freqs: &[62, 250, 1000, 4000, 8000, 16000],
    custom_eq_min: -6,
    custom_eq_max: 6,
    custom_eq_limit: 3,
};

pub static NORD_BUDS_4_PRO: DeviceModelProfile = DeviceModelProfile {
    product_id: "066814",
    model_name: "OnePlus Nord Buds 4 Pro",
    short_label: "Nord Buds 4 Pro",
    built_in_eq_presets: &[
        EqPresetOption {
            id: 0,
            name: "Balanced",
        },
        EqPresetOption {
            id: 2,
            name: "Serenade",
        },
        EqPresetOption {
            id: 1,
            name: "Bass",
        },
    ],
    custom_eq_freqs: &[31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
    custom_eq_min: -6,
    custom_eq_max: 6,
    custom_eq_limit: 3,
};

pub fn default_profile() -> &'static DeviceModelProfile {
    &NORD_BUDS_3_PRO
}

pub fn resolve(product_id: Option<&str>) -> &'static DeviceModelProfile {
    match product_id.map(|s| s.trim()) {
        Some("066814") => &NORD_BUDS_4_PRO,
        Some("064414") => &NORD_BUDS_3_PRO,
        _ => default_profile(),
    }
}

pub fn is_known(product_id: Option<&str>) -> bool {
    matches!(product_id.map(|s| s.trim()), Some("064414" | "066814"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nord_buds_4_pro_eq_wire_ids() {
        let p = resolve(Some("066814"));
        assert_eq!(p.short_label, "Nord Buds 4 Pro");
        assert_eq!(p.built_in_eq_presets[0].id, 0);
        assert_eq!(p.custom_eq_freqs.len(), 10);
    }
}
