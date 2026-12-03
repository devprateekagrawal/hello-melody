//! OPOv1 command constants + payload parsers/builders.

use super::models::*;
use super::wire::{build_packet, OpoMessage};
use uuid::Uuid;

pub const SPP_UUID_PRIMARY: Uuid = Uuid::from_bytes([
    0x00, 0x00, 0x11, 0x07, 0xD1, 0x02, 0x11, 0xE1, 0x9B, 0x23, 0x00, 0x02, 0x5B, 0x00, 0xA5, 0xA5,
]);
pub const SPP_UUID_FALLBACK: Uuid = Uuid::from_bytes([
    0x00, 0x00, 0x07, 0x9A, 0xD1, 0x02, 0x11, 0xE1, 0x9B, 0x23, 0x00, 0x02, 0x5B, 0x00, 0xA5, 0xA5,
]);
pub const SPP_UUID_PLAIN: Uuid = Uuid::from_bytes([
    0x00, 0x00, 0x11, 0x01, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB,
]);

pub const CMD_HANDSHAKE: u16 = 0x0100;
pub const CMD_QUERY_PRODUCT_ID: u16 = 0x0103;
pub const CMD_QUERY_FIRMWARE: u16 = 0x0105;
pub const CMD_QUERY_BATTERY: u16 = 0x0106;
pub const CMD_QUERY_KEY_FUNCTION: u16 = 0x0108;
pub const CMD_QUERY_WEARING: u16 = 0x0109;
pub const CMD_QUERY_ANC: u16 = 0x010C;
pub const CMD_QUERY_STATUS: u16 = 0x010D;
pub const CMD_QUERY_EQ: u16 = 0x010F;
pub const CMD_QUERY_DEVICES: u16 = 0x0112;
pub const CMD_QUERY_EQ_ALL: u16 = 0x0122;
pub const CMD_QUERY_BASS_WAVE: u16 = 0x0124;
pub const CMD_QUERY_BROADCAST: u16 = 0x0200;
pub const CMD_REGISTER_NOTIFY: u16 = 0x0205;
pub const CMD_ACTIVE_REPORT: u16 = 0x0204;
pub const CMD_FIND_BUDS: u16 = 0x0400;
pub const CMD_SET_KEY_FUNCTION: u16 = 0x0401;
pub const CMD_SET_FEATURE: u16 = 0x0403;
pub const CMD_SET_ANC: u16 = 0x0404;
pub const CMD_FIT_TEST: u16 = 0x0405;
pub const CMD_SET_EQ: u16 = 0x0406;
pub const CMD_SAVE_CUSTOM_EQ: u16 = 0x0418;
pub const CMD_SET_BASS_WAVE: u16 = 0x041B;
pub const CMD_MULTI_CONNECT: u16 = 0x0429;
pub const CMD_PERSONAL_NOISE: u16 = 0x0412;
pub const CMD_DUAL_FOLLOWUP: u16 = 0x0413;

// Buds-originated pushes
pub const PUSH_FEATURE: u16 = 0x0503;
pub const PUSH_EQ: u16 = 0x0504;
pub const PUSH_CUSTOM_EQ: u16 = 0x0506;

pub const SEQ_BATTERY: u8 = 0xF0;
pub const SEQ_WEARING: u8 = 0xF2;

pub const EVT_BATTERY: u8 = 0x01;
pub const EVT_WEARING: u8 = 0x02;
pub const EVT_ANC: u8 = 0x03;
pub const EVT_FIT_TEST: u8 = 0x04;
pub const EVT_GAME_MODE: u8 = 0x05;
pub const EVT_DEVICES: u8 = 0x06;
pub const EVT_GESTURE: u8 = 0xF1;

/// Feature switch ids queried with 0x010D (C# DeviceProfile.StatusQueryIds).
pub const STATUS_QUERY_IDS: [u8; 9] = [0x05, 0x04, 0x0B, 0x0C, 0x11, 0x18, 0x06, 0x1B, 0x1D];

