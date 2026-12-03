//! WASAPI session enumeration / channel-volume control (Windows only).
//! Ported from `Audio/PerAppAudioSplitter.cs` (started by XYRDO / OneMinus + Buds).

use std::collections::HashMap;
use std::path::Path;

use windows::core::{Interface, GUID, HRESULT, PWSTR};
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY, RPC_E_CHANGED_MODE, S_OK};
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, AudioSessionState, AudioSessionStateActive, AudioSessionStateExpired,
    IAudioSessionControl, IAudioSessionControl2, IAudioSessionEnumerator, IAudioSessionManager2,
    IChannelAudioVolume, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::{
    classify_channel_mode, friendly_process_name, round2, AudioAppSession, AudioSessionsResponse,
    ChannelMode,
};

/// PKEY_Device_FriendlyName = {a45c254e-df1c-4efd-8020-67d146a850e0}, 14
const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

struct ComGuard;
impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// Run `f` with COM initialized as MTA on the current thread. If the thread
/// is already an STA (RPC_E_CHANGED_MODE), run it on a fresh MTA thread,
/// mirroring the C# `RunOnMta` helper.
pub(super) fn with_mta<T, F>(f: F) -> windows::core::Result<T>
where
    F: FnOnce() -> windows::core::Result<T> + Send + 'static,
    T: Send + 'static,
{
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if hr.is_ok() {
        let _guard = ComGuard;
        return f();
    }
    if hr == RPC_E_CHANGED_MODE {
        return std::thread::spawn(move || {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            hr.ok()?;
            let _guard = ComGuard;
            f()
        })
        .join()
        .unwrap_or_else(|_| Err(windows::core::Error::new(HRESULT(-1), "COM worker panicked")));
    }
    Err(hr.into())
}

fn session_manager() -> windows::core::Result<(IMMDevice, IAudioSessionManager2)> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        Ok((device, mgr))
    }
}

fn friendly_endpoint_name(device: &IMMDevice) -> String {
    let read = || -> windows::core::Result<Option<String>> {
        unsafe {
            let store = device.OpenPropertyStore(STGM_READ)?;
            let mut pv = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME)?;
            let out = match PropVariantToStringAlloc(&pv) {
                Ok(p) if !p.is_null() => {
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                }
                _ => None,
            };
            let _ = PropVariantClear(&mut pv);
            Ok(out)
        }
    };
    match read() {
        Ok(Some(s)) if !s.trim().is_empty() => s,
        _ => "Default Windows Audio Device".to_string(),
    }
}

/// Executable name without extension (like .NET `Process.ProcessName`),
/// falling back to the session display name, then `pid-<n>`.
fn resolve_process_name(pid: u32, ctrl: &IAudioSessionControl) -> String {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            if ok {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(stem) = Path::new(&full).file_stem().and_then(|s| s.to_str()) {
                    if !stem.trim().is_empty() {
                        return stem.to_string();
                    }
                }
            }
        }
        if let Ok(p) = ctrl.GetDisplayName() {
            if !p.is_null() {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                if !s.trim().is_empty() {
                    return s;
                }
            }
        }
    }
    format!("pid-{pid}")
}

/// A non-expired, non-system-sounds session with a real process id.
struct AppSession {
    ctrl: IAudioSessionControl,
    state: AudioSessionState,
    pid: u32,
    proc_name: String,
}

fn for_each_app_session(
    sessions: &IAudioSessionEnumerator,
    mut f: impl FnMut(AppSession),
) -> windows::core::Result<()> {
    unsafe {
        let count = sessions.GetCount()?;
        for i in 0..count {
            let Ok(ctrl) = sessions.GetSession(i) else { continue };
            let Ok(state) = ctrl.GetState() else { continue };
            if state == AudioSessionStateExpired {
                continue;
            }
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
            if ctrl2.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let proc_name = resolve_process_name(pid, &ctrl);
            f(AppSession { ctrl, state, pid, proc_name });
        }
    }
    Ok(())
}

struct Group {
    key: String,
    pid: u32,
    proc_name: String,
    title: String,
    active: bool,
    left: f32,
    right: f32,
    channels: i32,
    count: i32,
}

