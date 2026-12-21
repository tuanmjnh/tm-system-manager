use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, release: bool, features: Option<&str>, args: &[String]) -> Result<()> {
    let mut cmd = Command::new("cargo");
    cmd.arg("run")
        .arg("-p")
        .arg("tm-system-manager")
        .current_dir(root);
    if release {
        cmd.arg("--release");
    }
    if let Some(features) = features {
        cmd.arg("--features").arg(features);
    }
    if !args.is_empty() {
        cmd.arg("--");
        for arg in args {
            cmd.arg(arg);
        }
    }
    let status = cmd.status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}