/// Feature id -> snapshot `features` key (C# DeviceProfile.Features). Unknown ids use `feature_0xNN`.
pub const FEATURE_KEYS: [(u8, &str); 8] = [
    (0x04, "wearDetection"),
    (0x06, "gameMode"),
    (0x11, "dualConnection"),
    (0x1D, "bassWave"),
    (0x0C, "personalAnc"),
    (0x0B, "goldenSound"),
    (0x18, "hiRes"),
    (0x1B, "spatial"),
];

/// Touch & hold ANC cycle options: key -> mask bit (C# DeviceProfile.HoldCycleOptions).
pub const HOLD_CYCLE_OPTIONS: [(&str, u32); 3] = [("off", 0), ("anc", 1), ("transparency", 2)];

/// Bitmap bit -> command ids (C# OpoCodec.BitmapBits).
const BITMAP_BITS: &[&[u16]] = &[
    &[0x0105],
    &[0x0106],
    &[0x0107],
    &[0x0108, 0x0401, 0x0416],
    &[0x0109],
    &[0x0400],
    &[0x0402],
    &[0x0403],
    &[0x010C, 0x0404],
    &[0x0405],
    &[0x0406, 0x010F],
    &[0x0407],
    &[],
    &[0x0408],
    &[0x0409],
    &[],
    &[],
    &[0x0114],
    &[],
    &[0x040E, 0x040D, 0x0115, 0x0116],
    &[0x040F],
    &[0x0410, 0x0119],
    &[0x0205],
    &[0x0F00],
    &[],
    &[0x0118, 0x0411],
    &[0x011A, 0x0412],
    &[0x011C, 0x0413],
    &[],
    &[0x0112, 0x040B],
    &[0x011E, 0x011F, 0x0415],
    &[0x040D],
    &[],
    &[0x0121, 0x0417],
    &[0x0122, 0x0418],
    &[0x0419],
    &[0x011D, 0x0414],
    &[0x0123, 0x041A],
    &[0x0124, 0x041B],
    &[0x0125, 0x041C, 0x0127, 0x041D, 0x041F],
    &[0x0421, 0x0023, 0x0024, 0x0022, 0x0126, 0x0129],
    &[0xEF01],
    &[0xEF02],
    &[0xEF03, 0x041E],
    &[0x0420],
    &[0x001C],
    &[],
    &[0x0422, 0x012A],
    &[0xEF04],
    &[0x0423, 0x012B],
    &[],
    &[0x0424],
    &[0xEF06],
    &[],
    &[0x012C],
    &[0x0425, 0x012E, 0x0426],
    &[0x012F],
    &[0x0427, 0x0130],
    &[0x0131, 0x0428],
    &[0x0429, 0x0132],
    &[0x0014],
    &[0x042D, 0x0133],
    &[0x042E],
    &[0xEF07],
    &[0xEF08, 0x0136, 0x0433],
    &[0xEF09],
    &[0x0431, 0x0134],
    &[0x0432, 0x0135, 0x0435],
    &[0x0117],
];

const ALWAYS_SUPPORTED_COMMANDS: &[u16] = &[
    0x0100, 0x0101, 0x0102, 0x0103, 0x0104, 0x0106, 0x010B, 0x010D, 0x0F00, 0x0F03, 0x0F04,
];

pub fn encode_command(cmd: u16, seq: u8, payload: &[u8]) -> Vec<u8> {
    build_packet(cmd, seq, payload)
}

pub fn is_ota_command(cmd: u16) -> bool {
    (cmd & 0xFF00) == 0x0300
}

pub fn parse_product_id(payload: &[u8]) -> Option<String> {
    if payload.len() < 4 || payload[0] != 0x00 {
        return None;
    }
    let id = payload[1] as u32 | ((payload[2] as u32) << 8) | ((payload[3] as u32) << 16);
    let folded = match id {
        0x100100..=0x100102 => 0x060414,
        0x100200..=0x100202 => 0x060814,
        0x108100..=0x108102 => 0x068414,
        0x108200..=0x108202 => 0x068814,
        other => other,
    };
    Some(format!("{folded:06X}"))
}

