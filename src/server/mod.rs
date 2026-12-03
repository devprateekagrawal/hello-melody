//! Localhost Axum HTTP + WebSocket API (compatible with the Hello Melody / upstream UI).

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::json;
use tower_http::services::ServeDir;
use tracing::info;

use crate::session::SessionHandle;

#[derive(Clone)]
pub struct AppState {
    pub session: SessionHandle,
}

#[derive(Deserialize)]
pub struct ConnectReq {
    pub mac: Option<String>,
}

#[derive(Deserialize)]
pub struct AncReq {
    pub mode: String,
}

#[derive(Deserialize)]
pub struct EqPresetReq {
    pub id: i32,
}

#[derive(Deserialize)]
pub struct ToggleReq {
    pub on: bool,
}

#[derive(Deserialize)]
pub struct AncHoldReq {
    #[serde(default)]
    pub modes: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct CustomEqReq {
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub id: u8,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub gains: Option<Vec<i32>>,
}

#[derive(Deserialize)]
pub struct BassWaveReq {
    #[serde(default)]
    pub level: i32,
}

#[derive(Deserialize)]
pub struct FeatureReq {
    #[serde(default)]
    pub id: u8,
    #[serde(default)]
    pub on: bool,
}

#[derive(Deserialize)]
pub struct GestureReq {
    #[serde(default)]
    pub dev: u8,
    #[serde(default)]
    pub act: u8,
    #[serde(default)]
    pub func: u8,
}

#[derive(Deserialize)]
pub struct DualConnectReq {
    #[serde(default)]
    pub mac: String,
    #[serde(default)]
    pub connect: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSplitReq {
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub pid: u32,
    #[serde(default)]
    pub process_name: Option<String>,
    pub mode: String,
}

#[derive(Deserialize)]
pub struct RawReq {
    pub cmd: String,
    #[serde(default, rename = "payloadHex")]
    pub payload_hex: String,
}

pub async fn serve(session: SessionHandle, wwwroot: PathBuf, port: u16) -> anyhow::Result<()> {
    let state = AppState { session };
    let app = Router::new()
        .route("/api/state", get(api_state))
        .route("/api/devices", get(api_devices))
        .route("/api/connect", post(api_connect))
        .route("/api/disconnect", post(api_disconnect))
        .route("/api/refresh", post(api_refresh))
        .route("/api/anc", post(api_anc))
        .route("/api/anc-hold", post(api_anc_hold))
        .route("/api/eq/preset", post(api_eq_preset))
        .route("/api/eq/custom", post(api_eq_custom))
        .route("/api/basswave", post(api_basswave))
        .route("/api/feature", post(api_feature))
        .route("/api/gestures", post(api_gestures))
        .route("/api/fit-test", post(api_fit_test))
        .route("/api/dual/connect", post(api_dual_connect))
        .route("/api/find", post(api_find))
        .route("/api/raw", post(api_raw))
        .route("/api/audio/sessions", get(api_audio_sessions))
        .route("/api/audio/split", post(api_audio_split))
        .route("/api/audio/reset", post(api_audio_reset))
        .route("/api/update", get(api_update_status))
        .route("/api/update/check", post(api_update_check))
        .route("/api/update/install", post(api_update_install))
        .route("/ws", get(ws_handler))
        .fallback_service(ServeDir::new(wwwroot))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    info!("Hello Melody listening on http://{addr}");
    info!("Credit: started from XYRDO/oneminus-buds — Rust rewrite with additional work");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn api_state(State(st): State<AppState>) -> impl IntoResponse {
    Json(st.session.snapshot())
}

async fn api_devices(State(st): State<AppState>) -> impl IntoResponse {
    let devices: Vec<_> = st
        .session
        .paired_devices()
        .into_iter()
        .map(|d| {
            json!({
                "address": d.address,
                "mac": d.mac,
                "name": d.name,
                "connected": d.connected,
                "hasVendorService": d.has_vendor_service
            })
        })
        .collect();
    Json(devices)
}

async fn api_connect(
    State(st): State<AppState>,
    Json(req): Json<ConnectReq>,
) -> impl IntoResponse {
    st.session.request_connect(req.mac);
    Json(json!({ "ok": true, "message": "Connect requested" }))
}

async fn api_disconnect(State(st): State<AppState>) -> impl IntoResponse {
    st.session.request_disconnect();
    Json(json!({ "ok": true, "message": "Disconnected" }))
}

async fn api_refresh(State(st): State<AppState>) -> impl IntoResponse {
    match st.session.refresh_all().await {
        Ok(()) => Json(json!({ "ok": true, "message": "Refresh sent" })),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

async fn api_anc(State(st): State<AppState>, Json(req): Json<AncReq>) -> impl IntoResponse {
    reply(st.session.set_anc(&req.mode).await)
}

async fn api_eq_preset(
    State(st): State<AppState>,
    Json(req): Json<EqPresetReq>,
) -> impl IntoResponse {
    reply(st.session.set_eq_preset(req.id).await)
}

/// `{ ok, message }`, 400 on failure (C# Results.BadRequest).
fn reply(result: anyhow::Result<String>) -> (StatusCode, Json<serde_json::Value>) {
    match result {
        Ok(message) => (StatusCode::OK, Json(json!({ "ok": true, "message": message }))),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "message": e.to_string() })),
        ),
    }
}

async fn api_anc_hold(
    State(st): State<AppState>,
    Json(req): Json<AncHoldReq>,
) -> impl IntoResponse {
    reply(st.session.set_anc_hold(req.modes.unwrap_or_default()).await)
}

async fn api_eq_custom(
    State(st): State<AppState>,
    Json(req): Json<CustomEqReq>,
) -> impl IntoResponse {
    let action = req.action.unwrap_or_else(|| "save".into());
    let name = req.name.unwrap_or_else(|| "Custom".into());
    let gains = req.gains.unwrap_or_default();
    reply(st.session.save_custom_eq(&action, req.id, &name, &gains).await)
}

async fn api_basswave(
    State(st): State<AppState>,
    Json(req): Json<BassWaveReq>,
) -> impl IntoResponse {
    reply(st.session.set_bass_wave(req.level).await)
}

async fn api_feature(
    State(st): State<AppState>,
    Json(req): Json<FeatureReq>,
) -> impl IntoResponse {
    reply(st.session.set_feature(req.id, req.on).await)
}

async fn api_gestures(
    State(st): State<AppState>,
    Json(req): Json<GestureReq>,
) -> impl IntoResponse {
    reply(st.session.update_gesture(req.dev, req.act, req.func).await)
}

async fn api_fit_test(
    State(st): State<AppState>,
    Json(req): Json<ToggleReq>,
) -> impl IntoResponse {
    reply(st.session.run_fit_test(req.on).await)
}

async fn api_dual_connect(
    State(st): State<AppState>,
    Json(req): Json<DualConnectReq>,
) -> impl IntoResponse {
    reply(st.session.connect_paired_device(&req.mac, req.connect).await)
}

async fn api_find(State(st): State<AppState>, Json(req): Json<ToggleReq>) -> impl IntoResponse {
    let payload = [u8::from(req.on)];
    match st.session.send_cmd(crate::protocol::codec::CMD_FIND_BUDS, &payload).await {
        Ok(()) => {
            st.session.update_find_ring(req.on);
            Json(json!({ "ok": true, "message": if req.on { "Find buds ON" } else { "Find buds OFF" } }))
        }
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

async fn api_raw(State(st): State<AppState>, Json(req): Json<RawReq>) -> impl IntoResponse {
    let cmd = match u16::from_str_radix(req.cmd.trim_start_matches("0x").trim(), 16) {
        Ok(c) => c,
        Err(_) => return Json(json!({ "ok": false, "message": "Bad cmd" })),
    };
    if crate::protocol::codec::is_ota_command(cmd) {
        return Json(json!({ "ok": false, "message": "OTA 0x03xx blocked" }));
    }
    let payload = parse_hex_bytes(&req.payload_hex);
    match st.session.send_cmd(cmd, &payload).await {
        Ok(()) => Json(json!({ "ok": true, "message": "Raw frame sent" })),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

// Per-app Ear Splitter (WASAPI). The audio calls block on COM, so run them off the async runtime.
async fn api_audio_sessions() -> impl IntoResponse {
    match tokio::task::spawn_blocking(crate::audio::get_active_sessions).await {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "supported": false, "error": e.to_string(), "sessions": [] })),
        ),
    }
}

fn audio_reply(r: Result<(bool, String, serde_json::Value), tokio::task::JoinError>) -> (StatusCode, Json<serde_json::Value>) {
    match r {
        Ok((ok, message, data)) => (
            if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST },
            Json(json!({ "ok": ok, "message": message, "data": data })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "message": e.to_string() })),
        ),
    }
}

