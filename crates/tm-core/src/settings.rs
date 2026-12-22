use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tm_domain::{GLOBAL_SETTINGS_SCHEMA_VERSION, PathTemplate, TmError};
use tm_platform::Platform;

use crate::atomic::write_atomic;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSettings {
    pub schema_version: u32,
    pub paths: PathDefaults,
    #[serde(default)]
    pub ui: UiPreferences,
    #[serde(default)]
    pub runtime: RuntimePreferences,
    #[serde(default)]
    pub ports: PortPreferences,
    #[serde(default)]
    pub network: NetworkPreferences,
}

/// Layout and appearance preferences. UI state only — never operational truth.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    /// `"system"`, `"light"` or `"dark"`.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// BCP-47 tag used for labels in the shell.
    #[serde(default = "default_language")]
    pub language: String,
}

pub const THEME_CHOICES: [&str; 3] = ["system", "light", "dark"];

fn default_theme() -> String {
    "system".to_string()
}

fn default_language() -> String {
    "vi-VN".to_string()
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            language: default_language(),
        }
    }
}

/// Engine limits the manager runs with. These bound work on a machine — they are not
/// operational truth about any app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimePreferences {
    /// Seconds between process-table refreshes while a process monitor view is open.
    #[serde(default = "default_process_scan_interval_secs")]
    pub process_scan_interval_secs: u32,
    /// How many apps may build or install at the same time.
    #[serde(default = "default_max_concurrent_builds")]
    pub max_concurrent_builds: u8,
    /// Most lines read from the end of an app log in one page.
    #[serde(default = "default_log_tail_lines")]
    pub log_tail_lines: u32,
}

pub const RUNTIME_LIMITS: RuntimeLimits = RuntimeLimits {
    process_scan_interval_secs: 15..=600,
    max_concurrent_builds: 1..=8,
    log_tail_lines: 200..=5000,
};

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeLimits {
    pub process_scan_interval_secs: RangeInclusive<u32>,
    pub max_concurrent_builds: RangeInclusive<u8>,
    pub log_tail_lines: RangeInclusive<u32>,
}

impl Default for RuntimePreferences {
    fn default() -> Self {
        Self {
            process_scan_interval_secs: default_process_scan_interval_secs(),
            max_concurrent_builds: default_max_concurrent_builds(),
            log_tail_lines: default_log_tail_lines(),
        }
    }
}

fn default_process_scan_interval_secs() -> u32 {
    30
}

fn default_max_concurrent_builds() -> u8 {
    2
}

fn default_log_tail_lines() -> u32 {
    800
}

/// Suggested per-environment port ranges and what to do when one is taken.
/// The ranges are defaults the Port Manager starts from, not a fixed policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortPreferences {
    #[serde(default = "default_dev_range")]
    pub dev: PortRange,
    #[serde(default = "default_staging_range")]
    pub staging: PortRange,
    #[serde(default = "default_prod_range")]
    pub prod: PortRange,
    #[serde(default)]
    pub conflict_behavior: PortConflict,
}

/// Bounds one port value may hold; `violations()` additionally checks start ≤ end.
pub const PORT_BOUNDS: (u16, u16) = (1024, 65535);

/// Inclusive, e.g. 30000..=30999.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortRange {
    pub start: u16,
    pub end: u16,
}

