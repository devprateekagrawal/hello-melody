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

pub const SEQ_BATTERY: u8 = 0xF0;
pub const SEQ_WEARING: u8 = 0xF2;

pub const EVT_BATTERY: u8 = 0x01;
pub const EVT_WEARING: u8 = 0x02;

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
    fn ota_guardrail() {
        assert!(is_ota_command(0x0302));
        assert!(!is_ota_command(0x0404));
    }
}
