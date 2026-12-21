//! Workspace discovery. Reads manifest files only; never runs a script, a build or a shell.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tm_domain::{PackageManager, StackInfo, StackKind, TmError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackSuggestion {
    pub kind: StackKind,
    pub package_manager: Option<PackageManager>,
    /// Files or dependency names that proved the guess.
    pub evidence: Vec<String>,
    /// What the user would run by hand; the manager never runs it here.
    pub build_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryReport {
    pub source_root: PathBuf,
    pub stacks: Vec<StackSuggestion>,
}

/// Suggests the stacks present in `root`. An unrecognised folder yields exactly one
/// `Generic` entry with empty evidence instead of a guess.
pub fn discover(root: &Path) -> Result<DiscoveryReport, TmError> {
    if !root.is_dir() {
        return Err(TmError::Config(format!(
            "{} is not an existing directory",
            root.display()
        )));
    }
    let entries = std::fs::read_dir(root).map_err(|source| TmError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let names: BTreeSet<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|t| t.is_file()).unwrap_or(false))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();

    let package_json = if names.contains("package.json") {
        let path = root.join("package.json");
        let bytes = std::fs::read(&path).map_err(|source| TmError::Io {
            path: path.clone(),
            source,
        })?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|source| {
            TmError::Config(format!("{} is not valid JSON: {source}", path.display()))
        })?;
        Some(value)
    } else {
        None
    };

    let package_manager = package_manager(&names);
    let mut stacks = Vec::new();

    let js_stack = match &package_json {
        None => None,
        Some(value) => {
            let deps = dependencies(value);
            let config = |prefix: &str| names.iter().find(|name| name.starts_with(prefix)).cloned();
            let first = [
                (StackKind::Nuxt, "nuxt.config.", "nuxt"),
                (StackKind::Next, "next.config.", "next"),
                (StackKind::Vite, "vite.config.", "vite"),
            ]
            .into_iter()
            .find_map(|(kind, prefix, dep)| {
                let file = config(prefix);
                let has_dep = deps.contains(dep);
                match (file, has_dep) {
                    (Some(file), _) => Some((kind, file)),
                    (None, true) => Some((kind, dep.to_string())),
                    (None, false) => None,
                }
            });
            Some(first.unwrap_or((StackKind::Node, "package.json".to_string())))
        }
    };

    if let Some((kind, evidence)) = js_stack {
        stacks.push(StackSuggestion {
            kind,
            package_manager,
            evidence: vec![evidence],
            build_hint: match (&package_manager, has_build_script(&package_json)) {
                (Some(pm), true) => Some(format!("{} run build", pm.as_str())),
                _ => None,
            },
        });
    }

    if names.contains("Cargo.toml") {
        stacks.push(StackSuggestion {
            kind: StackKind::Rust,
            package_manager: None,
            evidence: vec!["Cargo.toml".to_string()],
            build_hint: Some("cargo build --release".to_string()),
        });
    }

    if stacks.is_empty() {
        let generic = StackInfo::generic();
        stacks.push(StackSuggestion {
            kind: generic.kind,
            package_manager: None,
            evidence: generic.evidence,
            build_hint: None,
        });
    }

    Ok(DiscoveryReport {
        source_root: root.to_path_buf(),
        stacks,
    })
}

fn package_manager(names: &BTreeSet<String>) -> Option<PackageManager> {
    [
        ("pnpm-lock.yaml", PackageManager::Pnpm),
        ("package-lock.json", PackageManager::Npm),
        ("yarn.lock", PackageManager::Yarn),
        ("bun.lockb", PackageManager::Bun),
        ("bun.lock", PackageManager::Bun),
    ]
    .into_iter()
    .find(|(file, _)| names.contains(*file))
    .map(|(_, pm)| pm)
}

