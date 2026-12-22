use std::path::Path;

use serde::Serialize;
use tm_domain::{GLOBAL_SETTINGS_SCHEMA_VERSION, TmError};
use tm_platform::Platform;

use crate::settings::{GlobalSettings, default_settings, load_settings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReport {
    pub platform: String,
    pub core_version: String,
    pub schema_version: u32,
    pub checks: Vec<Check>,
}

impl DoctorReport {
    pub fn is_healthy(&self) -> bool {
        !self.checks.iter().any(|c| c.status == CheckStatus::Fail)
    }
}

fn check(name: &str, status: CheckStatus, detail: impl Into<String>) -> Check {
    Check {
        name: name.to_string(),
        status,
        detail: detail.into(),
    }
}

fn writable_probe(name: &str, dir: Result<std::path::PathBuf, TmError>) -> Check {
    let dir = match dir {
        Ok(dir) => dir,
        Err(err) => return check(name, CheckStatus::Fail, err.to_string()),
    };
    let probe = dir.join(".tm-write-probe");
    let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&probe, b""));
    let _ = std::fs::remove_file(&probe);
    match result {
        Ok(()) => check(name, CheckStatus::Ok, dir.display().to_string()),
        Err(err) => check(name, CheckStatus::Fail, format!("{}: {err}", dir.display())),
    }
}

/// Nearest existing ancestor must be a directory; otherwise the root sits on a volume
/// or path that is not available right now, and "resolved" would be a lie.
fn unusable_root(root: &Path) -> Option<String> {
    match root.ancestors().find(|p| p.exists()) {
        Some(ancestor) if ancestor.is_dir() => None,
        Some(ancestor) => Some(format!(
            "{}: {} is not a directory",
            root.display(),
            ancestor.display()
        )),
        None => Some(format!(
            "{}: no existing ancestor, volume unavailable",
            root.display()
        )),
    }
}

fn roots_check(settings: &GlobalSettings, from_defaults: bool) -> Check {
    let roots = [
        &settings.paths.production_root,
        &settings.paths.data_root,
        &settings.paths.config_root,
        &settings.paths.logs_root,
        &settings.paths.cache_root,
        &settings.paths.backups_root,
    ];
    let relative: Vec<_> = roots
        .iter()
        .filter(|p| !p.is_absolute())
        .map(|p| p.display().to_string())
        .collect();
    if !relative.is_empty() {
        return check(
            "settings.values",
            CheckStatus::Fail,
            format!("non-absolute roots: {}", relative.join(", ")),
        );
    }
    let unusable: Vec<_> = roots.iter().filter_map(|p| unusable_root(p)).collect();
    if !unusable.is_empty() {
        return check("settings.values", CheckStatus::Fail, unusable.join("; "));
    }
    if from_defaults {
        check(
            "settings.values",
            CheckStatus::Ok,
            format!(
                "chưa có settings.json, dùng default: {}",
                settings.paths.data_root.display()
            ),
        )
    } else {
        check(
            "settings.values",
            CheckStatus::Ok,
            format!("6 roots resolved, schema {GLOBAL_SETTINGS_SCHEMA_VERSION}"),
        )
    }
}

/// Out-of-range values make the engine behave unpredictably, so say so instead of
/// silently clamping them at use time.
fn bounds_check(settings: &GlobalSettings) -> Check {
    let problems = settings.violations();
    if problems.is_empty() {
        check(
            "settings.bounds",
            CheckStatus::Ok,
            "runtime, ports, network",
        )
    } else {
        check("settings.bounds", CheckStatus::Fail, problems.join("; "))
    }
}

