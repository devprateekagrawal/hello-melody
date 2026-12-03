//! Buds session: connect loop, init queries, state broadcast.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use chrono::Local;
use tokio::sync::broadcast;
use tracing::warn;

use crate::bluetooth::{get_paired_devices, BtPairedDevice};
#[cfg(windows)]
use crate::bluetooth::BtRfcommClient;
use crate::protocol::catalog;
use crate::protocol::codec::*;
use crate::protocol::models::*;
use crate::protocol::wire::OpoMessage;

#[derive(Clone)]
pub struct SessionHandle {
    inner: Arc<SessionInner>,
}

struct SessionInner {
    state: RwLock<BudsSnapshot>,
    target_mac: Mutex<Option<String>>,
    manual_connect: AtomicBool,
    wire_seq: AtomicU8,
    packet_seq: Mutex<u64>,
    /// Commands advertised in the 0x8100 bitmap (None until the handshake reply arrives).
    bitmap: Mutex<Option<HashSet<u16>>>,
    tx: broadcast::Sender<serde_json::Value>,
    #[cfg(windows)]
    client: Mutex<Option<BtRfcommClient>>,
}

impl SessionHandle {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(64);
        let inner = Arc::new(SessionInner {
            state: RwLock::new(BudsSnapshot::default()),
            target_mac: Mutex::new(None),
            manual_connect: AtomicBool::new(false),
            wire_seq: AtomicU8::new(1),
            packet_seq: Mutex::new(0),
            bitmap: Mutex::new(None),
            tx,
            #[cfg(windows)]
            client: Mutex::new(None),
        });
        Self { inner }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<serde_json::Value> {
        self.inner.tx.subscribe()
    }

    pub fn snapshot(&self) -> BudsSnapshot {
        self.inner.state.read().unwrap().clone()
    }

    pub fn paired_devices(&self) -> Vec<BtPairedDevice> {
        get_paired_devices()
    }

    pub fn request_connect(&self, mac: Option<String>) {
        *self.inner.target_mac.lock().unwrap() = mac;
        self.inner.manual_connect.store(true, Ordering::SeqCst);
    }

    pub fn request_disconnect(&self) {
        #[cfg(windows)]
        {
            *self.inner.client.lock().unwrap() = None;
        }
        *self.inner.bitmap.lock().unwrap() = None;
        self.update_state(|s| {
            s.connected = false;
            s.connecting = false;
            s.status_text = "Disconnected".into();
        });
    }

    pub fn broadcast_state(&self) {
        let snap = self.snapshot();
        let _ = self.inner.tx.send(serde_json::json!({
            "type": "state",
            "data": snap
        }));
    }

    pub fn update_find_ring(&self, on: bool) {
        self.update_state(|s| s.find_ring_active = on);
    }

    fn update_state<F: FnOnce(&mut BudsSnapshot)>(&self, f: F) {
        {
            let mut s = self.inner.state.write().unwrap();
            f(&mut s);
        }
        self.broadcast_state();
    }

    fn next_seq(&self) -> u8 {
        let cur = self.inner.wire_seq.fetch_add(1, Ordering::SeqCst);
        if cur >= 0xBF {
            self.inner.wire_seq.store(1, Ordering::SeqCst);
        }
        if cur == 0 {
            1
        } else {
            cur
        }
    }

    fn log_packet(&self, dir: &str, cmd: u16, raw: &[u8], summary: &str) {
        let id = {
            let mut p = self.inner.packet_seq.lock().unwrap();
            *p += 1;
            *p
        };
        let entry = PacketLogEntry {
            id,
            timestamp: Local::now().format("%H:%M:%S%.3f").to_string(),
            dir: dir.into(),
            command: format!("0x{cmd:04X}"),
            length: raw.len(),
            hex: raw
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            summary: summary.into(),
        };
        self.update_state(|s| {
            s.recent_packets.insert(0, entry.clone());
            s.recent_packets.truncate(80);
        });
        let _ = self.inner.tx.send(serde_json::json!({
            "type": "packet",
            "data": entry
        }));
    }

