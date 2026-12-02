//! Enumerate paired Windows Bluetooth Classic devices (bthprops).

use windows::core::GUID;
use windows::Win32::Devices::Bluetooth::{
    BluetoothEnumerateInstalledServices, BluetoothFindDeviceClose, BluetoothFindFirstDevice,
    BluetoothFindNextDevice, BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
};
use windows::Win32::Foundation::ERROR_SUCCESS;

use crate::protocol::codec::{SPP_UUID_FALLBACK, SPP_UUID_PRIMARY};

#[derive(Debug, Clone)]
pub struct BtPairedDevice {
    pub address: u64,
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub has_vendor_service: bool,
}

pub fn format_mac(address: u64) -> String {
    let b = address.to_le_bytes();
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[5], b[4], b[3], b[2], b[1], b[0]
    )
}

pub fn parse_mac(mac: &str) -> anyhow::Result<u64> {
    let hex: String = mac.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    Ok(u64::from_str_radix(&hex, 16)?)
}

fn bt_addr_u64(addr: windows::Win32::Devices::Bluetooth::BLUETOOTH_ADDRESS) -> u64 {
    unsafe { addr.Anonymous.ullLong }
}

fn vendor_guids() -> [GUID; 2] {
    [
        GUID::from_u128(SPP_UUID_FALLBACK.as_u128()),
        GUID::from_u128(SPP_UUID_PRIMARY.as_u128()),
    ]
}

pub fn get_paired_devices() -> Vec<BtPairedDevice> {
    let mut list = Vec::new();
    unsafe {
        let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: true.into(),
            fReturnRemembered: true.into(),
            fReturnUnknown: false.into(),
            fReturnConnected: true.into(),
            fIssueInquiry: false.into(),
            cTimeoutMultiplier: 0,
            hRadio: Default::default(),
        };
        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };

        let Ok(handle) = BluetoothFindFirstDevice(&search, &mut info) else {
            return list;
        };

        let vendors = vendor_guids();
        loop {
            let mut has_vendor = false;
            let mut guids = [GUID::default(); 32];
            let mut count = guids.len() as u32;
            let status = BluetoothEnumerateInstalledServices(
                None,
                &info,
                &mut count,
                Some(guids.as_mut_ptr()),
            );
            if status == ERROR_SUCCESS.0 {
                let n = (count as usize).min(guids.len());
                for g in &guids[..n] {
                    if vendors.iter().any(|v| v == g) {
                        has_vendor = true;
                        break;
                    }
                }
            }

            let name = String::from_utf16_lossy(
                &info
                    .szName
                    .iter()
                    .copied()
                    .take_while(|&c| c != 0)
                    .collect::<Vec<_>>(),
            );
            let address = bt_addr_u64(info.Address);
            let mac = format_mac(address);
            list.push(BtPairedDevice {
                address,
                mac: mac.clone(),
                name: if name.is_empty() { mac } else { name },
                connected: info.fConnected.as_bool(),
                has_vendor_service: has_vendor,
            });

            if BluetoothFindNextDevice(handle, &mut info).is_err() {
                break;
            }
        }
        let _ = BluetoothFindDeviceClose(handle);
    }
    list
}