impl PortRange {
    pub fn is_usable(self) -> bool {
        self.start >= PORT_BOUNDS.0 && self.start <= self.end
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum PortConflict {
    /// Take the next free port in the range.
    #[default]
    NextFree,
    /// Stop and let the user choose an override.
    AskOverride,
}

pub const PORT_CONFLICT_CHOICES: [PortConflict; 2] =
    [PortConflict::NextFree, PortConflict::AskOverride];

impl Default for PortPreferences {
    fn default() -> Self {
        Self {
            dev: default_dev_range(),
            staging: default_staging_range(),
            prod: default_prod_range(),
            conflict_behavior: PortConflict::default(),
        }
    }
}

fn default_dev_range() -> PortRange {
    PortRange {
        start: 30000,
        end: 30999,
    }
}

fn default_staging_range() -> PortRange {
    PortRange {
        start: 31000,
        end: 31999,
    }
}

fn default_prod_range() -> PortRange {
    PortRange {
        start: 32000,
        end: 32999,
    }
}

/// Loopback by default; LAN and public binding are explicit opt-ins the app never picks for you.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPreferences {
    #[serde(default = "default_bind_host")]
    pub bind_host: String,
    /// Public ingress stays off until the user turns it on.
    #[serde(default)]
    pub public_access: bool,
}

pub const BIND_HOST_CHOICES: [&str; 2] = ["127.0.0.1", "localhost"];

fn default_bind_host() -> String {
    "127.0.0.1".to_string()
}

impl Default for NetworkPreferences {
    fn default() -> Self {
        Self {
            bind_host: default_bind_host(),
            public_access: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathDefaults {
    pub production_root: PathBuf,
    pub data_root: PathBuf,
    pub config_root: PathBuf,
    pub logs_root: PathBuf,
    pub cache_root: PathBuf,
    pub backups_root: PathBuf,
}

/// Out-of-range values make the engine behave unpredictably, so both the CLI doctor and the
/// Settings screen report them instead of clamping them silently at use time.
impl GlobalSettings {
    pub fn violations(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let runtime = &self.runtime;
        if !RUNTIME_LIMITS
            .process_scan_interval_secs
            .contains(&runtime.process_scan_interval_secs)
        {
            problems.push(describe(
                "processScanIntervalSecs",
                runtime.process_scan_interval_secs,
                &RUNTIME_LIMITS.process_scan_interval_secs,
            ));
        }
        if !RUNTIME_LIMITS
            .max_concurrent_builds
            .contains(&runtime.max_concurrent_builds)
        {
            problems.push(describe(
                "maxConcurrentBuilds",
                runtime.max_concurrent_builds,
                &RUNTIME_LIMITS.max_concurrent_builds,
            ));
        }
        if !RUNTIME_LIMITS
            .log_tail_lines
            .contains(&runtime.log_tail_lines)
        {
            problems.push(describe(
                "logTailLines",
                runtime.log_tail_lines,
                &RUNTIME_LIMITS.log_tail_lines,
            ));
        }
        for (env, range) in [
            ("dev", self.ports.dev),
            ("staging", self.ports.staging),
            ("prod", self.ports.prod),
        ] {
            if !PortRange::is_usable(range) {
                problems.push(format!(
                    "ports.{env} {}..{} is not usable",
                    range.start, range.end
                ));
            }
        }
        if !BIND_HOST_CHOICES.contains(&self.network.bind_host.as_str()) {
            problems.push(format!(
                "network.bindHost {} not in {}",
                self.network.bind_host,
                BIND_HOST_CHOICES.join(", ")
            ));
        }
        problems
    }
}

fn describe<T: std::fmt::Display>(name: &str, value: T, limits: &RangeInclusive<T>) -> String {
    format!(
        "{name} {value} outside {}..{}",
        limits.start(),
        limits.end()
    )
}

/// Global roots each app resolves its defaults from.
impl GlobalSettings {
    pub fn template(&self) -> PathTemplate {
        PathTemplate {
            production_root: self.paths.production_root.clone(),
            data_root: self.paths.data_root.clone(),
            config_root: self.paths.config_root.clone(),
            logs_root: self.paths.logs_root.clone(),
            cache_root: self.paths.cache_root.clone(),
            backups_root: self.paths.backups_root.clone(),
        }
    }
}

/// Global defaults live next to the local data directory, e.g. `.../tm-app-manager/{Apps,Data,Logs}`.
/// Releases, caches and logs are bulky and machine-local, so they must not follow a roaming profile.
pub fn default_settings(platform: &dyn Platform) -> Result<GlobalSettings, TmError> {
    let data_dir = platform.data_dir()?;
    let root = data_dir.parent().ok_or_else(|| {
        TmError::Config(format!(
            "data directory has no parent: {}",
            data_dir.display()
        ))
    })?;
    Ok(GlobalSettings {
        schema_version: GLOBAL_SETTINGS_SCHEMA_VERSION,
        paths: PathDefaults {
            production_root: root.join("Apps"),
            data_root: root.join("Data"),
            config_root: root.join("Config"),
            logs_root: root.join("Logs"),
            cache_root: root.join("Cache"),
            backups_root: root.join("Backups"),
        },
        ui: UiPreferences::default(),
        runtime: RuntimePreferences::default(),
        ports: PortPreferences::default(),
        network: NetworkPreferences::default(),
    })
}

pub fn load_settings(path: &Path) -> Result<GlobalSettings, TmError> {
    let bytes = std::fs::read(path).map_err(|source| TmError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    // A UTF-8 BOM is what Notepad writes; serde_json would reject it with a useless message.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let settings: GlobalSettings = serde_json::from_slice(bytes).map_err(|source| {
        TmError::Config(format!(
            "cannot parse settings {}: {source}",
            path.display()
        ))
    })?;
    if settings.schema_version > GLOBAL_SETTINGS_SCHEMA_VERSION {
        return Err(TmError::SchemaVersion {
            found: settings.schema_version,
            supported: GLOBAL_SETTINGS_SCHEMA_VERSION,
        });
    }
    Ok(settings)
}

pub fn save_settings(path: &Path, settings: &GlobalSettings) -> Result<(), TmError> {
    if settings.schema_version > GLOBAL_SETTINGS_SCHEMA_VERSION {
        return Err(TmError::SchemaVersion {
            found: settings.schema_version,
            supported: GLOBAL_SETTINGS_SCHEMA_VERSION,
        });
    }
    let mut bytes = serde_json::to_vec_pretty(settings)
        .map_err(|source| TmError::Config(format!("cannot serialize settings: {source}")))?;
    bytes.push(b'\n');
    // First save on a fresh install has no config directory yet; `write_atomic` never creates it.
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| TmError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    // shortcut: unknown fields a newer build wrote are dropped on rewrite; upgrade when
    // settings gain keys that another version owns.
    write_atomic(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::tempdir;
    use std::fs;

    fn sample(root: &Path) -> GlobalSettings {
        GlobalSettings {
            schema_version: GLOBAL_SETTINGS_SCHEMA_VERSION,
            paths: PathDefaults {
                production_root: root.join("Apps"),
                data_root: root.join("Data"),
                config_root: root.join("Config"),
                logs_root: root.join("Logs"),
                cache_root: root.join("Cache"),
                backups_root: root.join("Backups"),
            },
            ui: UiPreferences::default(),
            runtime: RuntimePreferences::default(),
            ports: PortPreferences::default(),
            network: NetworkPreferences::default(),
        }
    }

    #[test]
    fn round_trip_preserves_values() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        let settings = sample(dir.path());
        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).unwrap(), settings);
    }

