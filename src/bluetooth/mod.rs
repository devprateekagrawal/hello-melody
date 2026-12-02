//! Windows Bluetooth Classic discovery + RFCOMM client.

#[cfg(windows)]
mod discovery;
#[cfg(windows)]
mod rfcomm;

#[cfg(windows)]
pub use discovery::{format_mac, get_paired_devices, parse_mac, BtPairedDevice};
#[cfg(windows)]
pub use rfcomm::BtRfcommClient;

#[cfg(not(windows))]
#[derive(Debug, Clone)]
pub struct BtPairedDevice {
    pub address: u64,
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub has_vendor_service: bool,
}

#[cfg(not(windows))]
pub fn get_paired_devices() -> Vec<BtPairedDevice> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn format_mac(address: u64) -> String {
    let b = address.to_le_bytes();
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[5], b[4], b[3], b[2], b[1], b[0]
    )
}

#[cfg(not(windows))]
pub fn parse_mac(mac: &str) -> anyhow::Result<u64> {
    let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    Ok(u64::from_str_radix(&hex, 16)?)
}