pub fn parse_firmware(payload: &[u8]) -> Option<String> {
    if payload.len() < 2 || payload[0] != 0x00 {
        return None;
    }
    let raw = String::from_utf8_lossy(&payload[2..]);
    let parts: Vec<&str> = raw.split(',').map(|s| s.trim()).collect();
    let mut versions = Vec::new();
    let mut i = 0;
    while i + 2 < parts.len() {
        if parts[i + 1] == "2" {
            versions.push(parts[i + 2].to_string());
        }
        i += 3;
    }
    if versions.is_empty() {
        Some(raw.to_string())
    } else {
        Some(versions.join("."))
    }
}

pub fn parse_battery_payload(payload: &[u8], is_active_push: bool) -> Option<BatteryState> {
    if payload.len() < 2 {
        return None;
    }
    if is_active_push {
        if payload[0] != EVT_BATTERY {
            return None;
        }
    } else if payload[0] != 0x00 {
        return None;
    }
    let count = payload[1] as usize;
    if count == 0 || payload.len() < 2 + count * 2 {
        return None;
    }
    let mut left = None;
    let mut right = None;
    let mut case_cell = None;
    for i in 0..count {
        let part = payload[2 + i * 2];
        let raw = payload[3 + i * 2];
        let level = (raw & 0x7F) as i32;
        let charging = (raw & 0x80) != 0;
        let cell = if level == 0 {
            None
        } else {
            Some(BatteryCell { level, charging })
        };
        match part {
            1 => left = cell,
            2 => right = cell,
            3 => case_cell = cell,
            _ => {}
        }
    }
    Some(BatteryState {
        left,
        right,
        case: case_cell,
    })
}

pub fn parse_wearing_payload(payload: &[u8], is_active_push: bool) -> Option<WearState> {
    if is_active_push {
        if payload.len() < 2 || payload[0] != EVT_WEARING {
            return None;
        }
        return try_parse_wear_pairs(payload, 1);
    }
    try_parse_wear_pairs(payload, 0).or_else(|| try_parse_wear_pairs(payload, 1))
}

fn try_parse_wear_pairs(payload: &[u8], offset: usize) -> Option<WearState> {
    if payload.len() < offset + 3 {
        return None;
    }
    let count = payload[offset] as usize;
    if count == 0 || count > 8 || payload.len() < offset + 1 + count * 2 {
        return None;
    }
    let mut left = None;
    let mut right = None;
    let mut box_st = None;
    for i in 0..count {
        let comp = payload[offset + 1 + i * 2];
        let raw = payload[offset + 2 + i * 2];
        if !(1..=3).contains(&comp) || raw > 15 {
            return None;
        }
        let st = (raw & 0x07) as i32;
        match comp {
            1 => left = Some(st),
            2 => right = Some(st),
            3 => box_st = Some(st),
            _ => {}
        }
    }
    if left.is_none() && right.is_none() && box_st.is_none() {
        return None;
    }
    Some(WearState {
        left,
        right,
        case: box_st,
    })
}

pub fn parse_anc_data(payload: &[u8], offset: usize) -> Option<AncPacketInfo> {
    let n = payload.len().saturating_sub(offset);
    if n < 3 {
        return None;
    }
    let b0 = payload[offset];
    let b1 = payload[offset + 1];
    let val = read_le_n(payload, offset + 2);
    if b0 == 0x01 && b1 == 0x01 {
        return Some(AncPacketInfo {
            kind: AncPacketKind::Mode,
            sub: 0,
            mask: val,
        });
    }
    if b0 == 0x02 {
        return Some(AncPacketInfo {
            kind: AncPacketKind::HoldCycle,
            sub: b1,
            mask: val,
        });
    }
    if b0 == 0x04 && b1 == 0x01 {
        return Some(AncPacketInfo {
            kind: AncPacketKind::SmartLevel,
            sub: 0,
            mask: val,
        });
    }
    None
}

