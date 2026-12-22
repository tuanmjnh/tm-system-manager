//! Source snapshot: copies the project into staging so builds never read the live tree
//! (spec §3.6). Uncommitted edits are included on purpose; git state is recorded instead.

use std::path::{Path, PathBuf};

use globset::Glob;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tm_domain::TmError;
use walkdir::WalkDir;

/// Build output and dependency folders are never useful to a build, and `.env` files must
/// not leave the machine by accident.
pub const DEFAULT_EXCLUDES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".tm-app-manager",
    "dist",
    "build",
    ".next",
    ".nuxt",
    ".output",
    ".env",
    ".env.*",
];

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotOptions {
    /// Empty means "everything not excluded".
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    pub environment: String,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            exclude: Vec::new(),
            environment: "dev".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotReport {
    pub build_id: String,
    pub workspace: PathBuf,
    pub file_count: usize,
    pub total_bytes: u64,
    pub skipped_symlinks: usize,
    pub excluded_top_level: Vec<String>,
    pub git_commit: Option<String>,
    pub git_dirty: bool,
    pub manifest_path: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    schema_version: u32,
    build_id: &'a str,
    source_path: String,
    created_at: String,
    git_commit: Option<&'a str>,
    git_dirty: bool,
    options: &'a SnapshotOptions,
    files: Vec<FileEntry>,
    excluded_top_level: &'a [String],
}

#[derive(Debug, Serialize)]
struct FileEntry {
    path: String,
    bytes: u64,
    sha256: String,
}

fn norm(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let trimmed = text.trim_end_matches('/');
    let trimmed = if trimmed.is_empty() { "/" } else { trimmed };
    if cfg!(windows) {
        trimmed.to_lowercase()
    } else {
        trimmed.to_string()
    }
}

fn is_same_or_inside(child: &Path, parent: &Path) -> bool {
    let (child, parent) = (norm(child), norm(parent));
    if child == parent {
        return true;
    }
    let prefix = if parent.ends_with('/') {
        parent
    } else {
        format!("{parent}/")
    };
    child.starts_with(&prefix)
}

/// `YYYYMMDD-HHMMSS-abcd` in UTC; sorts chronologically and stays unique per run.
fn build_id() -> String {
    let now = time::OffsetDateTime::now_utc();
    let uuid = uuid::Uuid::new_v4().simple().to_string();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}-{}",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        &uuid[..4]
    )
}

