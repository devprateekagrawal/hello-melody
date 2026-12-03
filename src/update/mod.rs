//! App update check against public GitHub Releases (no telemetry).
//!
//! Ported from `Services/UpdateService.cs` in OneMinus + Buds
//! (started by XYRDO / OneMinus + Buds). Only the status / check half is
//! ported: this module never downloads or runs an installer. `install()`
//! points the user at the release page instead.
//!
//! The status JSON matches the C# `UpdateStatus` record serialized with
//! `JsonNamingPolicy.CamelCase`.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

const REPO_OWNER: &str = "devprateekagrawal";
const REPO_NAME: &str = "hello-melody";
const USER_AGENT: &str = concat!("hello-melody-updater/", env!("CARGO_PKG_VERSION"));

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

fn api_url() -> String {
    format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest")
}
fn releases_url() -> String {
    format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases")
}
fn trusted_release_prefix() -> String {
    format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases/")
}

/// Mirrors C# `UpdateStatus`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub checking: bool,
    pub downloading: bool,
    pub release_url: Option<String>,
    pub installer_download_url: Option<String>,
    pub notes: Option<String>,
    pub error: Option<String>,
    pub last_checked_utc: String,
}

impl UpdateStatus {
    fn initial() -> Self {
        Self {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: None,
            update_available: false,
            checking: false,
            downloading: false,
            release_url: Some(releases_url()),
            installer_download_url: None,
            notes: None,
            error: None,
            last_checked_utc: String::new(),
        }
    }
}

fn state() -> &'static Mutex<UpdateStatus> {
    static STATE: OnceLock<Mutex<UpdateStatus>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(UpdateStatus::initial()))
}

fn mutate(f: impl FnOnce(&mut UpdateStatus)) -> UpdateStatus {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    f(&mut s);
    s.clone()
}

fn now_utc() -> String {
    // Same shape as .NET DateTime.UtcNow.ToString("O").
    // chrono has no 7-digit fraction specifier, so build the ticks by hand.
    use chrono::Timelike;
    let now = chrono::Utc::now();
    let ticks = (now.nanosecond() % 1_000_000_000) / 100;
    format!("{}.{ticks:07}Z", now.format("%Y-%m-%dT%H:%M:%S"))
}