    pub async fn send_cmd(&self, cmd: u16, payload: &[u8]) -> anyhow::Result<()> {
        if is_ota_command(cmd) {
            anyhow::bail!("OTA 0x03xx commands are blocked");
        }
        let seq = self.next_seq();
        self.send_now(cmd, seq, payload)
    }

    /// Send with a fixed wire sequence (battery 0xF0, wearing 0xF2, status query 0x00 as in C#).
    pub async fn send_cmd_seq(&self, cmd: u16, seq: u8, payload: &[u8]) -> anyhow::Result<()> {
        if is_ota_command(cmd) {
            anyhow::bail!("OTA 0x03xx commands are blocked");
        }
        self.send_now(cmd, seq, payload)
    }

    fn send_now(&self, cmd: u16, seq: u8, payload: &[u8]) -> anyhow::Result<()> {
        let msg = OpoMessage {
            cmd,
            seq,
            payload: payload.to_vec(),
        };
        let frames = crate::protocol::wire::encode(&msg, crate::protocol::wire::DEFAULT_BUDGET);
        #[cfg(windows)]
        {
            let client = self.inner.client.lock().unwrap();
            let Some(c) = client.as_ref() else {
                anyhow::bail!("Not connected");
            };
            for frame in &frames {
                c.send_raw(frame)?;
                self.log_packet("TX", cmd, frame, &format!("cmd 0x{cmd:04X}"));
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (msg, frames);
            anyhow::bail!("Bluetooth RFCOMM is only available on Windows");
        }
        Ok(())
    }

    pub async fn set_anc(&self, mode: &str) -> anyhow::Result<String> {
        let bit = match mode {
            "off" => 0,
            "transparency" => 2,
            "anc_deep" => 4,
            "anc_medium" => 5,
            "anc_light" => 6,
            "anc_smart" => 7,
            _ => anyhow::bail!("Unknown ANC mode"),
        };
        self.send_cmd(CMD_SET_ANC, &build_anc_set_payload(bit))
            .await?;
        tokio::time::sleep(Duration::from_millis(180)).await;
        self.send_cmd(CMD_QUERY_ANC, &[0x01, 0x01]).await?;
        Ok(format!("ANC set to {mode}"))
    }

    pub async fn set_eq_preset(&self, id: i32) -> anyhow::Result<String> {
        self.send_cmd(CMD_SET_EQ, &[id as u8]).await?;
        tokio::time::sleep(Duration::from_millis(180)).await;
        self.send_cmd(CMD_QUERY_EQ, &[]).await?;
        Ok(format!("Selected EQ preset #{id}"))
    }

    pub async fn refresh_all(&self) -> anyhow::Result<()> {
        self.send_cmd_seq(CMD_QUERY_BATTERY, SEQ_BATTERY, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd_seq(CMD_QUERY_WEARING, SEQ_WEARING, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_ANC, &[0x01, 0x01]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_ANC, &[0x02, 0x01]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd_seq(CMD_QUERY_STATUS, 0x00, &build_status_query_payload())
            .await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_EQ, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_EQ_ALL, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_BASS_WAVE, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_KEY_FUNCTION, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_DEVICES, &[]).await?;
        Ok(())
    }

    pub async fn set_anc_hold(&self, modes: Vec<String>) -> anyhow::Result<String> {
        let (count, mask) = hold_mask_from_modes(&modes);
        if count < 2 {
            anyhow::bail!("Earbuds require at least 2 modes in the Touch & Hold cycle.");
        }
        self.send_cmd(CMD_SET_ANC, &build_hold_cycle_payload(mask, 0x01))
            .await?;
        tokio::time::sleep(Duration::from_millis(180)).await;
        self.send_cmd(CMD_QUERY_ANC, &[0x02, 0x01]).await?;
        Ok("Updated Touch & Hold ANC cycle.".into())
    }

    pub async fn save_custom_eq(
        &self,
        action: &str,
        id: u8,
        name: &str,
        gains: &[i32],
    ) -> anyhow::Result<String> {
        let act_code: u8 = match action.to_ascii_lowercase().as_str() {
            "create" => 0x01,
            "save" => 0x02,
            "delete" => 0x03,
            _ => 0x02,
        };
        let profile = catalog::resolve(self.snapshot().product_id.as_deref());
        let freqs = profile.custom_eq_freqs;
        if gains.len() != freqs.len() {
            anyhow::bail!("Expected {} EQ bands, got {}.", freqs.len(), gains.len());
        }
        let (min_db, max_db) = (profile.custom_eq_min, profile.custom_eq_max);
        let bands = freqs
            .iter()
            .zip(gains)
            .map(|(&freq, &g)| EqBand {
                freq,
                gain: g.clamp(min_db, max_db),
            })
            .collect();
        let name = name.trim();
        let preset = CustomEqPreset {
            id: if act_code == 0x01 { 0 } else { id },
            name: if name.is_empty() { "Custom".into() } else { name.to_string() },
            selected: true,
            min_db,
            max_db,
            bands,
        };
        self.send_cmd(CMD_SAVE_CUSTOM_EQ, &build_custom_eq_payload(act_code, &preset))
            .await?;
        tokio::time::sleep(Duration::from_millis(220)).await;
        self.send_cmd(CMD_QUERY_EQ_ALL, &[]).await?;
        tokio::time::sleep(Duration::from_millis(120)).await;
        self.send_cmd(CMD_QUERY_EQ, &[]).await?;
        Ok(format!("Custom EQ '{}' ({action}) sent.", preset.name))
    }

    pub async fn set_bass_wave(&self, level: i32) -> anyhow::Result<String> {
        let bw = self.snapshot().bass_wave;
        let clamped = level.clamp(bw.min.min(bw.max), bw.max.max(bw.min));
        self.send_cmd(CMD_SET_BASS_WAVE, &build_bass_wave_payload(bw.min, bw.max, clamped))
            .await?;
        tokio::time::sleep(Duration::from_millis(160)).await;
        self.send_cmd(CMD_QUERY_BASS_WAVE, &[]).await?;
        Ok(format!("BassWave level set to {clamped}"))
    }

    pub async fn set_feature(&self, id: u8, on: bool) -> anyhow::Result<String> {
        self.send_cmd(CMD_SET_FEATURE, &build_feature_payload(id, on))
            .await?;
        if id == 0x11 {
            tokio::time::sleep(Duration::from_millis(80)).await;
            self.send_cmd(CMD_DUAL_FOLLOWUP, &build_dual_followup_payload(on))
                .await?;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        self.send_cmd_seq(CMD_QUERY_STATUS, 0x00, &build_status_query_payload())
            .await?;
        Ok(format!(
            "Feature 0x{id:02X} set to {}",
            if on { "ON" } else { "OFF" }
        ))
    }

    pub async fn update_gesture(&self, dev: u8, act: u8, func: u8) -> anyhow::Result<String> {
        let current = self.snapshot().gestures;
        if current.is_empty() {
            anyhow::bail!("Gesture table not loaded from earbuds yet.");
        }
        let updated: Vec<GestureBinding> = current
            .into_iter()
            .map(|g| {
                if g.dev == dev && g.act == act && g.button != 0x06 {
                    GestureBinding { func, ..g }
                } else {
                    g
                }
            })
            .collect();
        self.send_cmd(CMD_SET_KEY_FUNCTION, &build_key_function_payload(&updated))
            .await?;
        tokio::time::sleep(Duration::from_millis(220)).await;
        self.send_cmd(CMD_QUERY_KEY_FUNCTION, &[]).await?;
        Ok("Gesture binding updated and verified.".into())
    }

    pub async fn run_fit_test(&self, on: bool) -> anyhow::Result<String> {
        self.send_cmd(CMD_FIT_TEST, &[u8::from(on)]).await?;
        if on {
            self.update_state(|s| {
                s.fit_test_summary = Some("Testing earbud seal (wear both buds)...".into())
            });
        }
        Ok(if on { "Fit test started." } else { "Fit test stopped." }.into())
    }

    pub async fn connect_paired_device(&self, mac: &str, connect: bool) -> anyhow::Result<String> {
        if let Some(bmp) = self.inner.bitmap.lock().unwrap().as_ref() {
            if !bmp.contains(&CMD_MULTI_CONNECT) {
                anyhow::bail!("This earbud firmware does not advertise remote host switching (0x0429) in its command bitmap.");
            }
        }
        let Some(payload) = build_multi_connect_payload(mac, connect) else {
            anyhow::bail!("Invalid MAC address.");
        };
        self.send_cmd(CMD_MULTI_CONNECT, &payload).await?;
        tokio::time::sleep(Duration::from_millis(350)).await;
        self.send_cmd(CMD_QUERY_DEVICES, &[]).await?;
        Ok(format!(
            "{} requested for {mac}.",
            if connect { "Connect" } else { "Disconnect" }
        ))
    }

    /// True when the buds advertised 0x0429 (C# UI showed connect/disconnect only then).
    fn host_switch_supported(&self) -> bool {
        self.inner
            .bitmap
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|b| b.contains(&CMD_MULTI_CONNECT))
    }

    fn apply_devices(&self, mut devs: Vec<PairedDeviceInfo>) -> usize {
        if !self.host_switch_supported() {
            for d in devs.iter_mut() {
                d.can_connect = false;
                d.can_disconnect = false;
            }
        }
        let n = devs.len();
        self.update_state(|s| s.paired_devices = devs);
        n
    }

    fn apply_anc(&self, anc: AncPacketInfo) {
        self.update_state(|s| match anc.kind {
            AncPacketKind::Mode => s.anc_mode = resolve_anc_mode_key(anc.mask),
            AncPacketKind::HoldCycle => {
                s.anc_hold_mask = Some(anc.mask);
                s.anc_hold_modes = hold_modes_from_mask(anc.mask);
            }
            AncPacketKind::SmartLevel => s.anc_smart_level = resolve_anc_mode_key(anc.mask),
        });
    }

    fn apply_features(&self, raw: std::collections::HashMap<u8, u8>) {
        self.update_state(|s| {
            for (id, val) in raw {
                s.features
                    .insert(feature_key(id), serde_json::Value::Bool(val != 0));
            }
        });
    }

    fn handle_push_event(&self, p: &[u8]) -> Option<String> {
        match *p.first()? {
            EVT_ANC => {
                let anc = parse_anc_data(p, 1)?;
                let s = format!("Push ANC {:?}: 0x{:X}", anc.kind, anc.mask);
                self.apply_anc(anc);
                Some(s)
            }
            EVT_GAME_MODE if p.len() >= 2 => {
                let on = p[1] != 0;
                self.update_state(|s| {
                    s.features
                        .insert("gameMode".into(), serde_json::Value::Bool(on));
                });
                Some(format!("Push GameMode: {}", if on { "ON" } else { "OFF" }))
            }
            EVT_DEVICES => {
                let devs = parse_devices(p, 1)?;
                let n = self.apply_devices(devs);
                Some(format!("Push Devices ({n})"))
            }
            EVT_FIT_TEST if p.len() >= 5 => {
                let side = |v: u8| {
                    if v == 1 {
                        "Good seal".to_string()
                    } else {
                        format!("Adjust ({v})")
                    }
                };
                let (l, r) = (side(p[2]), side(p[4]));
                let summary = format!("Left: {l} | Right: {r}");
                self.update_state(|s| s.fit_test_summary = Some(summary));
                Some(format!("Fit test: L={l}, R={r}"))
            }
            EVT_GESTURE if p.len() >= 5 => Some(format!(
                "Gesture tap event side={} act={} fn=0x{:02X}",
                p[1], p[3], p[4]
            )),
            _ => None,
        }
    }

    pub fn spawn_background(self) {
        tokio::spawn(async move {
            self.run_loop().await;
        });
    }

    async fn run_loop(self) {
        loop {
            #[cfg(windows)]
            {
                let connected = self.inner.client.lock().unwrap().is_some();
                if !connected {
                    if let Err(e) = self.try_auto_connect().await {
                        warn!("connect attempt: {e}");
                    }
                }
            }
            #[cfg(not(windows))]
            {
                self.update_state(|s| {
                    s.status_text =
                        "Hello Melody RFCOMM bridge requires Windows Bluetooth".into();
                });
            }
            let wait = if self.inner.manual_connect.load(Ordering::SeqCst) {
                400
            } else {
                2500
            };
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
    }

    #[cfg(windows)]
    async fn try_auto_connect(&self) -> anyhow::Result<()> {
        let paired = get_paired_devices();
        let target = self.inner.target_mac.lock().unwrap().clone();
        let manual = self.inner.manual_connect.swap(false, Ordering::SeqCst);

        let candidate = if let Some(mac) = target {
            paired
                .into_iter()
                .find(|d| d.mac.eq_ignore_ascii_case(&mac) && (d.connected || manual))
        } else {
            let mut connected: Vec<_> = paired.into_iter().filter(|d| d.connected).collect();
            connected.sort_by_key(|d| (d.has_vendor_service, is_likely_earbuds(&d.name)));
            connected
                .into_iter()
                .rev()
                .find(|d| d.has_vendor_service || is_likely_earbuds(&d.name))
        };

        let Some(candidate) = candidate else {
            self.update_state(|s| {
                s.connected = false;
                s.connecting = false;
                s.status_text = "Waiting for earbuds to connect over Windows Bluetooth".into();
            });
            return Ok(());
        };

        self.update_state(|s| {
            s.connecting = true;
            s.device_name = candidate.name.clone();
            s.device_mac = candidate.mac.clone();
            s.status_text = format!(
                "Connecting RFCOMM to {}... (close the earbuds app on your phone if open)",
                candidate.name
            );
            s.error_text = None;
        });

        let this = self.clone();
        let on_message = Arc::new(move |msg: OpoMessage, raw: Vec<u8>| {
            this.handle_message(msg, raw);
        });
        let this2 = self.clone();
        let on_disconnect = Arc::new(move |reason: String| {
            *this2.inner.client.lock().unwrap() = None;
            this2.update_state(|s| {
                s.connected = false;
                s.connecting = false;
                s.status_text = reason;
            });
        });

        let address = candidate.address;
        let name = candidate.name.clone();
        let mac = candidate.mac.clone();

        // Don't block the Tokio runtime with Winsock connect timeouts.
        let connect_result = tokio::task::spawn_blocking(move || {
            BtRfcommClient::connect(address, on_message, on_disconnect)
        })
        .await?;

        match connect_result {
            Ok(client) => {
                let via = match (client.connected_uuid, client.connected_channel) {
                    (Some(u), _) => format!("UUID {u}"),
                    (_, Some(ch)) => format!("channel {ch}"),
                    _ => "RFCOMM".into(),
                };
                *self.inner.client.lock().unwrap() = Some(client);
                self.update_state(|s| {
                    s.connected = true;
                    s.connecting = false;
                    s.device_name = name.clone();
                    s.device_mac = mac;
                    s.status_text = format!("Connected to {name} via {via}");
                    s.error_text = None;
                });
                let _ = self.send_cmd(CMD_HANDSHAKE, &[]).await;
                tokio::time::sleep(Duration::from_millis(120)).await;
                let _ = self.send_cmd(CMD_QUERY_PRODUCT_ID, &[]).await;
                tokio::time::sleep(Duration::from_millis(80)).await;
                let _ = self.send_cmd(CMD_QUERY_FIRMWARE, &[]).await;
                tokio::time::sleep(Duration::from_millis(80)).await;
                let _ = self.send_cmd(CMD_QUERY_BROADCAST, &[]).await;
                tokio::time::sleep(Duration::from_millis(120)).await;
                let _ = self.refresh_all().await;
            }
            Err(e) => {
                self.update_state(|s| {
                    s.connected = false;
                    s.connecting = false;
                    s.status_text = "Connection failed — close the earbuds app on your phone, keep the buds connected in Windows, then Connect again".into();
                    s.error_text = Some(e.to_string());
                });
            }
        }
        Ok(())
    }

    fn handle_message(&self, msg: OpoMessage, raw: Vec<u8>) {
        let summary = self.apply_message(&msg);
        self.log_packet("RX", msg.cmd, &raw, &summary);
    }

    fn apply_message(&self, msg: &OpoMessage) -> String {
        let p = &msg.payload;
        match msg.cmd {
            0x8103 => {
                if let Some(pid) = parse_product_id(p) {
                    let profile = catalog::resolve(Some(&pid));
                    self.update_state(|s| {
                        s.product_id = Some(pid.clone());
                        s.profile_meta = build_profile_meta(profile);
                    });
                    if catalog::is_known(Some(&pid)) {
                        format!("Product ID: {pid} ({})", profile.short_label)
                    } else {
                        format!(
                            "Product ID: {pid} (using {} profile fallback)",
                            profile.short_label
                        )
                    }
                } else {
                    "Invalid product ID".into()
                }
            }
            0x8105 => {
                if let Some(fw) = parse_firmware(p) {
                    self.update_state(|s| s.firmware = Some(fw.clone()));
                    format!("Firmware: {fw}")
                } else {
                    "Invalid firmware".into()
                }
            }
            0x8106 => {
                if let Some(bat) = parse_battery_payload(p, false) {
                    self.update_state(|s| {
                        if let Some(c) = bat.case.as_ref() {
                            s.last_known_case_percent = Some(c.level);
                        }
                        s.battery = Some(bat);
                    });
                    "Battery updated".into()
                } else {
                    "Bad battery".into()
                }
            }
            0x8109 => {
                if let Some(wear) = parse_wearing_payload(p, false) {
                    self.update_state(|s| {
                        s.left_wear_label = describe_wear_state(wear.left);
                        s.right_wear_label = describe_wear_state(wear.right);
                        s.case_wear_label = describe_wear_state(wear.case);
                        s.wear = Some(wear);
                    });
                    "Wear updated".into()
                } else {
                    "Bad wear".into()
                }
            }
            0x810C => {
                match (p.first() == Some(&0x00)).then(|| parse_anc_data(p, 1)).flatten() {
                    Some(anc) => {
                        let s = format!("ANC {:?}: 0x{:X}", anc.kind, anc.mask);
                        self.apply_anc(anc);
                        s
                    }
                    None => "ANC reply".into(),
                }
            }
            0x810F | PUSH_EQ => {
                let idx = if msg.cmd == 0x810F { 1 } else { 0 };
                if msg.cmd == 0x810F && (p.len() < 2 || p[0] != 0x00) {
                    "EQ query err".into()
                } else if p.len() > idx {
                    let eq = p[idx] as i32;
                    self.update_state(|s| s.active_eq_id = Some(eq));
                    format!("Active EQ ID: {eq}")
                } else {
                    "EQ empty".into()
                }
            }
            0x8100 => {
                if let Some(bmp) = parse_bitmap(p) {
                    let hex = p[1..]
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let mut cmds: Vec<u16> = bmp.iter().copied().collect();
                    cmds.sort_unstable();
                    let count = cmds.len();
                    let switch_ok = bmp.contains(&CMD_MULTI_CONNECT);
                    *self.inner.bitmap.lock().unwrap() = Some(bmp);
                    self.update_state(|s| {
                        s.bitmap_hex = Some(hex);
                        s.supported_commands =
                            cmds.iter().map(|c| format!("0x{c:04X}")).collect();
                        if !switch_ok {
                            for d in s.paired_devices.iter_mut() {
                                d.can_connect = false;
                                d.can_disconnect = false;
                            }
                        }
                    });
                    format!("Supported bitmap ({count} cmds)")
                } else {
                    "Malformed bitmap".into()
                }
            }
            0x8200 => {
                if p.len() >= 2 && p[0] == 0x00 {
                    let n = (p[1] as usize).min(p.len() - 2);
                    let offered: Vec<u8> = p[2..2 + n].to_vec();
                    let (fit, pnc) = {
                        let b = self.inner.bitmap.lock().unwrap();
                        let has = |c: u16| b.as_ref().is_some_and(|s| s.contains(&c));
                        (has(CMD_FIT_TEST), has(CMD_PERSONAL_NOISE))
                    };
                    let mut want = vec![0x01u8, 0x02, 0x03];
                    if fit {
                        want.push(0x04);
                    }
                    if pnc {
                        want.push(0x0B);
                    }
                    let mut ids: Vec<u8> = want
                        .into_iter()
                        .filter(|x| offered.is_empty() || offered.contains(x))
                        .collect();
                    if ids.is_empty() {
                        ids = vec![0x01, 0x02];
                    }
                    let mut reg = vec![ids.len() as u8];
                    reg.extend_from_slice(&ids);
                    let seq = self.next_seq();
                    let _ = self.send_now(CMD_REGISTER_NOTIFY, seq, &reg);
                    format!(
                        "Offered events: {}",
                        offered
                            .iter()
                            .map(|x| format!("{x:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                } else {
                    "Offered events empty".into()
                }
            }
            0x810D => match parse_features(p, true) {
                Some(feat) => {
                    let n = feat.len();
                    self.apply_features(feat);
                    format!("Features ({n} switches)")
                }
                None => "Features invalid".into(),
            },
            PUSH_FEATURE => match parse_features(p, false) {
                Some(feat) => {
                    let n = feat.len();
                    self.apply_features(feat);
                    format!("Feature push ({n})")
                }
                None => "Feature push".into(),
            },
            0x8122 | PUSH_CUSTOM_EQ => match parse_custom_eq_list(p, msg.cmd == 0x8122) {
                Some(list) => {
                    let n = list.len();
                    self.update_state(|s| {
                        if let Some(sel) = list.iter().find(|x| x.selected) {
                            s.active_eq_id = Some(sel.id as i32);
                        }
                        s.custom_eqs = list;
                    });
                    format!("Custom EQs: {n}")
                }
                None => "Custom EQ parse error".into(),
            },
            0x8112 => {
                match (p.len() > 1 && p[0] == 0x00)
                    .then(|| parse_devices(p, 1))
                    .flatten()
                {
                    Some(devs) => {
                        let n = self.apply_devices(devs);
                        format!("Paired devices: {n}")
                    }
                    None => "Devices invalid".into(),
                }
            }
            0x8124 => {
                if let Some(bw) = parse_bass_wave(p) {
                    self.update_state(|s| s.bass_wave = bw);
                    "BassWave updated".into()
                } else {
                    "Bad BassWave".into()
                }
            }
            0x8108 => {
                if let Some(keys) = parse_key_functions(p) {
                    self.update_state(|s| s.gestures = keys);
                    "Gestures updated".into()
                } else {
                    "Bad gestures".into()
                }
            }
            0x0204 if !p.is_empty() && p[0] == EVT_BATTERY => {
                if let Some(bat) = parse_battery_payload(p, true) {
                    self.update_state(|s| s.battery = Some(bat));
                    "Battery push".into()
                } else {
                    "Bad battery push".into()
                }
            }
            0x0204 if !p.is_empty() && p[0] == EVT_WEARING => {
                if let Some(wear) = parse_wearing_payload(p, true) {
                    self.update_state(|s| {
                        s.left_wear_label = describe_wear_state(wear.left);
                        s.right_wear_label = describe_wear_state(wear.right);
                        s.case_wear_label = describe_wear_state(wear.case);
                        s.wear = Some(wear);
                    });
                    "Wear push".into()
                } else {
                    "Bad wear push".into()
                }
            }
            0x0204 => self.handle_push_event(p).unwrap_or_else(|| {
                format!("Push 0x{:02X} ({}B)", p.first().copied().unwrap_or(0), p.len())
            }),
            c if (c & 0xFF00) == 0x8400 && !p.is_empty() => {
                let origin = c & 0x7FFF;
                let status = p[0];
                if origin == CMD_SET_ANC && status == 0x0E {
                    self.update_state(|s| {
                        s.error_text =
                            Some("Put at least one earbud in your ear to switch ANC modes.".into())
                    });
                    "Write 0x0404 refused (0x0E: not worn)".into()
                } else {
                    self.update_state(|s| {
                        s.error_text = (status != 0x00).then(|| {
                            format!("Earbuds rejected command 0x{origin:04X} (status 0x{status:02X}).")
                        })
                    });
                    format!("Ack 0x{origin:04X}: status=0x{status:02X}")
                }
            }
            0x0500 => {
                #[cfg(windows)]
                {
                    let reply = build_time_sync_reply(
                        msg,
                        chrono::Utc::now().timestamp(),
                    );
                    if let Ok(c) = self.inner.client.lock() {
                        if let Some(client) = c.as_ref() {
                            let _ = client.send_message(&reply);
                        }
                    }
                }
                "Time sync reply".into()
            }
            other => format!("Unhandled 0x{other:04X}"),
        }
    }
}

fn is_likely_earbuds(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("buds") || n.contains("enco") || n.contains("tws")
}