fn read_le_n(payload: &[u8], offset: usize) -> u32 {
    let mut v = 0u32;
    for (i, b) in payload[offset..].iter().take(4).enumerate() {
        v |= (*b as u32) << (8 * i);
    }
    v
}

pub fn build_anc_set_payload(bit: i32) -> Vec<u8> {
    let mut arr = vec![0u8; 2 + (bit as usize) / 8 + 1];
    arr[0] = 0x01;
    arr[1] = 0x01;
    arr[2 + (bit as usize) / 8] = 1 << ((bit as usize) % 8);
    arr
}

pub fn build_hold_cycle_payload(mask: u32, kind: u8) -> Vec<u8> {
    let mut len = 4usize;
    while len > 1 && ((mask >> ((len - 1) * 8)) & 0xFF) == 0 {
        len -= 1;
    }
    let mut arr = vec![0u8; 2 + len];
    arr[0] = 0x02;
    arr[1] = kind;
    for i in 0..len {
        arr[2 + i] = ((mask >> (8 * i)) & 0xFF) as u8;
    }
    arr
}

pub fn build_custom_eq_payload(action: u8, preset: &CustomEqPreset) -> Vec<u8> {
    let name_bytes = preset.name.as_bytes();
    let name_len = name_bytes.len().min(32);
    let mut list = Vec::new();
    list.push(action);
    list.push(preset.min_db as u8);
    list.push(preset.max_db as u8);
    list.push(preset.id);
    list.push(name_len as u8);
    list.extend_from_slice(&name_bytes[..name_len]);
    list.push(preset.bands.len() as u8);
    for b in &preset.bands {
        list.push((b.freq & 0xFF) as u8);
        list.push(((b.freq >> 8) & 0xFF) as u8);
        let g = b.gain.clamp(preset.min_db, preset.max_db);
        list.push(g as u8);
    }
    list
}

pub fn parse_features(payload: &[u8], has_status_byte: bool) -> Option<std::collections::HashMap<u8, u8>> {
    let start = if has_status_byte { 1 } else { 0 };
    if has_status_byte && (payload.is_empty() || payload[0] != 0x00) {
        return None;
    }
    if payload.len() <= start {
        return None;
    }
    let count = payload[start] as usize;
    let mut dict = std::collections::HashMap::new();
    for i in 0..count {
        let o = start + 1 + i * 2;
        if o + 1 >= payload.len() {
            break;
        }
        let id = payload[o];
        let val = payload[o + 1];
        if id != 0x00 {
            dict.insert(id, val);
        }
    }
    Some(dict)
}

pub fn parse_bass_wave(payload: &[u8]) -> Option<BassWaveState> {
    if payload.len() < 4 || payload[0] != 0x00 {
        return None;
    }
    Some(BassWaveState {
        min: payload[1] as i8 as i32,
        max: payload[2] as i8 as i32,
        level: payload[3] as i8 as i32,
    })
}

pub fn parse_key_functions(payload: &[u8]) -> Option<Vec<GestureBinding>> {
    if payload.len() < 2 || payload[0] != 0x00 {
        return None;
    }
    let count = payload[1] as usize;
    let mut list = Vec::new();
    let mut o = 2usize;
    for _ in 0..count {
        if o + 4 > payload.len() {
            break;
        }
        list.push(GestureBinding {
            dev: payload[o],
            button: payload[o + 1],
            act: payload[o + 2],
            func: payload[o + 3],
        });
        o += 4;
    }
    Some(list)
}

/// 0x8100 supported-command bitmap -> set of command ids (C# OpoCodec.ParseBitmap).
pub fn parse_bitmap(payload: &[u8]) -> Option<std::collections::HashSet<u16>> {
    if payload.len() < 2 || payload[0] != 0x00 {
        return None;
    }
    let mut set: std::collections::HashSet<u16> = ALWAYS_SUPPORTED_COMMANDS.iter().copied().collect();
    for (bit, cmds) in BITMAP_BITS.iter().enumerate() {
        let idx = 1 + bit / 8;
        if idx < payload.len() && (payload[idx] >> (bit % 8)) & 1 == 1 {
            set.extend(cmds.iter().copied());
        }
    }
    Some(set)
}

