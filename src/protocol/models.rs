//! Shared snapshot / payload models for the Hello Melody bridge.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatteryCell {
    pub level: i32,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BatteryState {
    pub left: Option<BatteryCell>,
    pub right: Option<BatteryCell>,
    pub case: Option<BatteryCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WearState {
    pub left: Option<i32>,
    pub right: Option<i32>,
    pub case: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AncPacketKind {
    Mode,
    HoldCycle,
    SmartLevel,
}

#[derive(Debug, Clone)]
pub struct AncPacketInfo {
    pub kind: AncPacketKind,
    pub sub: u8,
    pub mask: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqBand {
    pub freq: i32,
    pub gain: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomEqPreset {
    pub id: u8,
    pub name: String,
    pub selected: bool,
    pub min_db: i32,
    pub max_db: i32,
    pub bands: Vec<EqBand>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BassWaveState {
    pub min: i32,
    pub max: i32,
    pub level: i32,
}

impl Default for BassWaveState {
    fn default() -> Self {
        Self {
            min: -10,
            max: 10,
            level: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GestureBinding {
    pub dev: u8,
    pub button: u8,
    pub act: u8,
    pub func: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairedDeviceInfo {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub this_host: bool,
    /// flags bit 1 (C# PrimaryAudio)
    pub primary_audio: bool,
    /// flags bit 2 (C# Playing)
    pub playing: bool,
    /// raw flags byte (C# RawFlags)
    pub raw_flags: u8,
    /// Hello Melody UI contract: buds advertise 0x0429, not this PC, not connected
    pub can_connect: bool,
    /// Hello Melody UI contract: buds advertise 0x0429, not this PC, connected
    pub can_disconnect: bool,
    /// same value as raw_flags (kept for the existing Hello Melody contract)
    pub flags: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketLogEntry {
    pub id: u64,
    pub timestamp: String,
    pub dir: String,
    pub command: String,
    pub length: usize,
    pub hex: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudsSnapshot {
    pub connected: bool,
    pub connecting: bool,
    pub status_text: String,
    pub error_text: Option<String>,
    pub device_name: String,
    pub device_mac: String,
    pub product_id: Option<String>,
    pub firmware: Option<String>,
    pub bitmap_hex: Option<String>,
    pub supported_commands: Vec<String>,
    pub battery: Option<BatteryState>,
    pub last_known_case_percent: Option<i32>,
    pub wear: Option<WearState>,
    pub left_wear_label: String,
    pub right_wear_label: String,
    pub case_wear_label: String,
    pub anc_mode: Option<String>,
    pub anc_hold_mask: Option<u32>,
    pub anc_hold_modes: Vec<String>,
    pub anc_smart_level: Option<String>,
    pub active_eq_id: Option<i32>,
    pub custom_eqs: Vec<CustomEqPreset>,
    pub bass_wave: BassWaveState,
    pub features: serde_json::Map<String, serde_json::Value>,
    pub gestures: Vec<GestureBinding>,
    pub paired_devices: Vec<PairedDeviceInfo>,
    pub fit_test_summary: Option<String>,
    pub find_ring_active: bool,
    pub recent_packets: Vec<PacketLogEntry>,
    pub profile_meta: serde_json::Value,
}

impl Default for BudsSnapshot {
    fn default() -> Self {
        let profile = crate::protocol::catalog::default_profile();
        Self {
            connected: false,
            connecting: false,
            status_text: "Waiting for earbuds".into(),
            error_text: None,
            device_name: "Hello Melody".into(),
            device_mac: String::new(),
            product_id: None,
            firmware: None,
            bitmap_hex: None,
            supported_commands: Vec::new(),
            battery: None,
            last_known_case_percent: None,
            wear: None,
            left_wear_label: "Unknown".into(),
            right_wear_label: "Unknown".into(),
            case_wear_label: "Unknown".into(),
            anc_mode: None,
            anc_hold_mask: None,
            anc_hold_modes: Vec::new(),
            anc_smart_level: None,
            active_eq_id: None,
            custom_eqs: Vec::new(),
            bass_wave: BassWaveState::default(),
            features: serde_json::Map::new(),
            gestures: Vec::new(),
            paired_devices: Vec::new(),
            fit_test_summary: None,
            find_ring_active: false,
            recent_packets: Vec::new(),
            profile_meta: build_profile_meta(profile),
        }
    }
}

pub fn describe_wear_state(st: Option<i32>) -> String {
    match st {
        None => "Unknown".into(),
        Some(0) => "In Case (Closed)".into(),
        Some(1) | Some(5) => "Out of Case".into(),
        Some(3) | Some(7) => "In Ear".into(),
        Some(4) => "In Case".into(),
        Some(other) => format!("State {other}"),
    }
}

pub fn resolve_anc_mode_key(mask: u32) -> Option<String> {
    if mask == 0 {
        return None;
    }
    let bit = mask.trailing_zeros();
    Some(
        match bit {
            0 | 3 => "off",
            2 | 8 => "transparency",
            1 | 4 => "anc_deep",
            5 => "anc_medium",
            6 => "anc_light",
            7 => "anc_smart",
            _ => return Some(format!("unknown_0x{mask:X}")),
        }
        .into(),
    )
}

pub fn build_profile_meta(profile: &crate::protocol::catalog::DeviceModelProfile) -> serde_json::Value {
    serde_json::json!({
        "modelName": profile.model_name,
        "shortLabel": profile.short_label,
        "productId": profile.product_id,
        "knownModel": crate::protocol::catalog::is_known(Some(profile.product_id)),
        "builtInEqPresets": profile.built_in_eq_presets,
        "eqFreqs": profile.custom_eq_freqs,
        "customEqMin": profile.custom_eq_min,
        "customEqMax": profile.custom_eq_max,
        "customEqLimit": profile.custom_eq_limit,
        "credit": {
            "upstream": "OneMinus + Buds by XYRDO",
            "upstreamUrl": "https://github.com/XYRDO/oneminus-buds",
            "note": "Hello Melody is a Rust rewrite with additional work; credit to XYRDO for starting the original studio."
        }
    })
}
