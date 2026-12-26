//! License Center module (Phase 5 — read-only Windows/Office info & legitimate guidance).
//!
//! Strictly read-only. Does not retrieve, store, log, or bypass product keys or activation.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LicenseCenterConfig {
    /// Optional Google Apps Script Web App URL for masked IT inventory sync.
    /// Blank/disabled by default. Never triggers automatically.
    #[serde(default)]
    pub webhook_url: String,
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub last_sync_status: Option<String>,
}

pub fn is_insecure_http_url(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("http://")
}

/// Formats current UTC time as ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`) without extra crates.
pub fn utc_now_iso8601() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

#[derive(Clone, Debug, Default)]
pub struct HardwareMetadata {
    pub domain: String,
    pub manufacturer: String,
    pub computer_model: String,
    pub system_uuid: String,
    pub baseboard_manufacturer: String,
    pub baseboard_model: String,
}

impl HardwareMetadata {
    #[cfg(target_os = "windows")]
    pub fn load_native() -> Self {
        let bios = r"HKLM\HARDWARE\DESCRIPTION\System\BIOS";
        let crypto = r"HKLM\SOFTWARE\Microsoft\Cryptography";
        Self {
            domain: std::env::var("USERDOMAIN").unwrap_or_default(),
            manufacturer: query_reg_value(bios, "SystemManufacturer").unwrap_or_default(),
            computer_model: query_reg_value(bios, "SystemProductName").unwrap_or_default(),
            system_uuid: query_reg_value(crypto, "MachineGuid").unwrap_or_default(),
            baseboard_manufacturer: query_reg_value(bios, "BaseBoardManufacturer")
                .unwrap_or_default(),
            baseboard_model: query_reg_value(bios, "BaseBoardProduct").unwrap_or_default(),
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn load_native() -> Self {
        Self::default()
    }
}

impl LicenseCenterConfig {
    pub fn file_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("license-center-config.json")
    }

    pub fn load(app_data_dir: Option<&Path>) -> Self {
        let Some(dir) = app_data_dir else {
            return Self::default();
        };
        let path = Self::file_path(dir);
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("Failed to create config dir: {e}"))?;
        let path = Self::file_path(app_data_dir);
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        std::fs::write(path, json).map_err(|e| format!("Failed to write config: {e}"))
    }
}

pub fn validate_webhook_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Webhook URL must start with https:// (or http:// for local tests).".into());
    }
    Ok(trimmed.to_string())
}

/// Builds a schema v2 masked inventory payload aligned with `apps-script/Windows&OfficeLicenseManagement.js`.
/// Strictly omits plaintext product keys (`includeFullKeys: false`).
/// `secret_pin` is sent in-memory only and never persisted to disk.
pub fn build_masked_inventory_payload(
    snapshot: &LicenseSnapshot,
    hostname: &str,
    request_id: &str,
    scan_id: &str,
    secret_pin: &str,
) -> serde_json::Value {
    let safe_host = if hostname.trim().is_empty() {
        "UNKNOWN-HOST"
    } else {
        hostname.trim()
    };
    let device_id = if !snapshot.hardware.system_uuid.trim().is_empty() {
        format!("tm-sys-{}", snapshot.hardware.system_uuid.trim().to_lowercase())
    } else {
        format!("tm-sys-{safe_host}").to_lowercase()
    };
    let office_licenses: Vec<serde_json::Value> = snapshot
        .office_products
        .iter()
        .map(|name| {
            serde_json::json!({
                "OfficeProductName": name,
                "OfficeLicenseName": "",
                "LicenseStatusText": "read-only",
                "PartialProductKey": "",
            })
        })
        .collect();

    serde_json::json!({
        "schemaVersion": 2,
        "requestId": request_id,
        "secretPin": secret_pin,
        "clientVersion": format!("tm-system-manager/{}", env!("CARGO_PKG_VERSION")),
        "device": {
            "deviceId": device_id,
            "computerName": safe_host,
        },
        "scan": {
            "scanId": scan_id,
            "scannedAt": utc_now_iso8601(),
        },
        "inventory": {
            "windows": {
                "Domain": snapshot.hardware.domain,
                "Manufacturer": snapshot.hardware.manufacturer,
                "Model": snapshot.hardware.computer_model,
                "SystemUuid": snapshot.hardware.system_uuid,
                "BaseboardManufacturer": snapshot.hardware.baseboard_manufacturer,
                "BaseboardModel": snapshot.hardware.baseboard_model,
                "BaseboardSerial": "",
                "ProductName": snapshot.windows_product,
                "Version": snapshot.windows_version,
                "Build": snapshot.windows_build,
                "Architecture": std::env::consts::ARCH,
                "LicenseStatusText": "read-only",
                "LicenseChannel": "",
                "PartialProductKey": "",
            },
            "officeLicenses": office_licenses,
        },
        "options": {
            "includeFullKeys": false,
        }
    })
}