/// Snapshot `features` key for a feature id (C# ApplyFeatures).
pub fn feature_key(id: u8) -> String {
    FEATURE_KEYS
        .iter()
        .find(|(fid, _)| *fid == id)
        .map(|(_, k)| (*k).to_string())
        .unwrap_or_else(|| format!("feature_0x{id:02X}"))
}

/// Hold-cycle mask -> mode keys, in option order (C# ApplyAnc).
pub fn hold_modes_from_mask(mask: u32) -> Vec<String> {
    HOLD_CYCLE_OPTIONS
        .iter()
        .filter(|(_, bit)| (mask >> bit) & 1 != 0)
        .map(|(k, _)| (*k).to_string())
        .collect()
}

/// Mode keys -> (selected option count, mask). Unknown keys are ignored.
pub fn hold_mask_from_modes(modes: &[String]) -> (usize, u32) {
    let mut count = 0;
    let mut mask = 0u32;
    for (key, bit) in HOLD_CYCLE_OPTIONS.iter() {
        if modes.iter().any(|m| m == key) {
            count += 1;
            mask |= 1 << bit;
        }
    }
    (count, mask)
}

/// 0x010D payload: count + ids (C# BuildStatusQueryPayload).
pub fn build_status_query_payload() -> Vec<u8> {
    let mut v = Vec::with_capacity(1 + STATUS_QUERY_IDS.len());
    v.push(STATUS_QUERY_IDS.len() as u8);
    v.extend_from_slice(&STATUS_QUERY_IDS);
    v
}

/// 0x0401 payload: count + (dev, button, act, func) per binding.
pub fn build_key_function_payload(entries: &[GestureBinding]) -> Vec<u8> {
    let mut arr = Vec::with_capacity(1 + entries.len() * 4);
    arr.push(entries.len() as u8);
    for e in entries {
        arr.extend_from_slice(&[e.dev, e.button, e.act, e.func]);
    }
    arr
}

/// 0x0403 payload.
pub fn build_feature_payload(id: u8, on: bool) -> Vec<u8> {
    vec![id, u8::from(on)]
}

/// 0x0413 follow-up sent after toggling dual connection (feature 0x11).
pub fn build_dual_followup_payload(on: bool) -> Vec<u8> {
    vec![0x08, 0x00, if on { 0x00 } else { 0x01 }]
}

/// 0x041B payload: min, max, level as signed bytes.
pub fn build_bass_wave_payload(min: i32, max: i32, level: i32) -> Vec<u8> {
    vec![min as u8, max as u8, level as u8]
}

/// 0x0429 payload: 0x01 connect / 0x02 disconnect + MAC bytes in display order.
pub fn build_multi_connect_payload(mac: &str, connect: bool) -> Option<Vec<u8>> {
    let parts: Vec<&str> = mac.split(':').collect();
    if parts.len() != 6 {
        return None;
    }
    let mut payload = vec![if connect { 0x01 } else { 0x02 }];
    for part in parts {
        payload.push(u8::from_str_radix(part.trim(), 16).ok()?);
    }
    Some(payload)
}

/// 0x8122 reply / 0x0506 push -> custom EQ presets (C# ParseCustomEqList).
pub fn parse_custom_eq_list(payload: &[u8], has_status_byte: bool) -> Option<Vec<CustomEqPreset>> {
    let mut o = 0usize;
    if has_status_byte {
        if payload.len() < 2 || payload[0] != 0x00 {
            return None;
        }
        o = 1;
    }
    if o >= payload.len() {
        return None;
    }
    let count = payload[o] as usize;
    o += 1;
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        if o + 5 > payload.len() {
            return None;
        }
        let selected = payload[o] == 0x01;
        let min_db = payload[o + 1] as i8 as i32;
        let max_db = payload[o + 2] as i8 as i32;
        let id = payload[o + 3];
        let name_len = payload[o + 4] as usize;
        o += 5;
        if o + name_len + 1 > payload.len() {
            return None;
        }
        let name = String::from_utf8_lossy(&payload[o..o + name_len]).into_owned();
        o += name_len;
        let band_count = payload[o] as usize;
        o += 1;
        if o + band_count * 3 > payload.len() {
            return None;
        }
        let mut bands = Vec::with_capacity(band_count);
        for _ in 0..band_count {
            let freq = payload[o] as i32 | ((payload[o + 1] as i32) << 8);
            let gain = payload[o + 2] as i8 as i32;
            bands.push(EqBand { freq, gain });
            o += 3;
        }
        list.push(CustomEqPreset {
            id,
            name,
            selected,
            min_db,
            max_db,
            bands,
        });
    }
    Some(list)
}

