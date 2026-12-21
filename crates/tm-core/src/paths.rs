//! Structural validation of the eight effective roots (spec §3.5).
//!
//! `Fail` means "refuse the write": two roots overlap and a later cleanup could delete the
//! wrong data. `Warn` means "not writable right now", e.g. a volume that is not mounted.

use std::fmt;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tm_domain::{EffectivePaths, PathKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warn,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueCode {
    NotAbsolute,
    ParentTraversal,
    NotWritable,
    Collision,
    ReleasesInsideStaging,
    DataInsideRelease,
    ManagerIsSourceRoot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathIssue {
    pub severity: Severity,
    pub code: IssueCode,
    pub key: PathKey,
    pub detail: String,
}

impl fmt::Display for PathIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Fail => "fail",
            Severity::Warn => "warn",
        };
        write!(
            f,
            "{severity} {} {}: {}",
            self.key,
            serde_code(self.code),
            self.detail
        )
    }
}

fn serde_code(code: IssueCode) -> &'static str {
    match code {
        IssueCode::NotAbsolute => "notAbsolute",
        IssueCode::ParentTraversal => "parentTraversal",
        IssueCode::NotWritable => "notWritable",
        IssueCode::Collision => "collision",
        IssueCode::ReleasesInsideStaging => "releasesInsideStaging",
        IssueCode::DataInsideRelease => "dataInsideRelease",
        IssueCode::ManagerIsSourceRoot => "managerIsSourceRoot",
    }
}

fn issue(severity: Severity, code: IssueCode, key: PathKey, detail: String) -> PathIssue {
    PathIssue {
        severity,
        code,
        key,
        detail,
    }
}

/// Windows paths are case-insensitive, so compare on normalized strings; on other
/// platforms this is a plain component prefix test.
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
    let child = norm(child);
    let parent = norm(parent);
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

fn same_place(a: &Path, b: &Path) -> bool {
    if norm(a) == norm(b) {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => norm(&a) == norm(&b),
        _ => false,
    }
}

pub fn validate_paths(paths: &EffectivePaths, source_root: &Path) -> Vec<PathIssue> {
    let mut issues = Vec::new();
    let samples: Vec<(PathKey, PathBuf)> = PathKey::ALL
        .into_iter()
        .map(|key| (key, paths.get(key).to_path_buf()))
        .collect();

    let mut probe_ok = true;
    for (key, path) in &samples {
        if !path.is_absolute() {
            probe_ok = false;
            issues.push(issue(
                Severity::Fail,
                IssueCode::NotAbsolute,
                *key,
                format!("{} is not absolute", path.display()),
            ));
            continue;
        }
        if path.components().any(|c| c == Component::ParentDir) {
            probe_ok = false;
            issues.push(issue(
                Severity::Fail,
                IssueCode::ParentTraversal,
                *key,
                format!("{} contains '..'", path.display()),
            ));
        }
    }

    if same_place(&paths.manager_root, source_root) {
        issues.push(issue(
            Severity::Fail,
            IssueCode::ManagerIsSourceRoot,
            PathKey::Manager,
            format!(
                "manager root equals the source root ({})",
                paths.manager_root.display()
            ),
        ));
    }

    if is_same_or_inside(&paths.releases_root, &paths.staging_root) {
        issues.push(issue(
            Severity::Fail,
            IssueCode::ReleasesInsideStaging,
            PathKey::Releases,
            format!(
                "{} is inside the staging root {}",
                paths.releases_root.display(),
                paths.staging_root.display()
            ),
        ));
    }

    for key in [
        PathKey::Data,
        PathKey::Config,
        PathKey::Logs,
        PathKey::Cache,
        PathKey::Backups,
    ] {
        let root = paths.get(key);
        if is_same_or_inside(root, &paths.releases_root) {
            issues.push(issue(
                Severity::Fail,
                IssueCode::DataInsideRelease,
                key,
                format!(
                    "{} is inside the releases root {}",
                    root.display(),
                    paths.releases_root.display()
                ),
            ));
        }
    }

    // `manager` contains `staging` by default, so only equality is a collision.
    for (i, (key_a, path_a)) in samples.iter().enumerate() {
        for (key_b, path_b) in samples.iter().skip(i + 1) {
            if norm(path_a) == norm(path_b) {
                issues.push(issue(
                    Severity::Fail,
                    IssueCode::Collision,
                    *key_a,
                    format!(
                        "{} and {} are the same path ({})",
                        key_a,
                        key_b,
                        path_a.display()
                    ),
                ));
            }
        }
    }

    if probe_ok {
        for (key, path) in &samples {
            if let Err(source) = probe_writable(path) {
                issues.push(issue(
                    Severity::Warn,
                    IssueCode::NotWritable,
                    *key,
                    format!("{}: {source}", path.display()),
                ));
            }
        }
    }

    issues
}

