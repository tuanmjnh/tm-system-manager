//! Data Manager module foundation (Phase 3).
//!
//! Mirrors the canonical provider descriptors and connection profile contract from
//! `tm-data-manager` without depending on GPUI or storing plaintext secrets.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use rusqlite::{types::ValueRef, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Hard ceiling for interactive table browse (matches `tm-data-manager`).
pub const PREVIEW_ROW_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Postgresql,
    Mysql,
    Mongodb,
    Sqlite,
    Rest,
}

/// External multi-connection providers. SQLite is intentionally excluded because it is
/// a single, built-in hardcoded database (`udmt.db`).
pub const EXTERNAL_PROVIDERS: [ProviderId; 4] = [
    ProviderId::Postgresql,
    ProviderId::Mysql,
    ProviderId::Mongodb,
    ProviderId::Rest,
];

pub const ALL_ENVIRONMENTS: [Environment; 5] = [
    Environment::Local,
    Environment::Development,
    Environment::Staging,
    Environment::Production,
    Environment::Custom,
];

impl ProviderId {
    pub const fn as_str(self) -> &'static str {
        match self {
            ProviderId::Postgresql => "postgresql",
            ProviderId::Mysql => "mysql",
            ProviderId::Mongodb => "mongodb",
            ProviderId::Sqlite => "sqlite",
            ProviderId::Rest => "rest",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            ProviderId::Postgresql => "PostgreSQL",
            ProviderId::Mysql => "MySQL / MariaDB",
            ProviderId::Mongodb => "MongoDB",
            ProviderId::Sqlite => "SQLite",
            ProviderId::Rest => "REST Connector",
        }
    }

    pub fn next_external(self) -> Self {
        let idx = EXTERNAL_PROVIDERS
            .iter()
            .position(|&p| p == self)
            .unwrap_or(0);
        EXTERNAL_PROVIDERS[(idx + 1) % EXTERNAL_PROVIDERS.len()]
    }

    pub const fn default_local_fields(self) -> (&'static str, &'static str) {
        match self {
            ProviderId::Postgresql => ("Local PostgreSQL", "127.0.0.1:5432/postgres"),
            ProviderId::Mysql => ("Local MySQL", "127.0.0.1:3306/mysql"),
            ProviderId::Mongodb => ("Local MongoDB", "mongodb://127.0.0.1:27017/test"),
            ProviderId::Rest => ("Local REST API", "http://127.0.0.1:8080/api"),
            ProviderId::Sqlite => ("Built-in SQLite", "udmt.db"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Local,
    Development,
    Staging,
    Production,
    Custom,
}

impl Environment {
    pub const fn label(self) -> &'static str {
        match self {
            Environment::Local => "Local",
            Environment::Development => "Development",
            Environment::Staging => "Staging",
            Environment::Production => "Production",
            Environment::Custom => "Custom",
        }
    }

    pub fn next(self) -> Self {
        let idx = ALL_ENVIRONMENTS.iter().position(|&e| e == self).unwrap_or(0);
        ALL_ENVIRONMENTS[(idx + 1) % ALL_ENVIRONMENTS.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityId {
    TestConnection,
    DiscoverResources,
    ReadData,
    WriteData,
    SchemaRead,
    SchemaWrite,
    BulkWrite,
    Transactions,
    ConsistentSnapshot,
    Query,
    IncrementalRead,
    NativeBackup,
    NativeRestore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderDescriptor {
    pub id: ProviderId,
    pub display_name: &'static str,
    pub category: &'static str,
    /// Explicitly false until the native Rust adapter and its integration tests exist.
    pub native_adapter_ready: bool,
}

pub const BUILT_IN_PROVIDERS: [ProviderDescriptor; 5] = [
    ProviderDescriptor {
        id: ProviderId::Postgresql,
        display_name: "PostgreSQL",
        category: "SQL",
        native_adapter_ready: false,
    },
    ProviderDescriptor {
        id: ProviderId::Mysql,
        display_name: "MySQL / MariaDB",
        category: "SQL",
        native_adapter_ready: false,
    },
    ProviderDescriptor {
        id: ProviderId::Mongodb,
        display_name: "MongoDB",
        category: "Document",
        native_adapter_ready: false,
    },
    ProviderDescriptor {
        id: ProviderId::Sqlite,
        display_name: "SQLite",
        category: "Embedded SQL",
        native_adapter_ready: true,
    },
    ProviderDescriptor {
        id: ProviderId::Rest,
        display_name: "REST Connector",
        category: "HTTP API",
        native_adapter_ready: false,
    },
];

/// Connection profile metadata. Never stores raw credentials — only an opaque
/// `secret_ref` resolved through the OS-backed secure store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProfile {
    pub id: String,
    pub name: String,
    pub provider_id: ProviderId,
    pub environment: Environment,
    pub endpoint_hint: String,
    pub secret_ref: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqliteTableInfo {
    pub name: String,
    pub row_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqliteInspectResult {
    pub path: PathBuf,
    pub tables: Vec<SqliteTableInfo>,
}

/// Safely double-quotes a SQLite identifier to avoid injection on table names.
fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqliteColumnInfo {
    pub name: String,
    pub declared_type: String,
    pub not_null: bool,
    pub primary_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqliteTablePreview {
    pub table: String,
    pub columns: Vec<SqliteColumnInfo>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportResult {
    pub output_path: PathBuf,
    pub row_count: u64,
    pub sha256_hex: String,
}

fn value_ref_to_json(val: ValueRef<'_>) -> serde_json::Value {
    match val {
        ValueRef::Null => serde_json::Value::Null,
        ValueRef::Integer(i) => serde_json::json!(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        ValueRef::Text(bytes) => {
            serde_json::Value::String(String::from_utf8_lossy(bytes).into_owned())
        }
        ValueRef::Blob(bytes) => serde_json::Value::String(format!("0x{}", hex::encode(bytes))),
    }
}

fn value_ref_to_display(val: ValueRef<'_>) -> String {
    match val {
        ValueRef::Null => "NULL".to_string(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        ValueRef::Blob(bytes) => format!("<blob {} bytes>", bytes.len()),
    }
}

fn open_read_only(path: &Path) -> Result<Connection, String> {
    if !path.exists() {
        return Err(format!("SQLite file does not exist: {}", path.display()));
    }
    Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|err| format!("Failed to open SQLite database: {err}"))
}

fn read_table_columns(conn: &Connection, table: &str) -> Result<Vec<SqliteColumnInfo>, String> {
    let pragma = format!("PRAGMA table_info({})", quote_ident(table));
    let mut stmt = conn
        .prepare(&pragma)
        .map_err(|err| format!("Failed to inspect columns of '{table}': {err}"))?;
    let cols = stmt
        .query_map([], |row| {
            Ok(SqliteColumnInfo {
                name: row.get::<_, String>(1)?,
                declared_type: row.get::<_, String>(2)?,
                not_null: row.get::<_, i64>(3)? != 0,
                primary_key: row.get::<_, i64>(5)? != 0,
            })
        })
        .map_err(|err| format!("Failed to read columns of '{table}': {err}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| format!("Failed to collect columns of '{table}': {err}"))?;
    Ok(cols)
}

/// Opens a SQLite table strictly read-only, returns column schema and up to `limit` rows.
pub fn preview_sqlite_table_read_only(
    path: &Path,
    table: &str,
    limit: usize,
) -> Result<SqliteTablePreview, String> {
    let conn = open_read_only(path)?;
    let columns = read_table_columns(&conn, table)?;
    let effective_limit = limit.clamp(1, PREVIEW_ROW_LIMIT);
    let sql = format!(
        "SELECT * FROM {} LIMIT {}",
        quote_ident(table),
        effective_limit + 1
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| format!("Failed to query table '{table}': {err}"))?;
    let col_count = columns.len();
    let mut rows = Vec::new();
    let mut truncated = false;
    let mut query_rows = stmt
        .query([])
        .map_err(|err| format!("Failed to execute preview query on '{table}': {err}"))?;
    while let Some(row) = query_rows
        .next()
        .map_err(|err| format!("Failed to read preview row: {err}"))?
    {
        if rows.len() == effective_limit {
            truncated = true;
            break;
        }
        let mut cells = Vec::with_capacity(col_count);
        for idx in 0..col_count {
            let val = row
                .get_ref(idx)
                .map_err(|err| format!("Failed to read cell value: {err}"))?;
            cells.push(value_ref_to_display(val));
        }
        rows.push(cells);
    }

    Ok(SqliteTablePreview {
        table: table.to_string(),
        columns,
        rows,
        truncated,
    })
}

/// Exports a SQLite table as UTF-8 JSON Lines and returns its SHA-256 hex digest.
pub fn export_sqlite_table_jsonl(
    db_path: &Path,
    table: &str,
    output_path: &Path,
) -> Result<ExportResult, String> {
    let conn = open_read_only(db_path)?;
    let columns = read_table_columns(&conn, table)?;
    let file = File::create(output_path).map_err(|err| {
        format!(
            "Failed to create export file '{}': {err}",
            output_path.display()
        )
    })?;
    let mut writer = BufWriter::new(file);
    let mut hasher = Sha256::new();

    let sql = format!("SELECT * FROM {}", quote_ident(table));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| format!("Failed to prepare export query for '{table}': {err}"))?;
    let mut query_rows = stmt
        .query([])
        .map_err(|err| format!("Failed to execute export query for '{table}': {err}"))?;

    let mut row_count: u64 = 0;
    while let Some(row) = query_rows
        .next()
        .map_err(|err| format!("Failed to read export row: {err}"))?
    {
        let mut obj = serde_json::Map::with_capacity(columns.len());
        for (idx, col) in columns.iter().enumerate() {
            let val = row
                .get_ref(idx)
                .map_err(|err| format!("Failed to read export cell: {err}"))?;
            obj.insert(col.name.clone(), value_ref_to_json(val));
        }
        let mut line = serde_json::to_vec(&serde_json::Value::Object(obj))
            .map_err(|err| format!("Failed to serialize row to JSON: {err}"))?;
        line.push(b'\n');
        hasher.update(&line);
        writer
            .write_all(&line)
            .map_err(|err| format!("Failed to write export line: {err}"))?;
        row_count += 1;
    }

    writer
        .flush()
        .map_err(|err| format!("Failed to flush export file: {err}"))?;

    Ok(ExportResult {
        output_path: output_path.to_path_buf(),
        row_count,
        sha256_hex: hex::encode(hasher.finalize()),
    })
}

/// Opens a SQLite database strictly in read-only mode, lists user tables, and counts rows.
pub fn inspect_sqlite_read_only(path: &Path) -> Result<SqliteInspectResult, String> {
    let conn = open_read_only(path)?;

    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(|err| format!("Failed to query sqlite_master: {err}"))?;

    let table_names: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|err| format!("Failed to read table names: {err}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| format!("Failed to collect table names: {err}"))?;

    let mut tables = Vec::with_capacity(table_names.len());
    for name in table_names {
        let count_sql = format!("SELECT COUNT(*) FROM {}", quote_ident(&name));
        let row_count: i64 = conn
            .query_row(&count_sql, [], |row| row.get(0))
            .map_err(|err| format!("Failed to count rows in '{name}': {err}"))?;
        tables.push(SqliteTableInfo {
            name,
            row_count: row_count.max(0) as u64,
        });
    }

    Ok(SqliteInspectResult {
        path: path.to_path_buf(),
        tables,
    })
}

#[derive(Clone, Debug, Default)]
pub struct DataManagerSnapshot {
    pub data_dir: Option<PathBuf>,
    pub db_path: Option<PathBuf>,
    pub db_exists: bool,
    pub artifacts_dir_exists: bool,
    pub logs_dir_exists: bool,
    pub sqlite_inspect: Option<Result<SqliteInspectResult, String>>,
    pub profiles: Vec<ConnectionProfile>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    /// Schedule cadence: "daily", "weekly", or "manual".
    #[serde(default = "default_backup_interval")]
    pub interval: String,
    #[serde(default)]
    pub target_dir: String,
    /// Retention count: keep only the newest N timestamp backups per project/env (0 = keep all).
    #[serde(default)]
    pub keep_last_n: usize,
}

fn default_backup_interval() -> String {
    "daily".to_string()
}

impl Default for BackupScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval: default_backup_interval(),
            target_dir: String::new(),
            keep_last_n: 0,
        }
    }
}

impl BackupScheduleConfig {
    pub fn file_path(app_data_dir: &Path) -> PathBuf {
        app_data_dir.join("data-manager-backup.json")
    }

    pub fn load(app_data_dir: Option<&Path>) -> Self {
        let Some(dir) = app_data_dir else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(Self::file_path(dir)) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, app_data_dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("Failed to create backup config dir: {e}"))?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize backup schedule: {e}"))?;
        std::fs::write(Self::file_path(app_data_dir), json)
            .map_err(|e| format!("Failed to write backup schedule: {e}"))
    }

    pub fn next_interval(&self) -> String {
        match self.interval.as_str() {
            "daily" => "weekly".to_string(),
            "weekly" => "manual".to_string(),
            _ => "daily".to_string(),
        }
    }

    /// Returns the configured backup/restore root folder, falling back to
    /// `DEFAULT_MONGO_BACKUP_ROOT` when unset or blank.
    pub fn effective_root(&self) -> PathBuf {
        let trimmed = self.target_dir.trim();
        if trimmed.is_empty() {
            PathBuf::from(DEFAULT_MONGO_BACKUP_ROOT)
        } else {
            PathBuf::from(trimmed)
        }
    }
}

pub fn profiles_file_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("data-manager-profiles.json")
}

pub fn load_profiles(app_data_dir: Option<&Path>) -> Vec<ConnectionProfile> {
    let Some(dir) = app_data_dir else {
        return Vec::new();
    };
    let path = profiles_file_path(dir);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_profiles(app_data_dir: &Path, profiles: &[ConnectionProfile]) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir)
        .map_err(|e| format!("Failed to create Data Manager config dir: {e}"))?;
    let path = profiles_file_path(app_data_dir);
    let json = serde_json::to_string_pretty(profiles)
        .map_err(|e| format!("Failed to serialize connection profiles: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Failed to write connection profiles: {e}"))
}

pub fn validate_profile(profile: &ConnectionProfile) -> Result<(), String> {
    if profile.provider_id == ProviderId::Sqlite {
        return Err("SQLite is a single built-in database and cannot be added as a profile.".into());
    }
    if profile.name.trim().is_empty() {
        return Err("Connection name cannot be empty.".into());
    }
    if profile.endpoint_hint.trim().is_empty() {
        return Err("Endpoint hint cannot be empty.".into());
    }
    Ok(())
}

pub fn add_profile(
    profiles: &mut Vec<ConnectionProfile>,
    mut profile: ConnectionProfile,
) -> Result<(), String> {
    profile.name = profile.name.trim().to_string();
    profile.endpoint_hint = profile.endpoint_hint.trim().to_string();
    profile.secret_ref = profile
        .secret_ref
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    validate_profile(&profile)?;
    profiles.push(profile);
    Ok(())
}

pub fn remove_profile(profiles: &mut Vec<ConnectionProfile>, id: &str) -> bool {
    let before = profiles.len();
    profiles.retain(|p| p.id != id);
    profiles.len() != before
}

impl DataManagerSnapshot {
    /// Inspects the single built-in SQLite database (`udmt.db`) read-only and loads
    /// saved external connection profiles (supports multiple profiles per provider type).
    pub fn load_native() -> Self {
        Self::load_native_with_profiles(None)
    }

    pub fn load_native_with_profiles(app_data_dir: Option<&Path>) -> Self {
        let data_dir = resolve_udmt_data_dir();
        let db_path = data_dir.as_ref().map(|d| d.join("udmt.db"));
        let db_exists = db_path.as_ref().is_some_and(|p| p.exists());
        let artifacts_dir_exists = data_dir
            .as_ref()
            .is_some_and(|d| d.join("artifacts").exists());
        let logs_dir_exists = data_dir.as_ref().is_some_and(|d| d.join("logs").exists());
        let sqlite_inspect = if db_exists {
            db_path.as_deref().map(inspect_sqlite_read_only)
        } else {
            None
        };
        let profiles = load_profiles(app_data_dir);

        Self {
            data_dir,
            db_path,
            db_exists,
            artifacts_dir_exists,
            logs_dir_exists,
            sqlite_inspect,
            profiles,
        }
    }
}

pub fn resolve_udmt_data_dir() -> Option<PathBuf> {
    if let Some(override_dir) = std::env::var_os("UDMT_DATA_DIR") {
        if !override_dir.is_empty() {
            return Some(PathBuf::from(override_dir));
        }
    }
    directories::BaseDirs::new().map(|d| d.data_dir().join("udmt"))
}

// ---------------------------------------------------------------------------
// MongoDB Database Tools (mongodump / mongorestore) & Project Backup / Sync
// ---------------------------------------------------------------------------

pub const DEFAULT_MONGO_BACKUP_ROOT: &str = r"D:\Backups\MongoDB";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MongoToolsStatus {
    pub mongodump: Option<PathBuf>,
    pub mongorestore: Option<PathBuf>,
}

impl MongoToolsStatus {
    pub fn is_ready(&self) -> bool {
        self.mongodump.is_some() && self.mongorestore.is_some()
    }
}

/// Auto-detects `mongodump.exe` and `mongorestore.exe` from PATH or standard Windows install paths.
pub fn detect_mongo_tools() -> MongoToolsStatus {
    let find_bin = |exe: &str| -> Option<PathBuf> {
        let standard = PathBuf::from(r"C:\Program Files\MongoDB\Tools\100\bin").join(exe);
        if standard.is_file() {
            return Some(standard);
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if let Ok(out) = std::process::Command::new("where")
                .arg(exe)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                if out.status.success() {
                    if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                        let p = PathBuf::from(first.trim());
                        if p.is_file() {
                            return Some(p);
                        }
                    }
                }
            }
        }
        None
    };
    MongoToolsStatus {
        mongodump: find_bin("mongodump.exe"),
        mongorestore: find_bin("mongorestore.exe"),
    }
}

/// Masks username:password inside a MongoDB URI so credentials are never shown on UI or logs.
pub fn mask_mongo_uri(uri: &str) -> String {
    let trimmed = uri.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return trimmed.to_string();
    };
    if let Some((_, host_part)) = rest.split_once('@') {
        format!("{scheme}://***@{host_part}")
    } else {
        trimmed.to_string()
    }
}

/// Selects whether a connection manages only Local, only Cloud/Atlas, or both as a sync pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetMode {
    LocalOnly,
    CloudOnly,
    #[default]
    Both,
}

impl TargetMode {
    pub const ALL: [Self; 3] = [Self::LocalOnly, Self::CloudOnly, Self::Both];

    pub fn label(self) -> &'static str {
        match self {
            Self::LocalOnly => "Chỉ Local",
            Self::CloudOnly => "Chỉ Cloud",
            Self::Both => "Cả 2 (Local ↔ Cloud)",
        }
    }

    pub fn includes_local(self) -> bool {
        matches!(self, Self::LocalOnly | Self::Both)
    }

    pub fn includes_cloud(self) -> bool {
        matches!(self, Self::CloudOnly | Self::Both)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MongoProjectPair {
    pub id: String,
    pub project_name: String,
    pub local_uri: String,
    pub local_db: String,
    pub atlas_uri: String,
    pub atlas_db: String,
}

impl MongoProjectPair {
    pub fn has_local(&self) -> bool {
        !self.local_uri.trim().is_empty()
    }

    pub fn has_atlas(&self) -> bool {
        !self.atlas_uri.trim().is_empty()
    }

    pub fn effective_mode(&self) -> TargetMode {
        match (self.has_local(), self.has_atlas()) {
            (true, false) => TargetMode::LocalOnly,
            (false, true) => TargetMode::CloudOnly,
            _ => TargetMode::Both,
        }
    }
}

pub fn mongo_projects_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("mongo-projects.json")
}

pub fn load_mongo_projects(app_data_dir: Option<&Path>) -> Vec<MongoProjectPair> {
    let Some(dir) = app_data_dir else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(mongo_projects_path(dir)) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_mongo_projects(
    app_data_dir: &Path,
    projects: &[MongoProjectPair],
) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir)
        .map_err(|e| format!("Failed to create mongo config dir: {e}"))?;
    let json = serde_json::to_string_pretty(projects)
        .map_err(|e| format!("Failed to serialize mongo projects: {e}"))?;
    std::fs::write(mongo_projects_path(app_data_dir), json)
        .map_err(|e| format!("Failed to write mongo projects: {e}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MongoBackupEntry {
    pub label: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

pub fn mongo_backup_dir(backup_root: &Path, project_name: &str, env_dir: &str) -> PathBuf {
    backup_root.join(project_name).join(env_dir)
}

/// Lists non-empty timestamp backup folders under `<backup_root>\<project_name>\<env_dir>`, newest first.
pub fn list_mongo_backups(
    backup_root: &Path,
    project_name: &str,
    env_dir: &str,
) -> Vec<MongoBackupEntry> {
    let dir = mongo_backup_dir(backup_root, project_name, env_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let label = entry.file_name().to_string_lossy().into_owned();
        let (size_bytes, _) = crate::modules::windows_care::measure_dir_size_bounded(&p, 500);
        if size_bytes == 0 {
            continue;
        }
        out.push(MongoBackupEntry {
            label,
            path: p,
            size_bytes,
        });
    }
    out.sort_by(|a, b| b.label.cmp(&a.label));
    out
}

/// Removes older backup folders beyond `keep_last_n` (0 = disabled, keeps all).
/// Returns the number of folders deleted.
pub fn prune_old_mongo_backups(
    backup_root: &Path,
    project_name: &str,
    env_dir: &str,
    keep_last_n: usize,
) -> usize {
    if keep_last_n == 0 {
        return 0;
    }
    let backups = list_mongo_backups(backup_root, project_name, env_dir);
    let mut removed = 0usize;
    for old in backups.into_iter().skip(keep_last_n) {
        if std::fs::remove_dir_all(&old.path).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn mongo_log_path(app_data_dir: Option<&Path>, project_name: &str, op: &str) -> PathBuf {
    let base = app_data_dir
        .map(|d| d.join("logs"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&base);
    let safe: String = project_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    base.join(format!("mongo-{safe}-{op}.log"))
}

pub fn backup_timestamp_folder() -> String {
    crate::modules::license_center::utc_now_iso8601()
        .replace(':', "-")
        .replace('T', "_")
        .trim_end_matches('Z')
        .to_string()
}

/// Runs `mongodump --uri=... --db=... --gzip --numParallelCollections=8 --out=...` hidden.
pub fn run_mongodump_hidden(
    mongodump_bin: &Path,
    uri: &str,
    db_name: &str,
    out_dir: &Path,
    log_path: &Path,
) -> Result<(), String> {
    if uri.trim().is_empty() || db_name.trim().is_empty() {
        return Err("MongoDB URI or database name is empty.".into());
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("Failed to create backup dir '{}': {e}", out_dir.display()))?;
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(log_path)
        .map_err(|e| format!("Failed to create log '{}': {e}", log_path.display()))?;
    let file_err = file
        .try_clone()
        .map_err(|e| format!("Failed to clone log handle: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new(mongodump_bin)
            .args([
                &format!("--uri={uri}"),
                &format!("--db={db_name}"),
                "--gzip",
                "--numParallelCollections=8",
                &format!("--out={}", out_dir.display()),
            ])
            .stdout(file)
            .stderr(file_err)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to launch mongodump: {e}"))?;
        if !status.success() {
            let (sz, _) = crate::modules::windows_care::measure_dir_size_bounded(out_dir, 5);
            if sz == 0 {
                let _ = std::fs::remove_dir_all(out_dir);
            }
            return Err(format!("mongodump thất bại ({status}). Mở log để xem chi tiết."));
        }
        let db_out = out_dir.join(db_name);
        if !db_out.is_dir() {
            let (sz, _) = crate::modules::windows_care::measure_dir_size_bounded(out_dir, 5);
            if sz == 0 {
                let _ = std::fs::remove_dir_all(out_dir);
            }
            return Err(format!(
                "mongodump không xuất được dữ liệu cho DB '{db_name}' (kiểm tra lại tên database trên Atlas/Local hoặc quyền truy cập)."
            ));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (mongodump_bin, file, file_err);
    }
    Ok(())
}

/// Runs `mongorestore --uri=... --nsInclude=<db>.* --gzip --drop <dir>` hidden.
pub fn run_mongorestore_hidden(
    mongorestore_bin: &Path,
    uri: &str,
    db_name: &str,
    backup_dir: &Path,
    log_path: &Path,
) -> Result<(), String> {
    if uri.trim().is_empty() || db_name.trim().is_empty() {
        return Err("MongoDB URI or database name is empty.".into());
    }
    if !backup_dir.is_dir() {
        return Err(format!("Backup folder not found: {}", backup_dir.display()));
    }
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = File::create(log_path)
        .map_err(|e| format!("Failed to create log '{}': {e}", log_path.display()))?;
    let file_err = file
        .try_clone()
        .map_err(|e| format!("Failed to clone log handle: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let status = std::process::Command::new(mongorestore_bin)
            .args([
                &format!("--uri={uri}"),
                &format!("--db={db_name}"),
                "--gzip",
                "--drop",
                &backup_dir.display().to_string(),
            ])
            .stdout(file)
            .stderr(file_err)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to launch mongorestore: {e}"))?;
        if !status.success() {
            return Err(format!("mongorestore failed ({status}). Open log to inspect."));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (mongorestore_bin, file, file_err);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProbeStatus {
    Checking,
    Online(u128),
    Offline(String),
}

#[cfg(target_os = "windows")]
fn resolve_mongodb_srv_first_host(srv_domain: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let domain = srv_domain.trim();
    if domain.is_empty()
        || !domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        return Err(format!("Tên miền SRV không hợp lệ: {domain}"));
    }
    let ps = format!(
        "$r = Resolve-DnsName -Name '_mongodb._tcp.{domain}' -Type SRV -ErrorAction Stop | Select-Object -First 1; if ($r) {{ Write-Output \"$($r.NameTarget):$($r.Port)\" }}"
    );
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không chạy được Resolve-DnsName: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Không phân giải được DNS SRV cho {domain}: {}", stderr.trim()));
    }
    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .find(|l| l.contains(':'))
        .map(str::to_string);
    line.ok_or_else(|| format!("Không có bản ghi SRV cho _mongodb._tcp.{domain}"))
}

#[cfg(not(target_os = "windows"))]
fn resolve_mongodb_srv_first_host(srv_domain: &str) -> Result<String, String> {
    Err(format!(
        "URI mongodb+srv://{srv_domain} cần Windows Resolve-DnsName để kiểm tra TCP."
    ))
}

/// Lightweight TCP connectivity check for a DB `host:port` or URI (including `mongodb+srv://`).
/// Returns elapsed milliseconds on success.
pub fn test_endpoint_tcp(endpoint_or_uri: &str, timeout_ms: u64) -> Result<u128, String> {
    let raw = endpoint_or_uri.trim();
    if raw.is_empty() {
        return Err("Chưa có địa chỉ kết nối.".to_string());
    }
    let (scheme, rest) = if let Some((s, r)) = raw.split_once("://") {
        (s.to_ascii_lowercase(), r)
    } else {
        (String::new(), raw)
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    let authority = authority.split('?').next().unwrap_or(authority);
    let hosts_part = authority.rsplit('@').next().unwrap_or(authority);
    let first_host = hosts_part.split(',').next().unwrap_or(hosts_part).trim();

    let resolved_host_port = if scheme == "mongodb+srv" {
        let domain = first_host.split(':').next().unwrap_or(first_host);
        resolve_mongodb_srv_first_host(domain)?
    } else {
        first_host.to_string()
    };

    let default_port = match scheme.as_str() {
        "postgres" | "postgresql" => 5432,
        "mysql" | "mariadb" => 3306,
        "redis" | "rediss" => 6379,
        "mongodb" | "mongodb+srv" => 27017,
        "sqlserver" | "mssql" => 1433,
        "elasticsearch" => 9200,
        _ => 0,
    };
    let addr = if resolved_host_port.contains(':') {
        resolved_host_port
    } else if default_port > 0 {
        format!("{resolved_host_port}:{default_port}")
    } else {
        return Err(format!("Thiếu cổng (port) trong địa chỉ: {raw}"));
    };
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::{Duration, Instant};
    let sock = addr
        .to_socket_addrs()
        .map_err(|e| format!("Không phân giải được {addr}: {e}"))?
        .next()
        .ok_or_else(|| format!("Không tìm thấy địa chỉ IP cho {addr}"))?;
    let start = Instant::now();
    TcpStream::connect_timeout(&sock, Duration::from_millis(timeout_ms))
        .map_err(|e| format!("Không kết nối được {addr}: {e}"))?;
    Ok(start.elapsed().as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn built_in_providers_are_unique_and_honest() {
        let mut ids = HashSet::new();
        for p in BUILT_IN_PROVIDERS {
            assert!(ids.insert(p.id), "duplicate provider: {:?}", p.id);
            assert!(!p.display_name.is_empty());
            assert!(!p.id.as_str().is_empty());
            // Only SQLite has a native adapter implemented and tested so far.
            let expected_ready = p.id == ProviderId::Sqlite;
            assert_eq!(
                p.native_adapter_ready, expected_ready,
                "unexpected adapter readiness for {:?}",
                p.id
            );
        }
    }

    #[test]
    fn sqlite_adapter_inspects_tables_read_only() {
        let dir = tempfile::tempdir().expect("create tempdir");
        let db_path = dir.path().join("sample.db");
        {
            let conn = Connection::open(&db_path).expect("create sample db");
            conn.execute_batch(
                "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO users (name) VALUES ('Alice'), ('Bob');
                 CREATE TABLE \"audit-log\" (id INTEGER PRIMARY KEY);",
            )
            .expect("seed db");
        }
        let result = inspect_sqlite_read_only(&db_path).expect("inspect sample db");
        assert_eq!(
            result.tables,
            vec![
                SqliteTableInfo {
                    name: "audit-log".into(),
                    row_count: 0,
                },
                SqliteTableInfo {
                    name: "users".into(),
                    row_count: 2,
                },
            ]
        );
    }

    #[test]
    fn sqlite_adapter_reports_missing_file() {
        let err = inspect_sqlite_read_only(Path::new("does_not_exist_tm.db")).unwrap_err();
        assert!(err.contains("does not exist"));
    }

    #[test]
    fn sqlite_preview_reads_schema_and_sets_truncated() {
        let dir = tempfile::tempdir().expect("create tempdir");
        let db_path = dir.path().join("preview.db");
        {
            let conn = Connection::open(&db_path).expect("create db");
            conn.execute_batch(
                "CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL);
                 INSERT INTO items (label) VALUES ('a'), ('b'), ('c');",
            )
            .expect("seed db");
        }
        let preview = preview_sqlite_table_read_only(&db_path, "items", 2).expect("preview");
        assert_eq!(preview.columns.len(), 2);
        assert!(preview.columns[0].primary_key);
        assert!(preview.columns[1].not_null);
        assert_eq!(preview.rows.len(), 2);
        assert!(preview.truncated);
    }

    #[test]
    fn sqlite_export_jsonl_writes_rows_and_valid_sha256() {
        let dir = tempfile::tempdir().expect("create tempdir");
        let db_path = dir.path().join("export.db");
        let out_path = dir.path().join("users.jsonl");
        {
            let conn = Connection::open(&db_path).expect("create db");
            conn.execute_batch(
                "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);
                 INSERT INTO users (name) VALUES ('Alice'), ('Bob');",
            )
            .expect("seed db");
        }
        let res = export_sqlite_table_jsonl(&db_path, "users", &out_path).expect("export");
        assert_eq!(res.row_count, 2);
        let bytes = std::fs::read(&out_path).expect("read exported file");
        let expected_hash = hex::encode(Sha256::digest(&bytes));
        assert_eq!(res.sha256_hex, expected_hash);
        let text = String::from_utf8(bytes).expect("utf8");
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("Alice"));
        assert!(text.contains("Bob"));
    }

    #[test]
    fn connection_profile_serializes_secret_ref_only() {
        let profile = ConnectionProfile {
            id: "conn-1".into(),
            name: "Local Postgres".into(),
            provider_id: ProviderId::Postgresql,
            environment: Environment::Local,
            endpoint_hint: "127.0.0.1:5432/app".into(),
            secret_ref: Some("cred://tm-system-manager/conn-1".into()),
        };
        let json = serde_json::to_string(&profile).expect("serialize profile");
        assert!(json.contains("\"secretRef\""));
        assert!(!json.contains("password"));
    }

    #[test]
    fn sqlite_profile_is_rejected_and_multiple_external_profiles_persist() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut profiles = Vec::new();
        let sqlite_err = add_profile(
            &mut profiles,
            ConnectionProfile {
                id: "s1".into(),
                name: "Extra SQLite".into(),
                provider_id: ProviderId::Sqlite,
                environment: Environment::Local,
                endpoint_hint: "C:\\temp\\a.db".into(),
                secret_ref: None,
            },
        );
        assert!(sqlite_err.is_err());

        add_profile(
            &mut profiles,
            ConnectionProfile {
                id: "pg-1".into(),
                name: "Primary Postgres".into(),
                provider_id: ProviderId::Postgresql,
                environment: Environment::Production,
                endpoint_hint: "db1.internal:5432/app".into(),
                secret_ref: Some("cred://tm-system-manager/pg-1".into()),
            },
        )
        .expect("add pg-1");
        add_profile(
            &mut profiles,
            ConnectionProfile {
                id: "pg-2".into(),
                name: "Analytics Postgres".into(),
                provider_id: ProviderId::Postgresql,
                environment: Environment::Staging,
                endpoint_hint: "db2.internal:5432/analytics".into(),
                secret_ref: None,
            },
        )
        .expect("add pg-2");
        assert_eq!(profiles.len(), 2);

        save_profiles(dir.path(), &profiles).expect("save profiles");
        let mut loaded = load_profiles(Some(dir.path()));
        assert_eq!(loaded, profiles);
        assert!(remove_profile(&mut loaded, "pg-1"));
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, "pg-2");
    }

    #[test]
    fn mask_mongo_uri_hides_credentials_and_leaves_local_intact() {
        assert_eq!(
            mask_mongo_uri("mongodb+srv://admin:s3cr3t@cluster0.example.net/"),
            "mongodb+srv://***@cluster0.example.net/"
        );
        assert_eq!(
            mask_mongo_uri("mongodb://127.0.0.1:27017"),
            "mongodb://127.0.0.1:27017"
        );
    }

    #[test]
    fn mongo_projects_roundtrip_and_list_backups_sorts_newest_first() {
        let dir = tempfile::tempdir().expect("tempdir");
        let projects = vec![MongoProjectPair {
            id: "m-1".into(),
            project_name: "sen-tuan".into(),
            local_uri: "mongodb://127.0.0.1:27017".into(),
            local_db: "sen-tuan".into(),
            atlas_uri: "mongodb+srv://u:p@cluster.net/".into(),
            atlas_db: "sen-tuan".into(),
        }];
        save_mongo_projects(dir.path(), &projects).expect("save");
        assert_eq!(load_mongo_projects(Some(dir.path())), projects);

        let b1 = mongo_backup_dir(dir.path(), "sen-tuan", "Atlas").join("2026-01-01_10-00-00");
        let b2 = mongo_backup_dir(dir.path(), "sen-tuan", "Atlas").join("2026-02-01_10-00-00");
        let b_empty = mongo_backup_dir(dir.path(), "sen-tuan", "Atlas").join("2026-03-01_10-00-00");
        std::fs::create_dir_all(&b1).unwrap();
        std::fs::create_dir_all(&b2).unwrap();
        std::fs::create_dir_all(&b_empty).unwrap();
        std::fs::write(b1.join("dump.gz"), b"123").unwrap();
        std::fs::write(b2.join("dump.gz"), b"12345").unwrap();

        let listed = list_mongo_backups(dir.path(), "sen-tuan", "Atlas");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].label, "2026-02-01_10-00-00");
        assert_eq!(listed[0].size_bytes, 5);

        let removed = prune_old_mongo_backups(dir.path(), "sen-tuan", "Atlas", 1);
        assert_eq!(removed, 1);
        let after = list_mongo_backups(dir.path(), "sen-tuan", "Atlas");
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].label, "2026-02-01_10-00-00");
    }
}