/// 0x8112 reply / 0x0204 sub 0x06 push (both offset 1) -> paired hosts (C# ParseDevices).
/// `can_connect` / `can_disconnect` come from connection state here; the session clears them
/// when the buds do not advertise 0x0429.
pub fn parse_devices(payload: &[u8], offset: usize) -> Option<Vec<PairedDeviceInfo>> {
    if offset >= payload.len() {
        return None;
    }
    let count = payload[offset] as usize;
    let mut i = offset + 1;
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        if i + 10 > payload.len() {
            return None;
        }
        let mac = (0..6)
            .map(|b| format!("{:02X}", payload[i + (5 - b)]))
            .collect::<Vec<_>>()
            .join(":");
        let connected = payload[i + 7] == 0x02;
        let flags = payload[i + 8];
        let name_len = payload[i + 9] as usize;
        if i + 10 + name_len > payload.len() {
            return None;
        }
        let name = String::from_utf8_lossy(&payload[i + 10..i + 10 + name_len])
            .trim_end_matches('\0')
            .to_string();
        let this_host = flags & 0x01 != 0;
        list.push(PairedDeviceInfo {
            mac,
            name,
            connected,
            this_host,
            primary_audio: flags & 0x02 != 0,
            playing: flags & 0x04 != 0,
            raw_flags: flags,
            can_connect: !this_host && !connected,
            can_disconnect: !this_host && connected,
            flags,
        });
        i += 10 + name_len;
    }
    Some(list)
}