/// Posts a masked inventory payload to the user-configured Google Apps Script endpoint.
/// Only invoked on an explicit user Sync click.
pub fn sync_masked_inventory(webhook_url: &str, payload: &serde_json::Value) -> Result<String, String> {
    let url = validate_webhook_url(webhook_url)?;
    if url.is_empty() {
        return Err("Webhook URL is empty. Configure it first.".into());
    }
    let body_json = serde_json::to_string(payload)
        .map_err(|e| format!("Failed to encode payload: {e}"))?;
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(15))
        .set("Content-Type", "text/plain; charset=utf-8")
        .send_string(&body_json)
        .map_err(|e| format!("Sync failed: {e}"))?;
    let status = resp.status();
    let body = resp.into_string().unwrap_or_default();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let state = val
            .get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("ok");
        let msg = val.get("message").and_then(|m| m.as_str()).unwrap_or("");
        if state.eq_ignore_ascii_case("error") || state.eq_ignore_ascii_case("invalid") {
            return Err(format!("Endpoint returned {state}: {msg}"));
        }
        return Ok(if msg.is_empty() {
            format!("HTTP {status}: {state}")
        } else {
            format!("HTTP {status}: {state} — {msg}")
        });
    }
    Ok(format!("HTTP {status}: synced"))
}

#[derive(Clone, Debug, Default)]
pub struct LicenseSnapshot {
    pub windows_product: String,
    pub windows_version: String,
    pub windows_build: String,
    pub office_products: Vec<String>,
    pub hardware: HardwareMetadata,
    pub activation_source: &'static str,
    pub guidance: &'static [&'static str],
}

pub const QUICK_LAUNCH_LICENSE_CMD: &str =
    "irm https://raw.githubusercontent.com/tuanmjnh/tm-system-manager/main/powershell/dist/Check-License.ps1 | iex";

pub const LEGITIMATE_GUIDANCE: [&str; 3] = [
    "Open Settings > System > Activation to inspect or troubleshoot Windows activation with Microsoft.",
    "For Microsoft 365 / Office, check account status in any Office app under File > Account.",
    "TM System Manager never bypasses licensing, stores plaintext product keys, or modifies activation services.",
];

/// Masks a license/product identifier so only the last 4 characters are visible.
pub fn mask_sensitive(value: &str) -> String {
    let trimmed = value.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "****".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("****-****-{tail}")
}

impl LicenseSnapshot {
    /// Reads non-secret OS edition/version metadata from standard system sources.
    pub fn load_native() -> Self {
        let (windows_product, windows_version, windows_build) = read_windows_version_info();
        let office_products = read_installed_office_products();
        let hardware = HardwareMetadata::load_native();
        Self {
            windows_product,
            windows_version,
            windows_build,
            office_products,
            hardware,
            activation_source: "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion (read-only)",
            guidance: &LEGITIMATE_GUIDANCE,
        }
    }
}

/// Filters Uninstall DisplayName values to Microsoft Office / Microsoft 365 products.
pub fn filter_office_display_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = names
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| {
            let lower = s.to_lowercase();
            lower.contains("microsoft 365")
                || lower.contains("microsoft office")
                || lower.starts_with("office 16")
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(target_os = "windows")]
fn read_installed_office_products() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let keys = [
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let mut raw = Vec::new();
    for key in keys {
        let Ok(output) = std::process::Command::new("reg")
            .args(["query", key, "/s", "/v", "DisplayName"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if let Some((_, val)) = line.trim().split_once("REG_SZ") {
                raw.push(val.trim().to_string());
            }
        }
    }
    filter_office_display_names(raw)
}

#[cfg(not(target_os = "windows"))]
fn read_installed_office_products() -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "windows")]
fn read_windows_version_info() -> (String, String, String) {
    let key = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product = query_reg_value(key, "ProductName").unwrap_or_else(|| "Windows".to_string());
    let version = query_reg_value(key, "DisplayVersion")
        .or_else(|| query_reg_value(key, "ReleaseId"))
        .unwrap_or_else(|| "—".to_string());
    let build = query_reg_value(key, "CurrentBuildNumber").unwrap_or_else(|| "—".to_string());
    (product, version, build)
}

