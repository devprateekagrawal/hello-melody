//! Winsock AF_BTH RFCOMM client for OPOv1 earbuds.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use anyhow::{anyhow, Result};
use uuid::Uuid;
use windows::core::GUID;
use windows::Win32::Networking::WinSock::{
    closesocket, connect, recv, send, setsockopt, socket, WSAStartup, INVALID_SOCKET,
    SEND_RECV_FLAGS, SOCKADDR, SOCKET, SOCK_STREAM, SOL_SOCKET, SO_SNDTIMEO, WSADATA,
};

use crate::protocol::codec::{SPP_UUID_FALLBACK, SPP_UUID_PLAIN, SPP_UUID_PRIMARY};
use crate::protocol::wire::{OpoMessage, OpoPacketFramer};

/// Winsock AF_BTH (not always exported by the windows crate).
const AF_BTH: i32 = 32;
const BTHPROTO_RFCOMM: i32 = 3;
const SOCKADDR_BTH_SIZE: i32 = 30;

#[repr(C)]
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
}

impl BtRfcommClient {
    pub fn connect(
        bt_address: u64,
        on_message: Arc<dyn Fn(OpoMessage, Vec<u8>) + Send + Sync>,
        on_disconnect: Arc<dyn Fn(String) + Send + Sync>,
    ) -> Result<Self> {
        unsafe {
            let mut data = WSADATA::default();
            let wsa = WSAStartup(0x0202, &mut data);
            if wsa != 0 {
                return Err(anyhow!("WSAStartup failed: {wsa}"));
            }
        }

        let candidates = [SPP_UUID_FALLBACK, SPP_UUID_PRIMARY, SPP_UUID_PLAIN];
        let mut last_err = None;
        for uuid in candidates {
            match try_connect(bt_address, uuid) {
                Ok(sock) => {
                    let (stop_tx, stop_rx) = mpsc::channel();
                    let on_message2 = on_message.clone();
                    let on_disconnect2 = on_disconnect.clone();
                    let reader = thread::spawn(move || {
                        reader_loop(sock, stop_rx, on_message2, on_disconnect2);
                    });
                    return Ok(Self {
                        sock,
                        reader: Some(reader),
                        stop_tx: Some(stop_tx),
                        connected_uuid: Some(uuid),
                    });
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("RFCOMM connect failed")))
    }

    pub fn send_raw(&self, data: &[u8]) -> Result<()> {
        unsafe {
            let mut offset = 0;
            while offset < data.len() {
                let n = send(self.sock, &data[offset..], SEND_RECV_FLAGS(0));
                if n <= 0 {
                    return Err(anyhow!("RFCOMM send failed"));
                }
                offset += n as usize;
            }
        }
        Ok(())
    }

    pub fn send_message(&self, msg: &OpoMessage) -> Result<()> {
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
            let _ = h.join();
        }
    }
}

fn try_connect(bt_address: u64, service: Uuid) -> Result<SOCKET> {
    unsafe {
        let sock = socket(AF_BTH, SOCK_STREAM, BTHPROTO_RFCOMM)
            .map_err(|e| anyhow!("socket(AF_BTH) failed: {e}"))?;
        if sock == INVALID_SOCKET {
            return Err(anyhow!("socket(AF_BTH) returned INVALID_SOCKET"));
        }

        let timeout_ms: u32 = 2500;
        let _ = setsockopt(
            sock,
            SOL_SOCKET,
            SO_SNDTIMEO,
            Some(std::slice::from_raw_parts(
                (&timeout_ms as *const u32).cast::<u8>(),
                4,
            )),
        );

        let sa = SockAddrBth {
            address_family: AF_BTH as u16,
            bt_addr: bt_address,
            service_class_id: GUID::from_u128(service.as_u128()),
            port: 0,
        };

        let rc = connect(
            sock,
            (&sa as *const SockAddrBth).cast::<SOCKADDR>(),
            SOCKADDR_BTH_SIZE,
        );
        if rc != 0 {
            let _ = closesocket(sock);
            return Err(anyhow!("connect RFCOMM uuid {service} failed"));
        }
        Ok(sock)
    }
}

fn reader_loop(
    sock: SOCKET,
    stop_rx: Receiver<()>,
    on_message: Arc<dyn Fn(OpoMessage, Vec<u8>) + Send + Sync>,
    on_disconnect: Arc<dyn Fn(String) + Send + Sync>,
) {
    let mut framer = OpoPacketFramer::new();
    let mut buf = [0u8; 4096];
    loop {
        if stop_rx.try_recv().is_ok() {
            break;
        }
        let n = unsafe { recv(sock, &mut buf, SEND_RECV_FLAGS(0)) };
        if n <= 0 {
            on_disconnect("Connection closed by earbuds".into());
            break;
        }
        for frame in framer.push(&buf[..n as usize]) {
            on_message(frame.message, frame.raw_frame);
        }
    }
}
