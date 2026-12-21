//! Adds the manager's own folder to a project's `.gitignore` (spec §3.6), never removing
//! or reordering existing rules.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tm_domain::TmError;

use crate::atomic::write_atomic;

pub const MANAGER_DIR_RULE: &str = ".tm-app-manager/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitIgnorePlan {
    pub file: PathBuf,
    pub rule: &'static str,
    pub already_present: bool,
    /// One `+` line for a human, or `already present`.
    pub diff: String,
}

/// Everything is computed here and written only by `apply_gitignore`, so the CLI can show
/// the diff and wait for an explicit `--apply`.
pub fn plan_gitignore(source_root: &Path) -> Result<GitIgnorePlan, TmError> {
    if !source_root.join(".git").is_dir() {
        return Err(TmError::Config(format!(
            "{} is not a git repository (no .git directory)",
            source_root.display()
        )));
    }
    let file = source_root.join(".gitignore");
    let existing = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(source) if source.kind() == ErrorKind::NotFound => String::new(),
        Err(source) => {
            return Err(TmError::Io {
                path: file.clone(),
                source,
            });
        }
    };
    let already_present = existing.lines().any(|line| {
        let line = line.trim();
        line == MANAGER_DIR_RULE || line == ".tm-app-manager"
    });
    Ok(GitIgnorePlan {
        file,
        rule: MANAGER_DIR_RULE,
        already_present,
        diff: if already_present {
            "already present".to_string()
        } else {
            format!("+ {MANAGER_DIR_RULE}")
        },
    })
}

/// Writes the rule (creating the file when absent) and returns the backup path, or `None`
/// when the rule was already there.
pub fn apply_gitignore(plan: &GitIgnorePlan) -> Result<Option<PathBuf>, TmError> {
    if plan.already_present {
        return Ok(None);
    }
    let file = plan.file.clone();
    let existing = match std::fs::read_to_string(&file) {
        Ok(text) => Some(text),
        Err(source) if source.kind() == ErrorKind::NotFound => None,
        Err(source) => {
            return Err(TmError::Io {
                path: file.clone(),
                source,
            });
        }
    };
    let backup = existing.as_ref().map(|_| {
        let mut name = file.as_os_str().to_os_string();
        name.push(".tm-app-manager.bak");
        PathBuf::from(name)
    });

    let eol = match &existing {
        Some(text) if text.contains("\r\n") => "\r\n",
        _ => "\n",
    };
    let mut updated = existing.unwrap_or_default();
    if !updated.is_empty() {
        if !updated.ends_with('\n') {
            updated.push_str(eol);
        }
        updated.push_str(eol);
    }
    updated.push_str(plan.rule);
    updated.push_str(eol);

    if let Some(backup) = &backup {
        std::fs::copy(&file, backup).map_err(|source| TmError::Io {
            path: backup.clone(),
            source,
        })?;
    }
    write_atomic(&file, updated.as_bytes())?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::tempdir;

    #[test]
    fn non_git_folder_is_rejected() {
        let dir = tempdir();
        assert!(matches!(
            plan_gitignore(dir.path()),
            Err(TmError::Config(_))
        ));
    }

    #[test]
    fn appends_rule_preserving_crlf_and_existing_rules() {
        let dir = tempdir();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let file = dir.path().join(".gitignore");
        fs::write(&file, "node_modules/\r\n.env\r\n").unwrap();

        let plan = plan_gitignore(dir.path()).unwrap();
        assert!(!plan.already_present);
        assert_eq!(plan.diff, "+ .tm-app-manager/");
        let backup = apply_gitignore(&plan).unwrap().expect("backup");
        assert_eq!(
            fs::read_to_string(&backup).unwrap(),
            "node_modules/\r\n.env\r\n"
        );
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "node_modules/\r\n.env\r\n\r\n.tm-app-manager/\r\n"
        );
    }

    #[test]
    fn existing_rule_is_idempotent() {
        let dir = tempdir();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".gitignore"), ".tm-app-manager/\n").unwrap();
        let plan = plan_gitignore(dir.path()).unwrap();
        assert!(plan.already_present);
        assert_eq!(plan.diff, "already present");
        assert!(apply_gitignore(&plan).unwrap().is_none());
        assert_eq!(
            fs::read_to_string(dir.path().join(".gitignore")).unwrap(),
            ".tm-app-manager/\n"
        );
    }

    #[test]
    fn missing_gitignore_is_created() {
        let dir = tempdir();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let plan = plan_gitignore(dir.path()).unwrap();
        assert!(apply_gitignore(&plan).unwrap().is_none());
        assert_eq!(
            fs::read_to_string(dir.path().join(".gitignore")).unwrap(),
            ".tm-app-manager/\n"
        );
        assert!(!dir.path().join(".gitignore.tm-app-manager.bak").exists());
    }

    #[test]
    fn unterminated_last_line_still_gets_a_separator() {
        let dir = tempdir();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let file = dir.path().join(".gitignore");
        fs::write(&file, "node_modules/").unwrap();
        let plan = plan_gitignore(dir.path()).unwrap();
        apply_gitignore(&plan).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "node_modules/\n\n.tm-app-manager/\n"
        );
    }
}