fn git(source_root: &Path, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(source_root)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn create_snapshot(
    source_root: &Path,
    staging_root: &Path,
    options: &SnapshotOptions,
) -> Result<SnapshotReport, TmError> {
    if !source_root.is_dir() {
        return Err(TmError::Config(format!(
            "{} is not an existing directory",
            source_root.display()
        )));
    }
    std::fs::create_dir_all(staging_root).map_err(|source| TmError::Io {
        path: staging_root.to_path_buf(),
        source,
    })?;
    let source = std::fs::canonicalize(source_root).map_err(|source| TmError::Io {
        path: source_root.to_path_buf(),
        source,
    })?;
    let staging = std::fs::canonicalize(staging_root).map_err(|source| TmError::Io {
        path: staging_root.to_path_buf(),
        source,
    })?;
    let sanctioned = source.join(".tm-app-manager").join("staging");
    if is_same_or_inside(&source, &staging)
        || (is_same_or_inside(&staging, &source) && norm(&staging) != norm(&sanctioned))
    {
        return Err(TmError::Config(format!(
            "refusing to snapshot {} into {}: the snapshot would land inside the source tree \
             (only {}/.tm-app-manager/staging is allowed)",
            source.display(),
            staging.display(),
            source.display()
        )));
    }

    let build_id = build_id();
    let build_dir = staging.join(&options.environment).join(&build_id);
    let workspace = build_dir.join("workspace");
    std::fs::create_dir_all(&workspace).map_err(|source| TmError::Io {
        path: workspace.clone(),
        source,
    })?;

    let mut exclude = Vec::new();
    for pattern in DEFAULT_EXCLUDES
        .iter()
        .copied()
        .chain(options.exclude.iter().map(String::as_str))
    {
        let glob = Glob::new(pattern).map_err(|source| {
            TmError::Config(format!("invalid exclude pattern '{pattern}': {source}"))
        })?;
        exclude.push(glob.compile_matcher());
    }
    let include = options
        .include
        .iter()
        .map(|pattern| {
            Glob::new(pattern)
                .map(|glob| glob.compile_matcher())
                .map_err(|source| {
                    TmError::Config(format!("invalid include pattern '{pattern}': {source}"))
                })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut files = Vec::new();
    let mut excluded_top_level: Vec<String> = std::fs::read_dir(&source)
        .map_err(|source| TmError::Io {
            path: source_root.to_path_buf(),
            source,
        })?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            exclude.iter().any(|glob| {
                glob.is_match(entry.file_name().to_string_lossy().as_ref())
                    || glob.is_match(entry.file_name().to_string_lossy().replace('\\', "/"))
            })
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    excluded_top_level.sort();
    let mut skipped_symlinks = 0usize;
    let mut total_bytes = 0u64;

    let walker = WalkDir::new(&source)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !is_excluded(entry, &source, &exclude));

    for entry in walker {
        let entry =
            entry.map_err(|source| TmError::Config(format!("cannot walk source: {source}")))?;
        if entry.depth() == 0 {
            continue;
        }
        let relative = entry.path().strip_prefix(&source).map_err(|_| {
            TmError::Config(format!("{} left the source root", entry.path().display()))
        })?;
        if entry.file_type().is_symlink() {
            skipped_symlinks += 1;
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let rel_text = relative.to_string_lossy().replace('\\', "/");
        if !include.is_empty() && !include.iter().any(|glob| glob.is_match(&rel_text)) {
            continue;
        }
        let bytes = std::fs::read(entry.path()).map_err(|source| TmError::Io {
            path: entry.path().to_path_buf(),
            source,
        })?;
        let destination = workspace.join(relative);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent).map_err(|source| TmError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        std::fs::write(&destination, &bytes).map_err(|source| TmError::Io {
            path: destination.clone(),
            source,
        })?;
        total_bytes += bytes.len() as u64;
        files.push(FileEntry {
            path: rel_text,
            bytes: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
        });
    }

    let (git_commit, git_dirty) = if source.join(".git").exists() {
        let commit = git(&source, &["rev-parse", "HEAD"]);
        let status = git(&source, &["status", "--porcelain"]);
        (commit, status.is_some_and(|status| !status.is_empty()))
    } else {
        (None, false)
    };

    let created_at = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|source| TmError::Config(format!("cannot format timestamp: {source}")))?;
    let manifest = Manifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        build_id: &build_id,
        source_path: source.to_string_lossy().replace('\\', "/"),
        created_at,
        git_commit: git_commit.as_deref(),
        git_dirty,
        options,
        files,
        excluded_top_level: &excluded_top_level,
    };
    let manifest_path = build_dir.join("source_snapshot.json");
    let mut bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|source| TmError::Config(format!("cannot serialize manifest: {source}")))?;
    bytes.push(b'\n');
    crate::atomic::write_atomic(&manifest_path, &bytes)?;
    let file_count = manifest.files.len();

    Ok(SnapshotReport {
        build_id,
        workspace,
        file_count,
        total_bytes,
        skipped_symlinks,
        excluded_top_level,
        git_commit,
        git_dirty,
        manifest_path,
    })
}

