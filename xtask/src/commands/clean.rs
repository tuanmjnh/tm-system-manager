use anyhow::{anyhow, Result};
use std::path::PathBuf;

pub fn run(root: &PathBuf, _all: bool, dry_run: bool) -> Result<()> {
    let target = root.join("target");
    if !target.exists() {
        println!("Nothing to clean: '{}' does not exist.", target.display());
        return Ok(());
    }
    // Canonicalize and guard.
    let resolved = target
        .canonicalize()
        .map_err(|e| anyhow!("Cannot resolve target: {e}"))?;
    let expected = target
        .canonicalize()
        .unwrap_or_else(|_| target.clone());
    if resolved != expected {
        return Err(anyhow!("Cleanup refused: resolved path mismatch"));
    }
    if resolved.file_name().and_then(|s| s.to_str()) != Some("target") {
        return Err(anyhow!("Cleanup refused: not the project target directory"));
    }
    if !resolved.starts_with(root.canonicalize().unwrap_or_else(|_| root.clone())) {
        return Err(anyhow!("Cleanup refused: target outside project root"));
    }

    if dry_run {
        println!("Would remove: {}", resolved.display());
        return Ok(());
    }
    // Avoid following symlinks: remove only if not symlink.
    if resolved.is_symlink() {
        return Err(anyhow!("Cleanup refused: target is a symlink"));
    }
    std::fs::remove_dir_all(&resolved)?;
    println!("Removed project build directory: {}", resolved.display());
    Ok(())
}
