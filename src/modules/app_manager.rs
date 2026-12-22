//! App Manager integration layer (Phase 2).
//!
//! Bridges `tm-core`, `tm-domain`, and `tm-platform` into the desktop shell
//! without depending on GPUI or any view code.

use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use tm_core::doctor::{run_doctor, CheckStatus, DoctorReport};
use tm_core::registry::{load_registry, registry_path, AppRegistry};
use tm_core::settings::{load_settings, GlobalSettings};
use tm_domain::AppRecord;
use tm_platform::{NativePlatform, Platform};

pub use tm_core::doctor::{Check, CheckStatus as DoctorCheckStatus};

/// Runs `tm_core::doctor::run_doctor` against the real native platform and settings file.
pub fn run_native_doctor() -> DoctorReport {
    let platform = NativePlatform;
    let set_path = platform
        .config_dir()
        .map(|p| p.join("settings.json"))
        .unwrap_or_else(|_| PathBuf::from("settings.json"));
    run_doctor(&platform, &set_path)
}

pub fn doctor_status_label(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Ok => "OK",
        CheckStatus::Warn => "WARN",
        CheckStatus::Fail => "FAIL",
    }
}

pub const COMMON_DEV_PORTS: [u16; 4] = [3000, 5173, 5432, 8080];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortProbe {
    pub port: u16,
    pub in_use: bool,
}

/// Non-invasive loopback probe to check whether a local TCP port is currently listening.
pub fn probe_local_port(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok()
}

pub fn probe_common_ports() -> Vec<PortProbe> {
    COMMON_DEV_PORTS
        .iter()
        .map(|&port| PortProbe {
            port,
            in_use: probe_local_port(port),
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct AppManagerSnapshot {
    pub registry_file: Option<PathBuf>,
    pub settings_file: Option<PathBuf>,
    pub apps: Vec<AppRecord>,
    pub ports: Vec<PortProbe>,
    pub doctor: Option<DoctorReport>,
    pub schema_version: u32,
    pub error: Option<String>,
}

impl Default for AppManagerSnapshot {
    fn default() -> Self {
        Self {
            registry_file: None,
            settings_file: None,
            apps: Vec::new(),
            ports: Vec::new(),
            doctor: None,
            schema_version: tm_domain::APP_REGISTRY_SCHEMA_VERSION,
            error: None,
        }
    }
}

impl AppManagerSnapshot {
    /// Reads the real `tm-app-manager` registry and settings from the OS data/config dirs.
    /// Never fabricates demo entries and never overwrites a damaged registry file.
    pub fn load_native() -> Self {
        let platform = NativePlatform;
        let reg_path = registry_path(&platform).ok();
        let set_path = platform.config_dir().ok().map(|p| p.join("settings.json"));

        let mut errors: Vec<String> = Vec::new();
        let registry: AppRegistry = match &reg_path {
            Some(path) => match load_registry(path) {
                Ok(reg) => reg,
                Err(err) => {
                    errors.push(format!("registry: {err}"));
                    AppRegistry::default()
                }
            },
            None => {
                errors.push("Unable to resolve platform data directory".to_string());
                AppRegistry::default()
            }
        };

        let _settings: Option<GlobalSettings> = match &set_path {
            Some(path) if path.exists() => match load_settings(path) {
                Ok(settings) => Some(settings),
                Err(err) => {
                    errors.push(format!("settings: {err}"));
                    None
                }
            },
            _ => None,
        };

        Self {
            registry_file: reg_path,
            settings_file: set_path,
            apps: registry.apps,
            ports: probe_common_ports(),
            doctor: None,
            schema_version: registry.schema_version,
            error: (!errors.is_empty()).then(|| errors.join(" | ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_is_empty_and_clean() {
        let snap = AppManagerSnapshot::default();
        assert!(snap.apps.is_empty());
        assert!(snap.ports.is_empty());
        assert!(snap.error.is_none());
        assert_eq!(snap.schema_version, tm_domain::APP_REGISTRY_SCHEMA_VERSION);
    }

    #[test]
    fn probe_local_port_detects_bound_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        assert!(probe_local_port(port));
        drop(listener);
        assert!(!probe_local_port(port));
    }

    #[test]
    fn doctor_status_labels_match_variants() {
        assert_eq!(doctor_status_label(CheckStatus::Ok), "OK");
        assert_eq!(doctor_status_label(CheckStatus::Warn), "WARN");
        assert_eq!(doctor_status_label(CheckStatus::Fail), "FAIL");
    }
}