/// Typed current status.
pub fn status_typed() -> UpdateStatus {
    state().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// GET /api/update payload.
pub fn status() -> Value {
    serde_json::to_value(status_typed()).unwrap_or(Value::Null)
}

/// POST /api/update/check payload: query GitHub's latest release.
pub async fn check() -> Value {
    serde_json::to_value(check_typed().await).unwrap_or(Value::Null)
}

pub async fn check_typed() -> UpdateStatus {
    mutate(|s| {
        s.checking = true;
        s.error = None;
    });

    match fetch_latest().await {
        Ok(Fetched::NotOk(code)) => mutate(|s| {
            s.checking = false;
            s.error = Some(if code == 404 {
                "No releases published yet.".to_string()
            } else {
                format!("Update check returned HTTP {code}.")
            });
            s.last_checked_utc = now_utc();
        }),
        Ok(Fetched::Release(json)) => {
            let info = parse_release(&json);
            let newer = is_newer_version(CURRENT_VERSION, &info.latest);
            mutate(|s| {
                s.checking = false;
                s.latest_version = Some(info.latest);
                s.update_available = newer;
                if info
                    .html_url
                    .to_ascii_lowercase()
                    .starts_with(&format!("https://github.com/{REPO_OWNER}/").to_ascii_lowercase())
                {
                    s.release_url = Some(info.html_url);
                }
                s.installer_download_url = info.installer_url;
                s.notes = Some(truncate_notes(&info.body));
                s.error = None;
                s.last_checked_utc = now_utc();
            })
        }
        Err(e) => mutate(|s| {
            s.checking = false;
            s.error = Some(format!("Offline or unreachable ({e})"));
            s.last_checked_utc = now_utc();
        }),
    }
}

/// POST /api/update/install. Never downloads or launches anything: returns
/// an error result pointing at the release page.
pub async fn install() -> (bool, String) {
    let mut snap = status_typed();
    if snap.latest_version.is_none() {
        snap = check_typed().await;
    }
    let url = snap.release_url.unwrap_or_else(releases_url);
    (false, format!("Install from the release page: {url}"))
}

// ---------------------------------------------------------------------------
// HTTP + parsing
// ---------------------------------------------------------------------------

enum Fetched {
    NotOk(u16),
    Release(Value),
}

async fn fetch_latest() -> Result<Fetched, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(api_url())
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let code = resp.status();
    if !code.is_success() {
        return Ok(Fetched::NotOk(code.as_u16()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(Fetched::Release(json))
}

struct ReleaseInfo {
    latest: String,
    html_url: String,
    body: String,
    installer_url: Option<String>,
}

fn parse_release(root: &Value) -> ReleaseInfo {
    let s = |k: &str| root.get(k).and_then(Value::as_str).map(str::to_string);
    let latest = normalize_version(s("tag_name").as_deref());
    let html_url = s("html_url").unwrap_or_else(releases_url);
    let body = s("body").unwrap_or_default();
    let prefix = trusted_release_prefix().to_ascii_lowercase();
    let installer_url = root
        .get("assets")
        .and_then(Value::as_array)
        .and_then(|assets| {
            assets.iter().find_map(|a| {
                let name = a.get("name").and_then(Value::as_str).unwrap_or("");
                let dl = a.get("browser_download_url").and_then(Value::as_str).unwrap_or("");
                (name.to_ascii_lowercase().ends_with(".exe")
                    && dl.to_ascii_lowercase().starts_with(&prefix))
                .then(|| dl.to_string())
            })
        });
    ReleaseInfo { latest, html_url, body, installer_url }
}

fn truncate_notes(body: &str) -> String {
    if body.chars().count() > 400 {
        let mut t: String = body.chars().take(400).collect();
        t.push_str("...");
        t
    } else {
        body.to_string()
    }
}

/// Strip leading `v`/`V` and any `-prerelease` suffix. Empty -> "0.0.0".
pub fn normalize_version(raw: Option<&str>) -> String {
    let Some(raw) = raw.map(str::trim).filter(|r| !r.is_empty()) else {
        return "0.0.0".to_string();
    };
    let cleaned = raw.trim_start_matches(['v', 'V']);
    match cleaned.find('-') {
        Some(i) => cleaned[..i].to_string(),
        None => cleaned.to_string(),
    }
}

/// Parse like .NET `Version.TryParse`: 2 to 4 non-negative integer parts.
/// Missing build/revision parts are -1 (so "1.2" < "1.2.0", as in .NET).
fn parse_version(v: &str) -> Option<[i64; 4]> {
    let parts: Vec<&str> = v.split('.').collect();
    if !(2..=4).contains(&parts.len()) {
        return None;
    }
    let mut out = [-1i64; 4];
    for (i, p) in parts.iter().enumerate() {
        let p = p.trim();
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        out[i] = p.parse::<i32>().ok()? as i64;
    }
    Some(out)
}

/// True when `latest_raw` is strictly newer than `current_raw`.
pub fn is_newer_version(current_raw: &str, latest_raw: &str) -> bool {
    match (
        parse_version(&normalize_version(Some(current_raw))),
        parse_version(&normalize_version(Some(latest_raw))),
    ) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(normalize_version(Some("v1.2.3")), "1.2.3");
        assert_eq!(normalize_version(Some(" V2.0.0-beta.1 ")), "2.0.0");
        assert_eq!(normalize_version(Some("")), "0.0.0");
        assert_eq!(normalize_version(None), "0.0.0");
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("1.2.9", "1.10.0"));
        assert!(!is_newer_version("1.2.0", "1.2.0"));
        assert!(!is_newer_version("1.3.0", "1.2.9"));
        assert!(is_newer_version("1.2.0", "1.2.0.1"));
        assert!(!is_newer_version("1.2.0", "v1.2.0-rc1"));
        assert!(!is_newer_version("1.0.0", "garbage"));
        assert!(!is_newer_version("1.0.0", "1"));
    }

    #[test]
    fn parses_release_json() {
        let j = serde_json::json!({
            "tag_name": "v9.9.9",
            "html_url": "https://github.com/devprateekagrawal/hello-melody/releases/tag/v9.9.9",
            "body": "x".repeat(450),
            "assets": [
                {"name": "evil.exe", "browser_download_url": "https://example.com/evil.exe"},
                {"name": "HelloMelody-Setup.exe", "browser_download_url": "https://github.com/devprateekagrawal/hello-melody/releases/download/v9.9.9/HelloMelody-Setup.exe"}
            ]
        });
        let r = parse_release(&j);
        assert_eq!(r.latest, "9.9.9");
        assert!(r.installer_url.unwrap().ends_with("HelloMelody-Setup.exe"));
        assert_eq!(truncate_notes(&r.body).chars().count(), 403);
    }

    #[test]
    fn status_json_is_camel_case() {
        let v = serde_json::to_value(UpdateStatus::initial()).unwrap();
        for k in [
            "currentVersion",
            "latestVersion",
            "updateAvailable",
            "checking",
            "downloading",
            "releaseUrl",
            "installerDownloadUrl",
            "notes",
            "error",
            "lastCheckedUtc",
        ] {
            assert!(v.get(k).is_some(), "missing {k}");
        }
        assert_eq!(v["currentVersion"], CURRENT_VERSION);
    }

    #[test]
    fn timestamp_has_round_trip_shape() {
        let t = now_utc();
        // e.g. 2026-12-03T10:11:12.1234567Z
        assert_eq!(t.len(), 28, "{t}");
        assert!(t.ends_with('Z'));
    }
}
