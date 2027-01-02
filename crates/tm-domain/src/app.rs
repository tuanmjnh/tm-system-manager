//! App identity, stack facts and the eight per-app roots.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::TmError;

/// Persisted registry document version.
pub const APP_REGISTRY_SCHEMA_VERSION: u32 = 1;

/// Paths are stored with forward slashes so a registry written on Windows reads the same
/// on every platform; deserialization accepts either separator.
pub mod path_serde {
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Deserializer, Serializer};

    fn to_json(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    fn from_json(value: String) -> PathBuf {
        PathBuf::from(value.replace('\\', "/"))
    }

    pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&to_json(path))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
        Ok(from_json(String::deserialize(deserializer)?))
    }

    pub mod opt {
        use serde::{Deserialize, Deserializer, Serializer};

        use super::*;

        pub fn serialize<S: Serializer>(
            path: &Option<PathBuf>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match path {
                Some(path) => serializer.serialize_some(&to_json(path)),
                None => serializer.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<PathBuf>, D::Error> {
            Ok(Option::<String>::deserialize(deserializer)?.map(from_json))
        }
    }
}

/// Lowercase slug used as the folder name for every per-app root.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppId(String);

impl AppId {
    pub fn parse(value: &str) -> Result<Self, TmError> {
        let valid = !value.is_empty()
            && value.len() <= 64
            && !value.starts_with('-')
            && !value.ends_with('-')
            && value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid {
            return Err(TmError::Config(format!(
                "'{value}' is not a valid app id (1-64 chars of a-z, 0-9 and '-', no leading or trailing '-')"
            )));
        }
        Ok(Self(value.to_string()))
    }

    /// `"TM Hub 2!"` becomes `"tm-hub-2"`; anything with no usable character becomes `"app"`.
    pub fn slugify(name: &str) -> Self {
        let mut out = String::with_capacity(name.len());
        for c in name.chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c.to_ascii_lowercase());
            } else if !out.ends_with('-') {
                out.push('-');
            }
        }
        let trimmed = out.trim_matches('-');
        let cut = match trimmed.char_indices().take_while(|(i, _)| *i < 64).last() {
            Some((i, c)) => &trimmed[..i + c.len_utf8()],
            None => "",
        }
        .trim_end_matches('-');
        if cut.is_empty() {
            Self("app".to_string())
        } else {
            Self(cut.to_string())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PathKey {
    Manager,
    Staging,
    Releases,
    Data,
    Config,
    Logs,
    Cache,
    Backups,
}

impl PathKey {
    pub const ALL: [PathKey; 8] = [
        PathKey::Manager,
        PathKey::Staging,
        PathKey::Releases,
        PathKey::Data,
        PathKey::Config,
        PathKey::Logs,
        PathKey::Cache,
        PathKey::Backups,
    ];

    pub fn parse(value: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|key| key.as_str() == value)
            .ok_or_else(|| format!("unknown path key '{value}'"))
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PathKey::Manager => "manager",
            PathKey::Staging => "staging",
            PathKey::Releases => "releases",
            PathKey::Data => "data",
            PathKey::Config => "config",
            PathKey::Logs => "logs",
            PathKey::Cache => "cache",
            PathKey::Backups => "backups",
        }
    }
}

impl fmt::Display for PathKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StackKind {
    Node,
    Nuxt,
    Next,
    Vite,
    Rust,
    Generic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageManager {
    Pnpm,
    Npm,
    Yarn,
    Bun,
}

impl PackageManager {
    pub fn as_str(self) -> &'static str {
        match self {
            PackageManager::Pnpm => "pnpm",
            PackageManager::Npm => "npm",
            PackageManager::Yarn => "yarn",
            PackageManager::Bun => "bun",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackInfo {
    pub kind: StackKind,
    pub package_manager: Option<PackageManager>,
    /// Files or dependency names that proved the guess; empty for `Generic`.
    pub evidence: Vec<String>,
}

impl StackInfo {
    pub fn generic() -> Self {
        Self {
            kind: StackKind::Generic,
            package_manager: None,
            evidence: Vec::new(),
        }
    }
}

/// `None` means "use the global default"; effective paths are computed, never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPathOverrides {
    #[serde(default, with = "path_serde::opt")]
    pub manager_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub staging_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub releases_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub data_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub config_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub logs_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub cache_root: Option<PathBuf>,
    #[serde(default, with = "path_serde::opt")]
    pub backups_root: Option<PathBuf>,
}

impl AppPathOverrides {
    pub fn set(&mut self, key: PathKey, value: PathBuf) {
        let value = PathBuf::from(value.to_string_lossy().replace('\\', "/"));
        match key {
            PathKey::Manager => self.manager_root = Some(value),
            PathKey::Staging => self.staging_root = Some(value),
            PathKey::Releases => self.releases_root = Some(value),
            PathKey::Data => self.data_root = Some(value),
            PathKey::Config => self.config_root = Some(value),
            PathKey::Logs => self.logs_root = Some(value),
            PathKey::Cache => self.cache_root = Some(value),
            PathKey::Backups => self.backups_root = Some(value),
        }
    }