pub(super) fn enumerate_sessions() -> windows::core::Result<AudioSessionsResponse> {
    let (device, mgr) = match session_manager() {
        Ok(v) => v,
        Err(e) => {
            return Ok(AudioSessionsResponse::unavailable(
                "No Audio Output Device",
                format!("Default endpoint unavailable (HRESULT 0x{:08X})", e.code().0),
            ))
        }
    };
    let endpoint_name = friendly_endpoint_name(&device);
    let sessions = match unsafe { mgr.GetSessionEnumerator() } {
        Ok(s) => s,
        Err(e) => {
            return Ok(AudioSessionsResponse::unavailable(
                &endpoint_name,
                format!("GetSessionEnumerator HRESULT 0x{:08X}", e.code().0),
            ))
        }
    };

    let mut grouped: HashMap<String, Group> = HashMap::new();
    for_each_app_session(&sessions, |s| {
        if s.proc_name.trim().is_empty() || s.proc_name.eq_ignore_ascii_case("Idle") {
            return;
        }
        let title = friendly_process_name(&s.proc_name)
            .map(str::to_string)
            .unwrap_or_else(|| s.proc_name.clone());

        let (mut l, mut r, mut channels) = (1.0f32, 1.0f32, 2i32);
        if let Ok(cv) = s.ctrl.cast::<IChannelAudioVolume>() {
            if let Ok(cc) = unsafe { cv.GetChannelCount() } {
                if cc >= 2 {
                    channels = cc as i32;
                    let mut vols = vec![0f32; cc as usize];
                    if unsafe { cv.GetAllVolumes(&mut vols) }.is_ok() {
                        l = vols[0];
                        r = vols[1];
                    }
                }
            }
        }

        let active = s.state == AudioSessionStateActive;
        let key = s.proc_name.to_lowercase();
        match grouped.get_mut(&key) {
            None => {
                grouped.insert(
                    key.clone(),
                    Group {
                        key,
                        pid: s.pid,
                        proc_name: s.proc_name,
                        title,
                        active,
                        left: l,
                        right: r,
                        channels,
                        count: 1,
                    },
                );
            }
            Some(g) => {
                g.count += 1;
                if active && !g.active {
                    g.active = true;
                    g.pid = s.pid;
                    g.left = l;
                    g.right = r;
                    g.channels = channels;
                }
            }
        }
    })?;

    let mut list: Vec<Group> = grouped.into_values().collect();
    list.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(AudioSessionsResponse {
        supported: true,
        device_name: endpoint_name,
        error: None,
        sessions: list
            .into_iter()
            .map(|g| AudioAppSession {
                channel_mode: classify_channel_mode(g.left, g.right).to_string(),
                key: g.key,
                process_id: g.pid,
                process_name: g.proc_name,
                display_title: g.title,
                state: if g.active { "Active" } else { "Idle" }.to_string(),
                left_volume: round2(g.left),
                right_volume: round2(g.right),
                channel_count: g.channels,
                session_count: g.count,
            })
            .collect(),
    })
}

/// Apply `mode` to every matching session; returns how many were changed.
pub(super) fn mutate_matching_sessions(
    matches: impl Fn(u32, &str) -> bool,
    mode: ChannelMode,
) -> windows::core::Result<usize> {
    let Ok((_device, mgr)) = session_manager() else { return Ok(0) };
    let Ok(sessions) = (unsafe { mgr.GetSessionEnumerator() }) else { return Ok(0) };
    let mut changed = 0usize;
    for_each_app_session(&sessions, |s| {
        if !matches(s.pid, &s.proc_name) {
            return;
        }
        let Ok(cv) = s.ctrl.cast::<IChannelAudioVolume>() else { return };
        let Ok(cc) = (unsafe { cv.GetChannelCount() }) else { return };
        if cc < 2 {
            return;
        }
        let vols = mode.volumes(cc);
        if unsafe { cv.SetAllVolumes(&vols, &GUID::zeroed()) }.is_ok() {
            changed += 1;
        }
    })?;
    Ok(changed)
}