pub fn run_doctor(platform: &dyn Platform, settings_path: &Path) -> DoctorReport {
    let mut checks = vec![check("platform.detect", CheckStatus::Ok, platform.name())];
    checks.push(writable_probe("config.dir.writable", platform.config_dir()));
    checks.push(writable_probe("data.dir.writable", platform.data_dir()));

    let loaded: Result<GlobalSettings, TmError> = load_settings(settings_path);
    match &loaded {
        Ok(_) => checks.push(check(
            "settings.parse",
            CheckStatus::Ok,
            settings_path.display().to_string(),
        )),
        Err(TmError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => checks
            .push(check(
                "settings.parse",
                CheckStatus::Warn,
                format!(
                    "{}: not created yet, defaults will be used",
                    settings_path.display()
                ),
            )),
        Err(err) => checks.push(check("settings.parse", CheckStatus::Fail, err.to_string())),
    }

    match &loaded {
        Ok(settings) => {
            checks.push(roots_check(settings, false));
            checks.push(bounds_check(settings));
        }
        Err(TmError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            match default_settings(platform) {
                Ok(defaults) => {
                    checks.push(roots_check(&defaults, true));
                    checks.push(bounds_check(&defaults));
                }
                Err(err) => {
                    checks.push(check("settings.values", CheckStatus::Fail, err.to_string()))
                }
            }
        }
        Err(_) => {
            checks.push(check(
                "settings.values",
                CheckStatus::Warn,
                "skipped: settings not readable",
            ));
            checks.push(check(
                "settings.bounds",
                CheckStatus::Warn,
                "skipped: settings not readable",
            ));
        }
    }

    DoctorReport {
        platform: platform.name().to_string(),
        core_version: env!("CARGO_PKG_VERSION").to_string(),
        schema_version: loaded
            .as_ref()
            .map_or(GLOBAL_SETTINGS_SCHEMA_VERSION, |s| s.schema_version),
        checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FakePlatform, tempdir};
    use std::fs;
    use tm_platform::Platform;

    #[test]
    fn doctor_reports_six_checks_and_healthy_on_empty_config() {
        let dir = tempdir();
        let platform = FakePlatform::new(dir.path());
        let settings_path = platform.config_dir().unwrap().join("settings.json");

        let report = run_doctor(&platform, &settings_path);

        assert_eq!(report.checks.len(), 6, "{:?}", report.checks);
        assert!(report.is_healthy(), "{:?}", report.checks);
        let parse = report
            .checks
            .iter()
            .find(|c| c.name == "settings.parse")
            .unwrap();
        assert_eq!(parse.status, CheckStatus::Warn, "{parse:?}");

        let values = report
            .checks
            .iter()
            .find(|c| c.name == "settings.values")
            .unwrap();
        assert_eq!(values.status, CheckStatus::Ok, "{values:?}");
        assert!(values.detail.contains("default"), "{values:?}");

        let bounds = report
            .checks
            .iter()
            .find(|c| c.name == "settings.bounds")
            .unwrap();
        assert_eq!(bounds.status, CheckStatus::Ok, "{bounds:?}");
    }

    #[test]
    fn roots_on_an_unavailable_path_fail_instead_of_healthy() {
        let dir = tempdir();
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"not a directory").unwrap();
        let bogus = blocker.join("sub");
        let settings = crate::settings::GlobalSettings {
            schema_version: GLOBAL_SETTINGS_SCHEMA_VERSION,
            paths: crate::settings::PathDefaults {
                production_root: bogus.clone(),
                data_root: bogus.clone(),
                config_root: bogus.clone(),
                logs_root: bogus.clone(),
                cache_root: bogus.clone(),
                backups_root: bogus,
            },
            ui: crate::settings::UiPreferences::default(),
            runtime: crate::settings::RuntimePreferences::default(),
            ports: crate::settings::PortPreferences::default(),
            network: crate::settings::NetworkPreferences::default(),
        };

        let values = roots_check(&settings, false);
        assert_eq!(values.status, CheckStatus::Fail, "{values:?}");
        assert!(values.detail.contains("not a directory"), "{values:?}");
    }

    #[test]
    fn corrupt_settings_makes_doctor_unhealthy() {
        let dir = tempdir();
        let platform = FakePlatform::new(dir.path());
        let config = platform.config_dir().unwrap();
        fs::create_dir_all(&config).unwrap();
        let settings_path = config.join("settings.json");
        fs::write(&settings_path, "not json").unwrap();

        let report = run_doctor(&platform, &settings_path);

        let parse = report
            .checks
            .iter()
            .find(|c| c.name == "settings.parse")
            .unwrap();
        assert_eq!(parse.status, CheckStatus::Fail, "{parse:?}");
        assert!(!report.is_healthy());
    }

    #[test]
    fn future_schema_version_makes_doctor_unhealthy_and_names_it() {
        let dir = tempdir();
        let platform = FakePlatform::new(dir.path());
        let config = platform.config_dir().unwrap();
        fs::create_dir_all(&config).unwrap();
        let settings_path = config.join("settings.json");
        fs::write(
            &settings_path,
            r#"{"schemaVersion":99,"paths":{"productionRoot":"a","dataRoot":"b","configRoot":"c","logsRoot":"d","cacheRoot":"e","backupsRoot":"f"}}"#,
        )
        .unwrap();

        let report = run_doctor(&platform, &settings_path);
        let parse = report
            .checks
            .iter()
            .find(|c| c.name == "settings.parse")
            .unwrap();
        assert_eq!(parse.status, CheckStatus::Fail, "{parse:?}");
        assert!(parse.detail.contains("99"), "{parse:?}");
    }
}
