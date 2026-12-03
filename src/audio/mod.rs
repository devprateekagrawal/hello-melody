//! Per-app "Ear Splitter": route individual applications to the Left ear,
//! Right ear or Both, using Windows Core Audio (WASAPI `IChannelAudioVolume`)
//! sessions on the default render endpoint.
//!
//! Ported from `Audio/PerAppAudioSplitter.cs` in OneMinus + Buds
//! (started by XYRDO / OneMinus + Buds). The JSON shapes match the C#
//! records serialized with `JsonNamingPolicy.CamelCase`.
//!
//! All public functions are blocking and initialize COM themselves, so call
//! them from `tokio::task::spawn_blocking`. On non-Windows targets they return
//! an "unavailable" snapshot.

use serde::Serialize;
use serde_json::Value;

#[cfg(windows)]
mod wasapi;

/// One application (all of its sessions grouped by process name).
/// Mirrors C# `AudioAppSessionDto`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioAppSession {
    pub key: String,
    pub process_id: u32,
    pub process_name: String,
    pub display_title: String,
    /// "Active" or "Idle".
    pub state: String,
    /// "left", "both" or "right".
    pub channel_mode: String,
    pub left_volume: f32,
    pub right_volume: f32,
    pub channel_count: i32,
    pub session_count: i32,
}

/// Mirrors C# `AudioSessionsResponse`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioSessionsResponse {
    pub supported: bool,
    pub device_name: String,
    pub error: Option<String>,
    pub sessions: Vec<AudioAppSession>,
}

