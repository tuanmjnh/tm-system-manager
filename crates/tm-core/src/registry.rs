//! The app registry: one versioned JSON document, written atomically, never self-repaired.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tm_domain::{APP_REGISTRY_SCHEMA_VERSION, AppId, AppRecord, TmError};
use tm_platform::Platform;

use crate::atomic::write_atomic;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRegistry {
    pub schema_version: u32,
    #[serde(default)]
    pub apps: Vec<AppRecord>,
}

impl Default for AppRegistry {
    fn default() -> Self {
        Self {
            schema_version: APP_REGISTRY_SCHEMA_VERSION,
            apps: Vec::new(),
        }
    }
}

pub fn registry_path(platform: &dyn Platform) -> Result<PathBuf, TmError> {
    Ok(platform.data_dir()?.join("registry.json"))
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

/// A missing file is an empty registry. Anything else (unreadable, unparseable, newer schema)
/// is an error and the file is left byte-identical: a damaged registry is never "repaired"
/// into an empty one, because that would silently forget every registered app.
pub fn load_registry(path: &Path) -> Result<AppRegistry, TmError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(AppRegistry::default()),
        Err(source) => {
            return Err(TmError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let registry: AppRegistry = serde_json::from_slice(bytes).map_err(|source| {
        TmError::Config(format!(
            "{} is not valid registry JSON: {source}",
            path.display()
        ))
    })?;
    if registry.schema_version > APP_REGISTRY_SCHEMA_VERSION {
        return Err(TmError::SchemaVersion {
            found: registry.schema_version,
            supported: APP_REGISTRY_SCHEMA_VERSION,
        });
    }
    Ok(registry)
}

pub fn save_registry(path: &Path, registry: &AppRegistry) -> Result<(), TmError> {
    if registry.schema_version > APP_REGISTRY_SCHEMA_VERSION {
        return Err(TmError::SchemaVersion {
            found: registry.schema_version,
            supported: APP_REGISTRY_SCHEMA_VERSION,
        });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| TmError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    if path.exists() {
        let backup = backup_path(path);
        std::fs::copy(path, &backup).map_err(|source| TmError::Io {
            path: backup,
            source,
        })?;
    }
    let mut bytes = serde_json::to_vec_pretty(registry)
        .map_err(|source| TmError::Config(format!("cannot serialize registry: {source}")))?;
    bytes.push(b'\n');
    write_atomic(path, &bytes)
}

pub fn find_app<'a>(registry: &'a AppRegistry, id: &AppId) -> Result<&'a AppRecord, TmError> {
    registry
        .apps
        .iter()
        .find(|app| &app.id == id)
        .ok_or_else(|| TmError::NotFound(format!("no app with id '{id}'")))
}

pub fn add_app(registry: &mut AppRegistry, app: AppRecord) -> Result<(), TmError> {
    if registry.apps.iter().any(|existing| existing.id == app.id) {
        return Err(TmError::Config(format!(
            "an app with id '{}' already exists",
            app.id
        )));
    }
    registry.apps.push(app);
    Ok(())
}

pub fn remove_app(registry: &mut AppRegistry, id: &AppId) -> Result<AppRecord, TmError> {
    let index = registry
        .apps
        .iter()
        .position(|app| &app.id == id)
        .ok_or_else(|| TmError::NotFound(format!("no app with id '{id}'")))?;
    Ok(registry.apps.remove(index))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tm_domain::{AppId, PathTemplate, StackInfo};

    use super::*;
    use crate::test_support::tempdir;

    fn record(id: &str, source_root: PathBuf) -> AppRecord {
        AppRecord::new(
            AppId::parse(id).unwrap(),
            id.to_string(),
            source_root,
            StackInfo::generic(),
        )
    }

    #[test]
    fn missing_file_is_an_empty_registry() {
        let dir = tempdir();
        let registry = load_registry(&dir.path().join("registry.json")).unwrap();
        assert!(registry.apps.is_empty());
        assert_eq!(registry.schema_version, APP_REGISTRY_SCHEMA_VERSION);
    }

    #[test]
    fn damaged_file_errors_and_is_never_rewritten() {
        let dir = tempdir();
        let path = dir.path().join("registry.json");
        fs::write(&path, b"{not json").unwrap();
        let before = fs::read(&path).unwrap();

        assert!(matches!(load_registry(&path), Err(TmError::Config(_))));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!backup_path(&path).exists());
    }

    #[test]
    fn save_keeps_previous_file_as_backup() {
        let dir = tempdir();
        let path = dir.path().join("data").join("registry.json");
        let mut registry = AppRegistry::default();
        save_registry(&path, &registry).unwrap();
        registry.apps.push(record("a", dir.path().join("src/a")));
        save_registry(&path, &registry).unwrap();

        let backup = fs::read_to_string(backup_path(&path)).unwrap();
        assert!(backup.contains("\"apps\": []"), "{backup}");
        assert_eq!(load_registry(&path).unwrap().apps.len(), 1);
    }

    #[test]
    fn duplicate_ids_are_rejected_without_mutating() {
        let mut registry = AppRegistry::default();
        add_app(&mut registry, record("a", PathBuf::from("D:/a"))).unwrap();
        assert!(add_app(&mut registry, record("a", PathBuf::from("D:/b"))).is_err());
        assert_eq!(registry.apps.len(), 1);
    }

    #[test]
    fn remove_reports_the_removed_record_and_missing_ids() {
        let mut registry = AppRegistry::default();
        add_app(&mut registry, record("a", PathBuf::from("D:/a"))).unwrap();
        let id = AppId::parse("a").unwrap();

        assert_eq!(
            remove_app(&mut registry, &id).unwrap().source_root,
            PathBuf::from("D:/a")
        );
        assert!(registry.apps.is_empty());
        assert!(matches!(
            remove_app(&mut registry, &id),
            Err(TmError::NotFound(_))
        ));
    }

    #[test]
    fn newer_schema_is_rejected_without_touching_the_file() {
        let dir = tempdir();
        let path = dir.path().join("registry.json");
        let body = br#"{"schemaVersion":99,"apps":[]}"#;
        fs::write(&path, body).unwrap();

        assert!(matches!(
            load_registry(&path),
            Err(TmError::SchemaVersion {
                found: 99,
                supported: 1
            })
        ));
        assert_eq!(fs::read(&path).unwrap(), body);
    }

    #[test]
    fn registry_path_lives_in_the_platform_data_directory() {
        let dir = tempdir();
        let platform = crate::test_support::FakePlatform::new(dir.path());
        assert_eq!(
            registry_path(&platform).unwrap(),
            dir.path().join("data/registry.json")
        );
    }

    #[test]
    fn template_follows_global_settings() {
        let dir = tempdir();
        let platform = crate::test_support::FakePlatform::new(dir.path());
        let settings = crate::settings::default_settings(&platform).unwrap();
        let template: PathTemplate = settings.template();
        assert_eq!(
            template,
            PathTemplate {
                production_root: settings.paths.production_root.clone(),
                data_root: settings.paths.data_root.clone(),
                config_root: settings.paths.config_root.clone(),
                logs_root: settings.paths.logs_root.clone(),
                cache_root: settings.paths.cache_root.clone(),
                backups_root: settings.paths.backups_root.clone(),
            }
        );
    }
}
