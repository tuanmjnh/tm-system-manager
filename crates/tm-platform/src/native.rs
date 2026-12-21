use std::path::PathBuf;

use directories::BaseDirs;
use tm_domain::TmError;

use crate::Platform;

const APP_DIR: &str = "tm-app-manager";
/// Overrides the manager root, e.g. for a portable install or an isolated test run.
/// Must be an absolute path.
pub const ROOT_ENV: &str = "TM_APP_MANAGER_ROOT";

/// Uses OS user directories through the `directories` crate, so no Windows-only API leaks in.
pub struct NativePlatform;

fn base_dirs() -> Result<BaseDirs, TmError> {
    BaseDirs::new().ok_or_else(|| TmError::Platform("cannot determine user directories".into()))
}

/// Rejects a relative override: a relative root would resolve against the current
/// working directory and write data somewhere nobody chose.
fn override_root(value: &std::ffi::OsStr) -> Result<PathBuf, TmError> {
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(TmError::Platform(format!(
            "{ROOT_ENV} must be an absolute path, got: {}",
            path.display()
        )));
    }
    Ok(path)
}

fn env_override() -> Result<Option<PathBuf>, TmError> {
    match std::env::var_os(ROOT_ENV) {
        Some(value) if !value.is_empty() => override_root(&value).map(Some),
        _ => Ok(None),
    }
}

fn app_root() -> Result<PathBuf, TmError> {
    match env_override()? {
        Some(root) => Ok(root),
        None => Ok(base_dirs()?.config_dir().join(APP_DIR)),
    }
}

/// Mutable, bulky data lives under the local (non-roaming) application data directory,
/// so releases, caches and logs are not synced with a roaming profile.
fn app_data_root() -> Result<PathBuf, TmError> {
    match env_override()? {
        Some(root) => Ok(root),
        None => Ok(base_dirs()?.data_local_dir().join(APP_DIR)),
    }
}

impl Platform for NativePlatform {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn config_dir(&self) -> Result<PathBuf, TmError> {
        Ok(app_root()?.join("config"))
    }

    fn data_dir(&self) -> Result<PathBuf, TmError> {
        Ok(app_data_root()?.join("data"))
    }

    fn temp_dir(&self) -> Result<PathBuf, TmError> {
        Ok(std::env::temp_dir())
    }

    fn home_dir(&self) -> Result<PathBuf, TmError> {
        Ok(base_dirs()?.home_dir().to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Platform;

    #[test]
    fn dirs_are_absolute_and_app_scoped() {
        let p = NativePlatform;
        let cfg = p.config_dir().unwrap();
        assert!(cfg.is_absolute(), "{cfg:?}");
        assert!(p.data_dir().unwrap().is_absolute());
        assert!(p.temp_dir().unwrap().is_absolute());
        if std::env::var_os(ROOT_ENV).is_none() {
            assert!(cfg.to_string_lossy().contains("tm-app-manager"), "{cfg:?}");
        }
    }

    #[test]
    fn relative_root_override_is_rejected() {
        let err = override_root(std::ffi::OsStr::new("..\\relroot")).unwrap_err();
        assert!(err.to_string().contains("absolute"), "{err}");
    }

    #[test]
    fn name_is_not_windows_hardcoded_on_other_os() {
        let expected = if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };
        assert_eq!(NativePlatform.name(), expected);
    }
}