/// Matches the entry's name or its path relative to the source root, so `node_modules`
/// excludes the folder anywhere while `.env.*` only catches files.
fn is_excluded(entry: &walkdir::DirEntry, source: &Path, exclude: &[globset::GlobMatcher]) -> bool {
    let name = entry.file_name().to_string_lossy();
    let relative = entry
        .path()
        .strip_prefix(source)
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    exclude
        .iter()
        .any(|glob| glob.is_match(name.as_ref()) || glob.is_match(&relative))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::tempdir;

    fn write(root: &Path, rel: &str, body: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn copied_files(root: &Path) -> Vec<String> {
        let mut files: Vec<String> = WalkDir::new(root)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_file())
            .map(|entry| {
                entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        files.sort();
        files
    }

    #[test]
    fn snapshot_excludes_git_node_modules_and_manager_dir() {
        let dir = tempdir();
        let src = dir.path().join("src");
        for rel in [
            "src/index.ts",
            ".git/config",
            "node_modules/x/index.js",
            ".tm-app-manager/staging/old/a.txt",
            ".env",
            ".env.local",
            "dist/app.js",
        ] {
            write(&src, rel, "x");
        }
        let staging = src.join(".tm-app-manager/staging");
        let report = create_snapshot(&src, &staging, &SnapshotOptions::default()).unwrap();

        assert_eq!(copied_files(&report.workspace), vec!["src/index.ts"]);
        assert_eq!(report.file_count, 1);
        assert!(report.excluded_top_level.contains(&".git".to_string()));
        assert!(
            !report
                .workspace
                .display()
                .to_string()
                .replace('\\', "/")
                .contains("staging/staging")
        );
    }

    #[test]
    fn snapshot_inside_source_but_outside_default_staging_is_refused() {
        let dir = tempdir();
        let src = dir.path().join("src");
        write(&src, "a.txt", "x");
        let err =
            create_snapshot(&src, &src.join("build-out"), &SnapshotOptions::default()).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("src") && msg.contains("build-out"), "{msg}");
    }

    #[test]
    fn snapshot_outside_source_root_is_allowed() {
        let dir = tempdir();
        let src = dir.path().join("src");
        write(&src, "a.txt", "x");
        let report = create_snapshot(
            &src,
            &dir.path().join("staging"),
            &SnapshotOptions::default(),
        )
        .unwrap();
        assert_eq!(report.file_count, 1);
    }

    #[test]
    fn staging_that_contains_the_source_is_refused() {
        let dir = tempdir();
        let src = dir.path().join("outer/src");
        write(&src, "a.txt", "x");
        let err = create_snapshot(&src, &dir.path().join("outer"), &SnapshotOptions::default())
            .unwrap_err();
        assert!(matches!(err, TmError::Config(_)), "{err}");
    }

    #[test]
    fn symlinks_are_not_followed() {
        let dir = tempdir();
        let src = dir.path().join("src");
        write(&src, "real.txt", "x");
        let link = src.join("link.txt");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(src.join("real.txt"), &link).is_ok();
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(src.join("real.txt"), &link).is_ok();
        if !made {
            eprintln!("skipping: cannot create a symlink without privileges");
            return;
        }
        let report = create_snapshot(
            &src,
            &dir.path().join("staging"),
            &SnapshotOptions::default(),
        )
        .unwrap();
        assert_eq!(report.skipped_symlinks, 1);
        assert!(!report.workspace.join("link.txt").exists());
    }

    #[test]
    fn manifest_records_hashes_and_git_state() {
        let dir = tempdir();
        let src = dir.path().join("repo");
        write(&src, "a.txt", "one");
        write(&src, "b.txt", "two");
        let init = std::process::Command::new("git")
            .arg("-C")
            .arg(&src)
            .args(["init", "-q"])
            .status();
        if !init.map(|status| status.success()).unwrap_or(false) {
            eprintln!("skipping: git is unavailable");
            return;
        }
        for args in [
            vec!["add", "."],
            vec![
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "-m",
                "init",
            ],
        ] {
            assert!(
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(&src)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        fs::write(src.join("b.txt"), "two edited").unwrap();

        let report = create_snapshot(
            &src,
            &dir.path().join("staging"),
            &SnapshotOptions::default(),
        )
        .unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&report.manifest_path).unwrap()).unwrap();
        assert_eq!(manifest["schemaVersion"], 1);
        assert_eq!(
            manifest["files"].as_array().unwrap().len(),
            report.file_count
        );
        assert_eq!(manifest["files"][0]["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(manifest["gitDirty"], true);
        assert!(manifest["gitCommit"].as_str().unwrap().len() >= 7);
        assert_eq!(report.file_count, 2);
    }

    #[test]
    fn include_restricts_the_copy() {
        let dir = tempdir();
        let src = dir.path().join("src");
        write(&src, "src/index.ts", "x");
        write(&src, "README.md", "x");
        let options = SnapshotOptions {
            include: vec!["src/**".to_string()],
            ..SnapshotOptions::default()
        };
        let report = create_snapshot(&src, &dir.path().join("staging"), &options).unwrap();
        assert_eq!(copied_files(&report.workspace), vec!["src/index.ts"]);
    }

    #[test]
    fn invalid_glob_is_a_config_error_not_a_panic() {
        let dir = tempdir();
        let src = dir.path().join("src");
        write(&src, "a.txt", "x");
        let options = SnapshotOptions {
            exclude: vec!["[".to_string()],
            ..SnapshotOptions::default()
        };
        assert!(matches!(
            create_snapshot(&src, &dir.path().join("staging"), &options),
            Err(TmError::Config(_))
        ));
    }
}