    #[test]
    fn defaults_are_inside_the_declared_limits() {
        let dir = tempdir();
        assert!(sample(dir.path()).violations().is_empty());

        let mut out_of_range = sample(dir.path());
        out_of_range.runtime.process_scan_interval_secs = 1;
        out_of_range.runtime.max_concurrent_builds = 0;
        out_of_range.ports.dev = PortRange { start: 80, end: 90 };
        out_of_range.network.bind_host = "0.0.0.0".to_string();

        let problems = out_of_range.violations();
        for expected in [
            "processScanIntervalSecs",
            "maxConcurrentBuilds",
            "ports.dev",
            "network.bindHost",
        ] {
            assert!(
                problems.iter().any(|p| p.contains(expected)),
                "{expected} missing from {problems:?}"
            );
        }
    }

    /// Settings written by an earlier build must keep loading; the new sections come in as defaults.
    #[test]
    fn settings_without_the_new_sections_load_with_defaults() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"schemaVersion":2,"paths":{"productionRoot":"a","dataRoot":"b","configRoot":"c","logsRoot":"d","cacheRoot":"e","backupsRoot":"f"}}"#,
        )
        .unwrap();

        let loaded = load_settings(&path).unwrap();
        assert_eq!(loaded.runtime, RuntimePreferences::default());
        assert_eq!(loaded.ports, PortPreferences::default());
        assert_eq!(loaded.network, NetworkPreferences::default());
        assert!(loaded.violations().is_empty());
    }

    #[test]
    fn newer_schema_version_is_rejected_and_file_untouched() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        let raw = serde_json::json!({
            "schemaVersion": 99,
            "paths": {
                "productionRoot": "a", "dataRoot": "b", "configRoot": "c",
                "logsRoot": "d", "cacheRoot": "e", "backupsRoot": "f"
            }
        })
        .to_string();
        fs::write(&path, &raw).unwrap();

        let err = load_settings(&path).unwrap_err();
        assert!(
            matches!(
                err,
                TmError::SchemaVersion {
                    found: 99,
                    supported: GLOBAL_SETTINGS_SCHEMA_VERSION
                }
            ),
            "{err:?}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    }

    #[test]
    fn unknown_fields_do_not_break_load() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        let settings = sample(dir.path());
        let mut value = serde_json::to_value(&settings).unwrap();
        value["futureKey"] = serde_json::json!(1);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();

        assert_eq!(load_settings(&path).unwrap(), settings);
    }

    #[test]
    fn save_creates_the_missing_config_directory() {
        let dir = tempdir();
        let path = dir
            .path()
            .join("not-yet")
            .join("config")
            .join("settings.json");
        let settings = sample(dir.path());

        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).unwrap(), settings);
    }

    #[test]
    fn failed_write_leaves_original_intact() {
        let dir = tempdir();
        let settings = sample(dir.path());
        // A directory at the target path cannot be replaced by rename on any platform.
        let path = dir.path().join("settings.json");
        fs::create_dir(&path).unwrap();

        assert!(save_settings(&path, &settings).is_err());
        assert!(path.is_dir(), "target was replaced");
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .map(|e| e.file_name())
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn utf8_bom_is_tolerated() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        let settings = sample(dir.path());
        let mut bytes = b"\xEF\xBB\xBF".to_vec();
        bytes.extend(serde_json::to_vec(&settings).unwrap());
        fs::write(&path, bytes).unwrap();

        assert_eq!(load_settings(&path).unwrap(), settings);
    }

    #[test]
    fn unicode_and_space_segments_round_trip() {
        let dir = tempdir();
        let nested = dir.path().join("Ứng dụng của tôi").join("thư mục mới");
        fs::create_dir_all(&nested).unwrap();
        let path = nested.join("settings.json");
        let settings = sample(&nested);

        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).unwrap(), settings);
    }

    #[test]
    fn concurrent_saves_never_leave_invalid_json() {
        let dir = tempdir();
        let path = dir.path().join("settings.json");
        let settings = sample(dir.path());
        save_settings(&path, &settings).unwrap();

        std::thread::scope(|scope| {
            for i in 0..4 {
                let path = path.clone();
                let mut mine = settings.clone();
                mine.paths.data_root = dir.path().join(format!("Data{i}"));
                scope.spawn(move || {
                    for _ in 0..25 {
                        save_settings(&path, &mine).unwrap();
                    }
                });
            }
        });

        assert!(load_settings(&path).is_ok());
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