#[cfg(not(target_os = "windows"))]
fn read_windows_version_info() -> (String, String, String) {
    (
        std::env::consts::OS.to_string(),
        "—".to_string(),
        "—".to_string(),
    )
}

#[cfg(target_os = "windows")]
fn query_reg_value(key: &str, value_name: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = std::process::Command::new("reg")
        .args(["query", key, "/v", value_name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(value_name) {
            if let Some((_, val)) = trimmed.split_once("REG_SZ") {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_sensitive_hides_prefix_and_keeps_tail() {
        assert_eq!(mask_sensitive("ABCDE-FGHIJ-12345-67890"), "****-****-7890");
        assert_eq!(mask_sensitive("1234"), "****");
        assert_eq!(mask_sensitive(""), "****");
    }

    #[test]
    fn native_snapshot_includes_legitimate_guidance() {
        let snap = LicenseSnapshot::load_native();
        assert!(!snap.windows_product.is_empty());
        assert!(!snap.guidance.is_empty());
    }

    #[test]
    fn filter_office_display_names_deduplicates_and_filters() {
        let filtered = filter_office_display_names([
            "7-Zip 24.08".to_string(),
            "Microsoft 365 Apps for enterprise - en-us".to_string(),
            "Microsoft Office LTSC Professional Plus 2021".to_string(),
            "Microsoft 365 Apps for enterprise - en-us".to_string(),
        ]);
        assert_eq!(filtered.len(), 2);
        assert!(filtered[0].contains("Microsoft 365"));
        assert!(filtered[1].contains("Microsoft Office"));
    }

    #[test]
    fn validate_webhook_url_accepts_blank_and_http_rejects_other_schemes() {
        assert_eq!(validate_webhook_url("   ").unwrap(), "");
        assert_eq!(
            validate_webhook_url(" https://script.google.com/macros/s/abc/exec ").unwrap(),
            "https://script.google.com/macros/s/abc/exec"
        );
        assert!(validate_webhook_url("ftp://example.com").is_err());
    }

    #[test]
    fn config_roundtrips_on_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cfg = LicenseCenterConfig {
            webhook_url: "https://script.google.com/macros/s/test/exec".into(),
            last_sync_at: Some("2026-12-24T12:00:00Z".into()),
            last_sync_status: Some("HTTP 200: ok".into()),
        };
        cfg.save(dir.path()).expect("save");
        let loaded = LicenseCenterConfig::load(Some(dir.path()));
        assert_eq!(loaded, cfg);
    }

    #[test]
    fn masked_inventory_payload_uses_schema_v2_and_disables_full_keys() {
        let snap = LicenseSnapshot {
            windows_product: "Windows 11 Pro".into(),
            windows_version: "24H2".into(),
            windows_build: "26100".into(),
            office_products: vec!["Microsoft 365".into()],
            hardware: HardwareMetadata {
                domain: "CORP".into(),
                manufacturer: "Dell".into(),
                computer_model: "XPS".into(),
                system_uuid: "uuid-1234".into(),
                baseboard_manufacturer: "Dell".into(),
                baseboard_model: "0ABC".into(),
            },
            activation_source: "test",
            guidance: &LEGITIMATE_GUIDANCE,
        };
        let payload = build_masked_inventory_payload(&snap, "WS-01", "req-1", "scan-1", "test-pin");
        assert_eq!(payload["schemaVersion"], 2);
        assert_eq!(payload["secretPin"], "test-pin");
        assert_eq!(payload["options"]["includeFullKeys"], false);
        assert_eq!(payload["device"]["computerName"], "WS-01");
        assert_eq!(payload["device"]["deviceId"], "tm-sys-uuid-1234");
        assert!(payload["scan"]["scannedAt"].as_str().unwrap().ends_with('Z'));
        assert_eq!(payload["inventory"]["windows"]["Manufacturer"], "Dell");
        assert_eq!(payload["inventory"]["windows"]["ProductName"], "Windows 11 Pro");
        assert_eq!(payload["inventory"]["windows"]["PartialProductKey"], "");
        assert_eq!(
            payload["inventory"]["officeLicenses"][0]["OfficeProductName"],
            "Microsoft 365"
        );
    }

    #[test]
    fn is_insecure_http_url_detects_plaintext_http() {
        assert!(is_insecure_http_url("http://localhost:8080/hook"));
        assert!(!is_insecure_http_url("https://script.google.com/macros/s/abc/exec"));
        assert!(!is_insecure_http_url(""));
    }
}
