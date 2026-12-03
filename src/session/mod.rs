//! Buds session: connect loop, init queries, state broadcast.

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
        self.send_cmd(CMD_QUERY_BATTERY, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_WEARING, &[]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_ANC, &[0x01, 0x01]).await?;
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.send_cmd(CMD_QUERY_STATUS, &[0x05, 0x04, 0x0B, 0x0C, 0x11, 0x18, 0x06, 0x1B, 0x1D])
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
                "Connecting RFCOMM to {}... (close HeyMelody on phone if open)",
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
                    s.status_text = "Connection failed — close HeyMelody on phone, keep buds connected in Windows, then Connect again".into();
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
                if let Some(anc) = parse_anc_data(p, 0) {
                    match anc.kind {
                        AncPacketKind::Mode => {
                            let key = resolve_anc_mode_key(anc.mask);
                            self.update_state(|s| s.anc_mode = key.clone());
                            format!("ANC mode {:?}", key)
                        }
                        AncPacketKind::HoldCycle => {
                            self.update_state(|s| s.anc_hold_mask = Some(anc.mask));
                            format!("ANC hold 0x{:X}", anc.mask)
                        }
                        AncPacketKind::SmartLevel => "ANC smart level".into(),
                    }
                } else {
                    "Bad ANC".into()
                }
            }
            0x810F => {
                if p.len() > 1 {
                    let eq = p[1] as i32;
                    self.update_state(|s| s.active_eq_id = Some(eq));
                    format!("Active EQ ID: {eq}")
                } else {
                    "Bad EQ".into()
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
