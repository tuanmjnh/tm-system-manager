use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, _check_only: bool, args: &[String]) -> Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.arg("run").current_dir(root).arg("--").arg("update-tool");
    for arg in args {
        cmd.arg(arg);
    }
    let status = cmd.status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
