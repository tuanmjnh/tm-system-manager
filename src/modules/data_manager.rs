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

impl DataManagerSnapshot {
    /// Inspects the existing `tm-data-manager` (`UDMT`) data directory read-only.
    /// Never reads or exposes `secrets.key` and never fabricates connection profiles.
    pub fn load_native() -> Self {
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

        Self {
            data_dir,
            db_path,
            db_exists,
            artifacts_dir_exists,
            logs_dir_exists,
            sqlite_inspect,
            profiles: Vec::new(),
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
}
