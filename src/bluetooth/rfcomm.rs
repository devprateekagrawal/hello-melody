//! Winsock AF_BTH RFCOMM client for OPOv1 earbuds.
//!
//! SOCKADDR_BTH must be packed (address at offset 2), matching .NET SocketAddress layout.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use anyhow::{anyhow, Result};
use tracing::{debug, warn};
use uuid::Uuid;
use windows::core::GUID;
use windows::Win32::Networking::WinSock::{
    closesocket, connect, recv, send, setsockopt, socket, WSAGetLastError, WSAStartup,
    INVALID_SOCKET, SEND_RECV_FLAGS, SOCKADDR, SOCKET, SOCK_STREAM, SOL_SOCKET, SO_RCVTIMEO,
    SO_SNDTIMEO, WSADATA,
};

/// Winsock AF_BTH (not always exported by the windows crate).
const AF_BTH: i32 = 32;
const BTHPROTO_RFCOMM: i32 = 3;
const SOCKADDR_BTH_SIZE: i32 = 30;
/// BT_PORT_ANY — let SDP / channel selection resolve the port.
const BT_PORT_ANY: u32 = 0;
/// Winsock WSAETIMEDOUT (receive timeout elapsed).
const WSAETIMEDOUT: i32 = 10060;

#[repr(C, packed)]
struct SockAddrBth {
    address_family: u16,
    bt_addr: u64,
    service_class_id: GUID,
    port: u32,
}

pub struct BtRfcommClient {
    sock: SOCKET,
    reader: Option<JoinHandle<()>>,
    stop_tx: Option<Sender<()>>,
    pub connected_uuid: Option<Uuid>,
    pub connected_channel: Option<u32>,
}

impl BtRfcommClient {
    pub fn connect(
        bt_address: u64,
        on_message: Arc<dyn Fn(crate::protocol::wire::OpoMessage, Vec<u8>) + Send + Sync>,
        on_disconnect: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<Self> {
        unsafe {
            let mut data = WSADATA::default();
            let wsa = WSAStartup(0x0202, &mut data);
            if wsa != 0 {
                return Err(anyhow!("WSAStartup failed: {wsa}"));
            }
        }

        let service_uuids = [
            crate::protocol::codec::SPP_UUID_FALLBACK, // 0000079A-… enco link
            crate::protocol::codec::SPP_UUID_PRIMARY,  // 00001107-…
            crate::protocol::codec::SPP_UUID_PLAIN,    // 00001101-… standard SPP
        ];

        let mut errors = Vec::new();

        // 1) UUID / SDP based connect (same strategy as OneMinus + Buds C#)
        for uuid in service_uuids {
            match try_connect_uuid(bt_address, uuid) {
                Ok(sock) => {
                    return Ok(finish_client(sock, Some(uuid), None, on_message, on_disconnect));
                }
                Err(e) => {
                    warn!("RFCOMM UUID {uuid} failed: {e}");
                    errors.push(format!("uuid {uuid}: {e}"));
                }
            }
        }

        // 2) Short channel probe (Buds 4 / HeyMelody commonly use 15 or 12)
        for ch in [15u32, 12, 13, 14, 11, 5, 1, 2, 3, 4, 6, 7, 8, 9, 10] {
            match try_connect_channel(bt_address, ch) {
                Ok(sock) => {
                    return Ok(finish_client(
                        sock,
                        None,
                        Some(ch),
                        on_message,
                        on_disconnect,
                    ));
                }
                Err(e) => {
                    debug!("RFCOMM channel {ch} failed: {e}");
                    if matches!(ch, 15 | 12 | 13) {
                        errors.push(format!("channel {ch}: {e}"));
                    }
                }
            }
        }

        Err(anyhow!(
            "RFCOMM connect failed for {:012X}. Tried vendor UUIDs + channels. Last errors: {}",
            bt_address,
            errors.join(" | ")
        ))
    }

    pub fn send_raw(&self, data: &[u8]) -> Result<()> {
        unsafe {
            let mut offset = 0;
            while offset < data.len() {
                let n = send(self.sock, &data[offset..], SEND_RECV_FLAGS(0));
                if n <= 0 {
                    return Err(anyhow!("RFCOMM send failed (WSA {})", wsa_err()));
                }
                offset += n as usize;
            }
        }
        Ok(())
    }

    pub fn send_message(&self, msg: &crate::protocol::wire::OpoMessage) -> Result<()> {
        for frame in crate::protocol::wire::encode(msg, crate::protocol::wire::DEFAULT_BUDGET) {
            self.send_raw(&frame)?;
        }
        Ok(())
    }
}

impl Drop for BtRfcommClient {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        unsafe {
            let _ = closesocket(self.sock);
        }
        if let Some(h) = self.reader.take() {
            // on_disconnect runs on the reader thread and may drop the client;
            // joining our own thread would hang forever.
            if h.thread().id() != thread::current().id() {
                let _ = h.join();
            }
        }
    }
}