impl AudioSessionsResponse {
    pub fn unavailable(device_name: &str, error: impl Into<String>) -> Self {
        Self {
            supported: false,
            device_name: device_name.to_string(),
            error: Some(error.into()),
            sessions: Vec::new(),
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// Requested routing for an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMode {
    Left,
    Both,
    Right,
}

impl ChannelMode {
    /// Case-insensitive, trimmed parse of "left" / "both" / "right".
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Self::Left),
            "both" => Some(Self::Both),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Both => "both",
            Self::Right => "right",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left Ear only",
            Self::Right => "Right Ear only",
            Self::Both => "Both Ears (Stereo)",
        }
    }

    /// Volume for channel index `c` in standard speaker layouts.
    /// Left: FL(0), RL(4), SL(6). Right: FR(1), RR(5), SR(7).
    pub fn channel_volume(self, c: u32) -> f32 {
        match self {
            Self::Both => 1.0,
            Self::Left => {
                if matches!(c, 0 | 4 | 6) {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Right => {
                if matches!(c, 1 | 5 | 7) {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn volumes(self, channel_count: u32) -> Vec<f32> {
        (0..channel_count).map(|c| self.channel_volume(c)).collect()
    }
}

/// Classify current L/R volumes back into a mode (same thresholds as C#).
pub fn classify_channel_mode(left: f32, right: f32) -> &'static str {
    if left > 0.1 && right <= 0.05 {
        "left"
    } else if right > 0.1 && left <= 0.05 {
        "right"
    } else {
        "both"
    }
}

/// Friendly display names for well-known processes (case-insensitive).
pub fn friendly_process_name(proc_name: &str) -> Option<&'static str> {
    let n = proc_name.to_ascii_lowercase();
    Some(match n.as_str() {
        "msedge" => "Microsoft Edge",
        "chrome" => "Google Chrome",
        "firefox" => "Mozilla Firefox",
        "brave" => "Brave Browser",
        "opera" => "Opera Browser",
        "spotify" => "Spotify",
        "vlc" => "VLC Media Player",
        "scrcpy" => "scrcpy (Phone Audio)",
        "discord" => "Discord",
        "ms-teams" | "teams" => "Microsoft Teams",
        "zoom" => "Zoom",
        "audacity" => "Audacity",
        "foobar2000" => "foobar2000",
        "musicbee" => "MusicBee",
        _ => return None,
    })
}

/// Round to 2 decimals like C# `MathF.Round(x, 2)` (banker's rounding is not
/// visible at this precision for volume scalars).
pub(crate) fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// Public API (Windows)
// ---------------------------------------------------------------------------

/// Typed snapshot of audio sessions on the default render endpoint.
pub fn get_active_sessions_typed() -> AudioSessionsResponse {
    #[cfg(windows)]
    {
        match wasapi::with_mta(wasapi::enumerate_sessions) {
            Ok(r) => r,
            Err(e) => AudioSessionsResponse::unavailable("Unavailable", e.to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        AudioSessionsResponse::unavailable(
            "Unavailable",
            "Per-app audio routing requires Windows (WASAPI).",
        )
    }
}

/// GET /api/audio/sessions payload.
pub fn get_active_sessions() -> Value {
    get_active_sessions_typed().to_value()
}

/// POST /api/audio/split. Returns (ok, message, snapshot).
pub fn set_app_channel_mode(
    key: Option<&str>,
    pid: u32,
    process_name: Option<&str>,
    mode: &str,
) -> (bool, String, Value) {
    let Some(m) = ChannelMode::parse(mode) else {
        return (
            false,
            format!("Invalid channel mode '{mode}'. Expected left, both, or right."),
            get_active_sessions(),
        );
    };

    #[cfg(windows)]
    {
        let key_s = key.map(str::to_string);
        let name_s = process_name.map(str::to_string);
        let res = wasapi::with_mta(move || {
            wasapi::mutate_matching_sessions(
                |spid, proc_name| {
                    let nonblank = |s: &Option<String>| {
                        s.as_deref().filter(|v| !v.trim().is_empty()).map(str::to_string)
                    };
                    nonblank(&name_s).is_some_and(|n| proc_name.eq_ignore_ascii_case(&n))
                        || nonblank(&key_s).is_some_and(|k| proc_name.eq_ignore_ascii_case(&k))
                        || (pid > 0 && spid == pid)
                },
                m,
            )
        });
        let snap = get_active_sessions();
        match res {
            Ok(0) => (
                false,
                "No matching active audio session found. Start audio playback in that app and click Refresh."
                    .to_string(),
                snap,
            ),
            Ok(_) => {
                let who = process_name.or(key).unwrap_or("app");
                (true, format!("Routed {who} to {}.", m.label()), snap)
            }
            Err(e) => (false, format!("Audio routing error: {e}"), snap),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (key, pid, process_name, m);
        (
            false,
            "Audio routing error: per-app audio routing requires Windows.".to_string(),
            get_active_sessions(),
        )
    }
}

/// POST /api/audio/reset. Returns (ok, message, snapshot).
pub fn reset_all_to_both() -> (bool, String, Value) {
    #[cfg(windows)]
    {
        let res = wasapi::with_mta(|| wasapi::mutate_matching_sessions(|_, _| true, ChannelMode::Both));
        let snap = get_active_sessions();
        match res {
            Ok(n) => (
                true,
                format!("Restored {n} audio stream(s) to balanced stereo (Both Ears)."),
                snap,
            ),
            Err(e) => (false, format!("Reset failed: {e}"), snap),
        }
    }
    #[cfg(not(windows))]
    {
        (
            false,
            "Reset failed: per-app audio routing requires Windows.".to_string(),
            get_active_sessions(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modes() {
        assert_eq!(ChannelMode::parse("left"), Some(ChannelMode::Left));
        assert_eq!(ChannelMode::parse("  RIGHT "), Some(ChannelMode::Right));
        assert_eq!(ChannelMode::parse("Both"), Some(ChannelMode::Both));
        assert_eq!(ChannelMode::parse("center"), None);
        assert_eq!(ChannelMode::parse(""), None);
    }

    #[test]
    fn channel_volumes_follow_layout() {
        assert_eq!(ChannelMode::Left.volumes(2), vec![1.0, 0.0]);
        assert_eq!(ChannelMode::Right.volumes(2), vec![0.0, 1.0]);
        assert_eq!(ChannelMode::Both.volumes(2), vec![1.0, 1.0]);
        assert_eq!(
            ChannelMode::Left.volumes(8),
            vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0]
        );
        assert_eq!(
            ChannelMode::Right.volumes(8),
            vec![0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0]
        );
    }

    #[test]
    fn classifies_modes() {
        assert_eq!(classify_channel_mode(1.0, 0.0), "left");
        assert_eq!(classify_channel_mode(0.0, 1.0), "right");
        assert_eq!(classify_channel_mode(1.0, 1.0), "both");
        assert_eq!(classify_channel_mode(0.0, 0.0), "both");
        assert_eq!(classify_channel_mode(0.5, 0.05), "left");
    }

    #[test]
    fn friendly_names_case_insensitive() {
        assert_eq!(friendly_process_name("MSEdge"), Some("Microsoft Edge"));
        assert_eq!(friendly_process_name("Teams"), Some("Microsoft Teams"));
        assert_eq!(friendly_process_name("notepad"), None);
    }

    #[test]
    fn snapshot_json_is_camel_case() {
        let r = AudioSessionsResponse {
            supported: true,
            device_name: "Speakers".into(),
            error: None,
            sessions: vec![AudioAppSession {
                key: "spotify".into(),
                process_id: 42,
                process_name: "Spotify".into(),
                display_title: "Spotify".into(),
                state: "Active".into(),
                channel_mode: "both".into(),
                left_volume: 1.0,
                right_volume: 1.0,
                channel_count: 2,
                session_count: 1,
            }],
        };
        let v = r.to_value();
        assert_eq!(v["deviceName"], "Speakers");
        assert!(v["error"].is_null());
        let s = &v["sessions"][0];
        for k in [
            "key",
            "processId",
            "processName",
            "displayTitle",
            "state",
            "channelMode",
            "leftVolume",
            "rightVolume",
            "channelCount",
            "sessionCount",
        ] {
            assert!(s.get(k).is_some(), "missing {k}");
        }
    }
}
