//! License Center module (Phase 5 — read-only Windows/Office info & legitimate guidance).
//!
//! Strictly read-only. Does not retrieve, store, log, or bypass product keys or activation.

#[derive(Clone, Debug, Default)]
pub struct LicenseSnapshot {
    pub windows_product: String,
    pub windows_version: String,
    pub windows_build: String,
    pub office_products: Vec<String>,
    pub activation_source: &'static str,
    pub guidance: &'static [&'static str],
}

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
        Self {
            windows_product,
            windows_version,
            windows_build,
            office_products,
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
}