    pub fn reset(&mut self, key: PathKey) {
        match key {
            PathKey::Manager => self.manager_root = None,
            PathKey::Staging => self.staging_root = None,
            PathKey::Releases => self.releases_root = None,
            PathKey::Data => self.data_root = None,
            PathKey::Config => self.config_root = None,
            PathKey::Logs => self.logs_root = None,
            PathKey::Cache => self.cache_root = None,
            PathKey::Backups => self.backups_root = None,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The eight roots after defaults and overrides are applied. Never persisted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectivePaths {
    #[serde(with = "path_serde")]
    pub manager_root: PathBuf,
    #[serde(with = "path_serde")]
    pub staging_root: PathBuf,
    #[serde(with = "path_serde")]
    pub releases_root: PathBuf,
    #[serde(with = "path_serde")]
    pub data_root: PathBuf,
    #[serde(with = "path_serde")]
    pub config_root: PathBuf,
    #[serde(with = "path_serde")]
    pub logs_root: PathBuf,
    #[serde(with = "path_serde")]
    pub cache_root: PathBuf,
    #[serde(with = "path_serde")]
    pub backups_root: PathBuf,
}

/// Global roots that every app defaults to (spec §3.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathTemplate {
    pub production_root: PathBuf,
    pub data_root: PathBuf,
    pub config_root: PathBuf,
    pub logs_root: PathBuf,
    pub cache_root: PathBuf,
    pub backups_root: PathBuf,
}

impl EffectivePaths {
    pub fn resolve(app: &AppRecord, template: &PathTemplate) -> Self {
        let slug = app.id.as_str();
        let manager_root = app
            .paths
            .manager_root
            .clone()
            .unwrap_or_else(|| app.source_root.join(".tm-app-manager"));
        // Staging follows an overridden manager root, but a staging override wins.
        let staging_root = app
            .paths
            .staging_root
            .clone()
            .unwrap_or_else(|| manager_root.join("staging"));
        Self {
            manager_root,
            staging_root,
            releases_root: app
                .paths
                .releases_root
                .clone()
                .unwrap_or_else(|| template.production_root.join(slug).join("releases")),
            data_root: app
                .paths
                .data_root
                .clone()
                .unwrap_or_else(|| template.data_root.join(slug)),
            config_root: app
                .paths
                .config_root
                .clone()
                .unwrap_or_else(|| template.config_root.join(slug)),
            logs_root: app
                .paths
                .logs_root
                .clone()
                .unwrap_or_else(|| template.logs_root.join(slug)),
            cache_root: app
                .paths
                .cache_root
                .clone()
                .unwrap_or_else(|| template.cache_root.join(slug)),
            backups_root: app
                .paths
                .backups_root
                .clone()
                .unwrap_or_else(|| template.backups_root.join(slug)),
        }
    }

    pub fn get(&self, key: PathKey) -> &Path {
        match key {
            PathKey::Manager => &self.manager_root,
            PathKey::Staging => &self.staging_root,
            PathKey::Releases => &self.releases_root,
            PathKey::Data => &self.data_root,
            PathKey::Config => &self.config_root,
            PathKey::Logs => &self.logs_root,
            PathKey::Cache => &self.cache_root,
            PathKey::Backups => &self.backups_root,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRecord {
    pub id: AppId,
    pub name: String,
    #[serde(with = "path_serde")]
    pub source_root: PathBuf,
    #[serde(default)]
    pub tags: Vec<String>,
    pub stack: StackInfo,
    #[serde(default)]
    pub paths: AppPathOverrides,
    pub created_at_unix: u64,
}

impl AppRecord {
    pub fn new(id: AppId, name: String, source_root: PathBuf, stack: StackInfo) -> Self {
        let created_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or_default();
        let source_root = PathBuf::from(source_root.to_string_lossy().replace('\\', "/"));
        Self {
            id,
            name,
            source_root,
            tags: Vec::new(),
            stack,
            paths: AppPathOverrides::default(),
            created_at_unix,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, source_root: impl Into<PathBuf>) -> AppRecord {
        AppRecord::new(
            AppId::parse(id).unwrap(),
            id.to_string(),
            source_root.into(),
            StackInfo::generic(),
        )
    }

    fn template(root: &str) -> PathTemplate {
        PathTemplate {
            production_root: PathBuf::from(format!("{root}/Apps")),
            data_root: PathBuf::from(format!("{root}/Data")),
            config_root: PathBuf::from(format!("{root}/Config")),
            logs_root: PathBuf::from(format!("{root}/Logs")),
            cache_root: PathBuf::from(format!("{root}/Cache")),
            backups_root: PathBuf::from(format!("{root}/Backups")),
        }
    }

    #[test]
    fn slug_rejects_traversal_and_empty() {
        assert!(AppId::parse("tm-hub").is_ok());
        assert!(AppId::parse("../etc").is_err());
        assert!(AppId::parse("").is_err());
        assert!(AppId::parse("TM Hub").is_err());
        assert!(AppId::parse("-tm").is_err());
        assert!(AppId::parse(&"a".repeat(65)).is_err());
        assert_eq!(AppId::slugify("TM Hub 2!").as_str(), "tm-hub-2");
        assert_eq!(AppId::slugify("///").as_str(), "app");
    }

    #[test]
    fn effective_paths_use_defaults_then_overrides() {
        let app = record("tm-hub", "D:/src/tm-hub");
        let p = EffectivePaths::resolve(&app, &template("D:/data-root"));
        assert_eq!(
            p.manager_root,
            PathBuf::from("D:/src/tm-hub/.tm-app-manager")
        );
        assert_eq!(
            p.staging_root,
            PathBuf::from("D:/src/tm-hub/.tm-app-manager/staging")
        );
        assert_eq!(
            p.releases_root,
            PathBuf::from("D:/data-root/Apps/tm-hub/releases")
        );
        assert_eq!(p.data_root, PathBuf::from("D:/data-root/Data/tm-hub"));
        assert_eq!(p.logs_root, PathBuf::from("D:/data-root/Logs/tm-hub"));

        let mut over = record("tm-hub", "D:/src/tm-hub");
        over.paths.staging_root = Some(PathBuf::from("E:/fast/tm-hub"));
        over.paths.data_root = Some(PathBuf::from("E:/persist/tm-hub"));
        let p = EffectivePaths::resolve(&over, &template("D:/data-root"));
        assert_eq!(p.staging_root, PathBuf::from("E:/fast/tm-hub"));
        assert_eq!(p.data_root, PathBuf::from("E:/persist/tm-hub"));
        assert_eq!(
            p.releases_root,
            PathBuf::from("D:/data-root/Apps/tm-hub/releases")
        );
    }

    #[test]
    fn manager_override_moves_the_staging_default_but_not_other_roots() {
        let mut app = record("tm-hub", "D:/src/tm-hub");
        app.paths.manager_root = Some(PathBuf::from("E:/state/tm-hub"));
        let p = EffectivePaths::resolve(&app, &template("D:/data-root"));
        assert_eq!(p.staging_root, PathBuf::from("E:/state/tm-hub/staging"));
        assert_eq!(p.config_root, PathBuf::from("D:/data-root/Config/tm-hub"));
    }

    #[test]
    fn path_key_round_trips_and_rejects_unknown() {
        for key in PathKey::ALL {
            assert_eq!(PathKey::parse(key.as_str()).unwrap(), key);
        }
        assert!(PathKey::parse("source").is_err());
    }

    #[test]
    fn record_json_uses_forward_slashes_and_camel_case() {
        let app = record("tm-hub", "D:\\src\\tm-hub");
        let json: serde_json::Value = serde_json::to_value(&app).unwrap();
        assert_eq!(json["sourceRoot"], "D:/src/tm-hub");
        assert_eq!(json["stack"]["kind"], "generic");
        assert!(json["paths"]["stagingRoot"].is_null());

        let back: AppRecord = serde_json::from_value(json).unwrap();
        assert_eq!(back, app);
    }

    #[test]
    fn overrides_set_and_reset_per_key() {
        let mut paths = AppPathOverrides::default();
        paths.set(PathKey::Data, PathBuf::from("E:/d"));
        paths.set(PathKey::Logs, PathBuf::from("E:/l"));
        paths.reset(PathKey::Data);
        assert!(paths.data_root.is_none());
        assert_eq!(paths.logs_root, Some(PathBuf::from("E:/l")));
        paths.clear();
        assert_eq!(paths, AppPathOverrides::default());
    }
}