async fn api_audio_split(Json(req): Json<AudioSplitReq>) -> impl IntoResponse {
    audio_reply(
        tokio::task::spawn_blocking(move || {
            crate::audio::set_app_channel_mode(req.key.as_deref(), req.pid, req.process_name.as_deref(), &req.mode)
        })
        .await,
    )
}

async fn api_audio_reset() -> impl IntoResponse {
    // Reset always answers 200, like the C# bridge.
    let (_, body) = audio_reply(tokio::task::spawn_blocking(crate::audio::reset_all_to_both).await);
    (StatusCode::OK, body)
}

// Hello Melody app update check (GitHub releases). Install never downloads: it points at the release page.
async fn api_update_status() -> impl IntoResponse {
    Json(crate::update::status())
}

async fn api_update_check() -> impl IntoResponse {
    Json(crate::update::check().await)
}

async fn api_update_install() -> impl IntoResponse {
    let (ok, message) = crate::update::install().await;
    (
        if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST },
        Json(json!({ "ok": ok, "message": message })),
    )
}

fn parse_hex_bytes(s: &str) -> Vec<u8> {
    let cleaned: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..cleaned.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(cleaned.get(i..i + 2)?, 16).ok())
        .collect()
}

async fn ws_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| ws_loop(socket, st))
}

async fn ws_loop(socket: WebSocket, st: AppState) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = st.session.subscribe();

    // initial state
    if let Ok(text) = serde_json::to_string(&json!({
        "type": "state",
        "data": st.session.snapshot()
    })) {
        let _ = sink.send(Message::Text(text.into())).await;
    }

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(v) => {
                        if let Ok(text) = serde_json::to_string(&v) {
                            if sink.send(Message::Text(text.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            incoming = stream.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(p))) => {
                        let _ = sink.send(Message::Pong(p)).await;
                    }
                    _ => {}
                }
            }
        }
    }
}