fn finish_client(
    sock: SOCKET,
    uuid: Option<Uuid>,
    channel: Option<u32>,
    on_message: Arc<dyn Fn(crate::protocol::wire::OpoMessage, Vec<u8>) + Send + Sync>,
    on_disconnect: Arc<dyn Fn(String) + Send + Sync>,
) -> BtRfcommClient {
    let (stop_tx, stop_rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        reader_loop(sock, stop_rx, on_message, on_disconnect);
    });
    BtRfcommClient {
        sock,
        reader: Some(reader),
        stop_tx: Some(stop_tx),
        connected_uuid: uuid,
        connected_channel: channel,
    }
}

fn guid_from_uuid(u: Uuid) -> GUID {
    // Match Windows / .NET Guid byte layout (same as Guid.ToByteArray()).
    let b = u.as_bytes();
    GUID {
        data1: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
        data2: u16::from_be_bytes([b[4], b[5]]),
        data3: u16::from_be_bytes([b[6], b[7]]),
        data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
    }
}

fn try_connect_uuid(bt_address: u64, service: Uuid) -> Result<SOCKET> {
    let sa = SockAddrBth {
        address_family: AF_BTH as u16,
        bt_addr: bt_address,
        service_class_id: guid_from_uuid(service),
        port: BT_PORT_ANY,
    };
    connect_sockaddr(bt_address, &sa)
}

fn try_connect_channel(bt_address: u64, channel: u32) -> Result<SOCKET> {
    let sa = SockAddrBth {
        address_family: AF_BTH as u16,
        bt_addr: bt_address,
        service_class_id: GUID::zeroed(),
        port: channel,
    };
    connect_sockaddr(bt_address, &sa)
}

fn connect_sockaddr(bt_address: u64, sa: &SockAddrBth) -> Result<SOCKET> {
    unsafe {
        let sock = socket(AF_BTH, SOCK_STREAM, BTHPROTO_RFCOMM)
            .map_err(|e| anyhow!("socket(AF_BTH) failed: {e}"))?;
        if sock == INVALID_SOCKET {
            return Err(anyhow!("socket(AF_BTH) returned INVALID_SOCKET"));
        }

        set_timeouts(sock);

        // Ensure packed size matches Winsock expectation (30 bytes).
        debug_assert_eq!(std::mem::size_of::<SockAddrBth>(), 30);

        let rc = connect(
            sock,
            (sa as *const SockAddrBth).cast::<SOCKADDR>(),
            SOCKADDR_BTH_SIZE,
        );
        if rc != 0 {
            let err = wsa_err();
            let _ = closesocket(sock);
            return Err(anyhow!(
                "connect failed for {:012X} (WSA {err})",
                bt_address
            ));
        }
        Ok(sock)
    }
}

fn set_timeouts(sock: SOCKET) {
    unsafe {
        let timeout_ms: u32 = 2500;
        let bytes = std::slice::from_raw_parts((&timeout_ms as *const u32).cast::<u8>(), 4);
        let _ = setsockopt(sock, SOL_SOCKET, SO_SNDTIMEO, Some(bytes));
        let _ = setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, Some(bytes));
    }
}

fn wsa_err() -> i32 {
    unsafe { WSAGetLastError().0 }
}

fn reader_loop(
    sock: SOCKET,
    stop_rx: Receiver<()>,
    on_message: Arc<dyn Fn(crate::protocol::wire::OpoMessage, Vec<u8>) + Send + Sync>,
    on_disconnect: Arc<dyn Fn(String) + Send + Sync>,
) {
    let mut framer = crate::protocol::wire::OpoPacketFramer::new();
    let mut buf = [0u8; 4096];
    loop {
        if stop_rx.try_recv().is_ok() {
            break;
        }
        let n = unsafe { recv(sock, &mut buf, SEND_RECV_FLAGS(0)) };
        if n < 0 && wsa_err() == WSAETIMEDOUT {
            // SO_RCVTIMEO elapsed with no data: buds are idle, not gone.
            continue;
        }
        if n <= 0 {
            on_disconnect("Connection closed by earbuds".into());
            break;
        }
        for frame in framer.push(&buf[..n as usize]) {
            on_message(frame.message, frame.raw_frame);
        }
    }
}
