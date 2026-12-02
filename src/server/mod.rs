//! Localhost Axum HTTP + WebSocket API (compatible with the Hello Melody / upstream UI).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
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
        .route("/api/eq/preset", post(api_eq_preset))
        .route("/api/find", post(api_find))
        .route("/api/raw", post(api_raw))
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
    match st.session.set_anc(&req.mode).await {
        Ok(message) => Json(json!({ "ok": true, "message": message })),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
}

async fn api_eq_preset(
    State(st): State<AppState>,
    Json(req): Json<EqPresetReq>,
) -> impl IntoResponse {
    match st.session.set_eq_preset(req.id).await {
        Ok(message) => Json(json!({ "ok": true, "message": message })),
        Err(e) => Json(json!({ "ok": false, "message": e.to_string() })),
    }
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