fn probe_writable(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)?;
    let probe = root.join(".tm-write-probe");
    std::fs::write(&probe, b"probe")?;
    std::fs::remove_file(&probe)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tm_domain::{AppId, AppRecord, PathTemplate, StackInfo};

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

    fn template(root: &Path) -> PathTemplate {
        PathTemplate {
            production_root: root.join("Apps"),
            data_root: root.join("Data"),
            config_root: root.join("Config"),
            logs_root: root.join("Logs"),
            cache_root: root.join("Cache"),
            backups_root: root.join("Backups"),
        }
    }

    fn defaults(dir: &Path) -> (AppRecord, EffectivePaths) {
        let app = record("tm-hub", dir.join("src/tm-hub"));
        let paths = EffectivePaths::resolve(&app, &template(&dir.join("data-root")));
        (app, paths)
    }

    fn has(issues: &[PathIssue], code: IssueCode) -> bool {
        issues.iter().any(|i| i.code == code)
    }

    #[test]
    fn default_layout_has_no_fail_issues() {
        let dir = tempdir();
        let (app, paths) = defaults(dir.path());
        let issues = validate_paths(&paths, &app.source_root);
        assert!(
            issues.iter().all(|i| i.severity != Severity::Fail),
            "{issues:?}"
        );
    }

    #[test]
    fn releases_inside_staging_is_a_failure() {
        let dir = tempdir();
        let (app, mut paths) = defaults(dir.path());
        paths.releases_root = paths.staging_root.join("releases");
        let issues = validate_paths(&paths, &app.source_root);
        assert!(issues.iter().any(
            |i| i.code == IssueCode::ReleasesInsideStaging && i.severity == Severity::Fail
        ));
    }

    #[test]
    fn data_inside_release_is_a_failure() {
        let dir = tempdir();
        let (app, mut paths) = defaults(dir.path());
        paths.data_root = paths.releases_root.join("persist");
        let issues = validate_paths(&paths, &app.source_root);
        assert!(has(&issues, IssueCode::DataInsideRelease), "{issues:?}");
    }

    #[test]
    fn parent_traversal_is_rejected_before_touching_the_disk() {
        let dir = tempdir();
        let (app, mut paths) = defaults(dir.path());
        let bad = dir.path().join("src/../etc/staging");
        paths.staging_root = bad.clone();
        let issues = validate_paths(&paths, &app.source_root);
        assert!(has(&issues, IssueCode::ParentTraversal), "{issues:?}");
        assert!(!bad.exists());
        assert!(!dir.path().join("src").join("etc").exists());
    }

    #[test]
    fn relative_root_is_a_failure_and_is_not_probed() {
        let dir = tempdir();
        let (app, mut paths) = defaults(dir.path());
        paths.logs_root = PathBuf::from("relative/logs");
        let issues = validate_paths(&paths, &app.source_root);
        assert!(has(&issues, IssueCode::NotAbsolute), "{issues:?}");
        assert!(!Path::new("relative/logs").exists());
    }

    #[test]
    fn manager_root_equal_to_source_root_is_refused() {
        let dir = tempdir();
        let src = dir.path().join("app");
        fs::create_dir_all(&src).unwrap();
        let app = record("tm-hub", src.clone());
        let mut paths = EffectivePaths::resolve(&app, &template(&dir.path().join("data")));
        paths.manager_root = src.clone();
        let issues = validate_paths(&paths, &src);
        assert!(has(&issues, IssueCode::ManagerIsSourceRoot), "{issues:?}");
    }

    #[test]
    fn equal_roots_collide() {
        let dir = tempdir();
        let (app, mut paths) = defaults(dir.path());
        paths.logs_root = paths.cache_root.clone();
        let issues = validate_paths(&paths, &app.source_root);
        assert!(has(&issues, IssueCode::Collision), "{issues:?}");
    }

    #[test]
    fn staging_inside_source_is_not_a_structure_failure() {
        let dir = tempdir();
        let (app, paths) = defaults(dir.path());
        assert!(is_same_or_inside(&paths.staging_root, &app.source_root));
        let issues = validate_paths(&paths, &app.source_root);
        assert!(!has(&issues, IssueCode::Collision), "{issues:?}");
    }
}