pub fn build_time_sync_reply(req: &OpoMessage, unix_secs: i64) -> OpoMessage {
    let mut payload = vec![0x00];
    let t = unix_secs as u32;
    payload.extend_from_slice(&t.to_le_bytes());
    OpoMessage {
        cmd: req.cmd | 0x8000,
        seq: req.seq,
        payload,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::wire::OpoPacketFramer;

    fn feed(hex: &str) -> OpoMessage {
        let bytes: Vec<u8> = hex
            .split('-')
            .map(|h| u8::from_str_radix(h, 16).unwrap())
            .collect();
        let mut framer = OpoPacketFramer::new();
        framer.push(&bytes).into_iter().next().unwrap().message
    }

    #[test]
    fn decode_product_id_064414() {
        let msg = feed("AA-0B-00-00-03-81-02-04-00-00-14-44-06");
        assert_eq!(msg.cmd, 0x8103);
        assert_eq!(parse_product_id(&msg.payload).as_deref(), Some("064414"));
    }

    #[test]
    fn decode_product_id_066814() {
        let msg = feed("AA-0B-00-00-03-81-02-04-00-00-14-68-06");
        assert_eq!(parse_product_id(&msg.payload).as_deref(), Some("066814"));
    }

    #[test]
    fn status_query_payload_has_count_prefix() {
        assert_eq!(
            build_status_query_payload(),
            vec![0x09, 0x05, 0x04, 0x0B, 0x0C, 0x11, 0x18, 0x06, 0x1B, 0x1D]
        );
    }

    #[test]
    fn key_function_payload_layout() {
        let g = vec![
            GestureBinding { dev: 1, button: 1, act: 2, func: 0x06 },
            GestureBinding { dev: 2, button: 6, act: 6, func: 0x0B },
        ];
        assert_eq!(build_key_function_payload(&g), vec![2, 1, 1, 2, 0x06, 2, 6, 6, 0x0B]);
        assert_eq!(build_key_function_payload(&[]), vec![0]);
    }

    #[test]
    fn hold_cycle_mask_round_trip() {
        let modes = vec!["anc".to_string(), "transparency".to_string(), "bogus".to_string()];
        assert_eq!(hold_mask_from_modes(&modes), (2, 0b110));
        assert_eq!(hold_modes_from_mask(0b101), vec!["off", "transparency"]);
        assert_eq!(build_hold_cycle_payload(0b110, 0x01), vec![0x02, 0x01, 0x06]);
    }

    #[test]
    fn feature_and_followup_payloads() {
        assert_eq!(build_feature_payload(0x11, true), vec![0x11, 1]);
        assert_eq!(build_dual_followup_payload(true), vec![0x08, 0x00, 0x00]);
        assert_eq!(build_dual_followup_payload(false), vec![0x08, 0x00, 0x01]);
        assert_eq!(feature_key(0x06), "gameMode");
        assert_eq!(feature_key(0x05), "feature_0x05");
    }

    #[test]
    fn bass_wave_payload_signed() {
        assert_eq!(build_bass_wave_payload(-10, 10, -3), vec![0xF6, 0x0A, 0xFD]);
    }

    #[test]
    fn multi_connect_payload() {
        assert_eq!(
            build_multi_connect_payload("AA:BB:CC:01:02:03", false),
            Some(vec![0x02, 0xAA, 0xBB, 0xCC, 0x01, 0x02, 0x03])
        );
        assert_eq!(build_multi_connect_payload("XX:XX:XX:01:02:03", true), None);
        assert_eq!(build_multi_connect_payload("AA:BB", true), None);
    }

    #[test]
    fn custom_eq_list_round_trip() {
        let preset = CustomEqPreset {
            id: 7,
            name: "Mine".into(),
            selected: true,
            min_db: -6,
            max_db: 6,
            bands: vec![EqBand { freq: 62, gain: -9 }, EqBand { freq: 16000, gain: 4 }],
        };
        let body = build_custom_eq_payload(0x02, &preset);
        // reply layout: status, count, then a selected flag where the write has its action byte
        let mut reply = vec![0x00, 0x01, 0x01];
        reply.extend_from_slice(&body[1..]);
        let list = parse_custom_eq_list(&reply, true).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, 7);
        assert_eq!(list[0].name, "Mine");
        assert!(list[0].selected);
        assert_eq!(list[0].min_db, -6);
        assert_eq!(list[0].bands[0].gain, -6);
        assert_eq!(list[0].bands[1].freq, 16000);
        assert!(parse_custom_eq_list(&[0x01, 0x00], true).is_none());
    }

    #[test]
    fn devices_parse() {
        // status, count=1, mac reversed, 1 unknown byte, state 0x02, flags 0x01, name len 2, "PC"
        let p = [0x00, 0x01, 0x03, 0x02, 0x01, 0xCC, 0xBB, 0xAA, 0x00, 0x02, 0x01, 0x02, b'P', b'C'];
        let d = parse_devices(&p, 1).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].mac, "AA:BB:CC:01:02:03");
        assert_eq!(d[0].name, "PC");
        assert!(d[0].connected && d[0].this_host);
        assert!(!d[0].can_connect && !d[0].can_disconnect);
        assert_eq!(d[0].raw_flags, 0x01);
    }

    #[test]
    fn bitmap_parse() {
        // bit 59 -> 0x0429 / 0x0132
        let mut p = vec![0u8; 1 + 8];
        p[1 + 59 / 8] = 1 << (59 % 8);
        let set = parse_bitmap(&p).unwrap();
        assert!(set.contains(&CMD_MULTI_CONNECT));
        assert!(set.contains(&0x0100));
        assert!(!set.contains(&0x0105));
        assert!(parse_bitmap(&[0x01, 0xFF]).is_none());
    }

    #[test]
    fn ota_guardrail() {
        assert!(is_ota_command(0x0302));
        assert!(!is_ota_command(0x0404));
    }
}
