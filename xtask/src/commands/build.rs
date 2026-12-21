use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, release: bool, target: Option<&str>, features: Option<&str>) -> Result<()> {
    let mut command = Command::new("cargo");
    for (k, _) in std::env::vars() {
        if k.starts_with("CARGO") || k.starts_with("RUST") {
            command.env_remove(&k);
        }
    }
    command
        .arg("build")
        .arg("-p")
        .arg("tm-system-manager")
        .current_dir(root);
    if release {
        command.arg("--release");
    }
    if let Some(target) = target {
        command.arg("--target").arg(target);
    }
    if let Some(features) = features {
        command.arg("--features").arg(features);
    }
    let status = command.status()?;
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    let profile = if release { "release" } else { "debug" };
    let target_dir = if let Some(t) = target {
        root.join("target").join(t).join(profile)
    } else {
        root.join("target").join(profile)
    };
    let exe = target_dir.join("tm-system-manager.exe");
    if exe.exists() {
        println!("Built: {}", exe.display());
    }
    Ok(())
}