fn dependencies(package_json: &serde_json::Value) -> BTreeSet<String> {
    ["dependencies", "devDependencies", "peerDependencies"]
        .into_iter()
        .filter_map(|key| package_json.get(key)?.as_object())
        .flat_map(|deps| deps.keys().cloned())
        .collect()
}

fn has_build_script(package_json: &Option<serde_json::Value>) -> bool {
    package_json
        .as_ref()
        .and_then(|value| value.get("scripts"))
        .and_then(|scripts| scripts.get("build"))
        .is_some_and(|build| build.is_string())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::test_support::tempdir;

    fn write(root: &Path, rel: &str, body: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    #[test]
    fn empty_folder_is_generic_without_evidence() {
        let dir = tempdir();
        let report = discover(dir.path()).unwrap();
        assert_eq!(report.stacks.len(), 1);
        assert_eq!(report.stacks[0].kind, StackKind::Generic);
        assert!(report.stacks[0].evidence.is_empty());
        assert_eq!(report.stacks[0].build_hint, None);
        assert_eq!(report.source_root, dir.path());
    }

    #[test]
    fn nuxt_wins_over_vite_and_reads_scripts_without_running_them() {
        let dir = tempdir();
        write(
            dir.path(),
            "package.json",
            r#"{"dependencies":{"nuxt":"^3"},"devDependencies":{"vite":"^5"},"scripts":{"build":"rm -rf / && nuxt build"}}"#,
        );
        write(dir.path(), "pnpm-lock.yaml", "");
        let report = discover(dir.path()).unwrap();
        assert_eq!(report.stacks.len(), 1);
        assert_eq!(report.stacks[0].kind, StackKind::Nuxt);
        assert_eq!(report.stacks[0].package_manager, Some(PackageManager::Pnpm));
        assert_eq!(
            report.stacks[0].build_hint.as_deref(),
            Some("pnpm run build")
        );
        assert_eq!(report.stacks[0].evidence, vec!["nuxt".to_string()]);
    }

    #[test]
    fn config_file_beats_package_json_dependency() {
        let dir = tempdir();
        write(dir.path(), "next.config.ts", "export default {}");
        write(
            dir.path(),
            "package.json",
            r#"{"dependencies":{"next":"^15"}}"#,
        );
        let report = discover(dir.path()).unwrap();
        assert_eq!(report.stacks[0].kind, StackKind::Next);
        assert_eq!(
            report.stacks[0].evidence,
            vec!["next.config.ts".to_string()]
        );
        assert_eq!(report.stacks[0].build_hint, None);
    }

    #[test]
    fn package_json_without_framework_is_node() {
        let dir = tempdir();
        write(dir.path(), "package.json", r#"{"scripts":{"build":"tsc"}}"#);
        let report = discover(dir.path()).unwrap();
        assert_eq!(report.stacks[0].kind, StackKind::Node);
        assert_eq!(report.stacks[0].package_manager, None);
        assert_eq!(report.stacks[0].build_hint, None);
    }

    #[test]
    fn rust_and_node_can_coexist() {
        let dir = tempdir();
        write(dir.path(), "Cargo.toml", "[package]\nname=\"x\"\n");
        write(
            dir.path(),
            "package.json",
            r#"{"devDependencies":{"vite":"^5"}}"#,
        );
        let kinds: Vec<_> = discover(dir.path())
            .unwrap()
            .stacks
            .into_iter()
            .map(|s| s.kind)
            .collect();
        assert_eq!(kinds, vec![StackKind::Vite, StackKind::Rust]);
    }

    #[test]
    fn missing_directory_is_a_config_error() {
        let dir = tempdir();
        assert!(matches!(
            discover(&dir.path().join("nope")),
            Err(TmError::Config(_))
        ));
    }

    #[test]
    fn invalid_package_json_is_reported_not_guessed() {
        let dir = tempdir();
        write(dir.path(), "package.json", "{ oops");
        assert!(matches!(discover(dir.path()), Err(TmError::Config(_))));
    }
}
