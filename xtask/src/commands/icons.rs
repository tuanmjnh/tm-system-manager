use anyhow::{anyhow, Result};
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, check: bool) -> Result<()> {
    let source = root.join("assets/icons/icon-source.png");
    if check {
        if source.exists() {
            println!("Icon source present: {}", source.display());
            return Ok(());
        }
        return Err(anyhow!("Icon source missing: {}", source.display()));
    }
    let script = root.join("scripts/build-icons.ps1");
    if !script.exists() {
        println!("No build-icons script found; skipping icon generation.");
        return Ok(());
    }
    // Run the local script in this process only; this does not change system policy.
    let status = Command::new("powershell.exe")
        .arg("-NoProfile")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(&script)
        .current_dir(root)
        .status()
        .map_err(|e| anyhow!("Failed to run build-icons.ps1: {e}"))?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
