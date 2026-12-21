use anyhow::{anyhow, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(
    root: &PathBuf,
    _format: &str,
    _target: Option<&str>,
    skip_build: bool,
    skip_portable: bool,
    skip_installer: bool,
    version: Option<&str>,
) -> Result<()> {
    let version = match version {
        Some(v) => v.to_string(),
        None => read_version(root)?,
    };

    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;

    if !skip_build {
        let status = Command::new("cargo")
            .arg("build")
            .arg("--release")
            .current_dir(root)
            .status()?;
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
    }

    let release_dir = root.join("target").join("release");
    let exe_name = "tm-system-manager.exe";
    let binary = release_dir.join(exe_name);
    if !binary.exists() {
        return Err(anyhow!("Release binary not found: {}", binary.display()));
    }

    if !skip_portable {
        let zip_path = dist.join(format!("TM-System-Manager-{version}-portable.zip"));
        if zip_path.exists() {
            fs::remove_file(&zip_path)?;
        }
        let stage = std::env::temp_dir().join(format!("tm-package-{}", std::process::id()));
        if stage.exists() {
            let _ = fs::remove_dir_all(&stage);
        }
        fs::create_dir_all(&stage)?;
        fs::copy(&binary, stage.join(exe_name))?;
        let readme = root.join("README.md");
        if readme.exists() {
            fs::copy(&readme, stage.join("README.md"))?;
        }
        let license = root.join("LICENSE");
        if license.exists() {
            fs::copy(&license, stage.join("LICENSE"))?;
        }
        // Use tar to create a zip archive (available on Windows 10+).
        let status = Command::new("tar")
            .arg("-a")
            .arg("-c")
            .arg("-f")
            .arg(&zip_path)
            .arg("-C")
            .arg(&stage)
            .arg(".")
            .status()?;
        let _ = fs::remove_dir_all(&stage);
        if !status.success() {
            return Err(anyhow!("Failed to create portable zip"));
        }
        println!("Portable package: {}", zip_path.display());
    }

    if !skip_installer {
        // Try Inno Setup
        let iscc = find_iscc();
        if let Some(iscc_path) = iscc {
            let iss = root.join("installer/windows.iss");
            if iss.exists() {
                let icon = root.join("assets/icons/icon.ico");
                let status = Command::new(&iscc_path)
                    .arg(format!("/DAppVersion={version}"))
                    .arg(format!("/DReleaseDir={}", release_dir.display()))
                    .arg(format!("/DOutputDir={}", dist.display()))
                    .arg(format!("/DAppExe={exe_name}"))
                    .arg(format!("/DAppIcon={}", icon.display()))
                    .arg(&iss)
                    .status()?;
                if !status.success() {
                    return Err(anyhow!("Installer build failed"));
                }
                println!("Installer built in {}", dist.display());
            } else {
                println!("installer/windows.iss not found; skipping installer.");
            }
        } else {
            println!("Inno Setup (ISCC.exe) not found; installer not built.");
        }
    }

    println!("Package version: {version}");
    Ok(())
}

fn read_version(root: &Path) -> Result<String> {
    let manifest = fs::read_to_string(root.join("Cargo.toml"))?;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("version") {
            if let Some(start) = trimmed.find('"') {
                if let Some(end) = trimmed[start + 1..].find('"') {
                    return Ok(trimmed[start + 1..start + 1 + end].to_string());
                }
            }
        }
    }
    Err(anyhow!("Cannot read version from Cargo.toml"))
}

fn find_iscc() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("ISCC_PATH") {
        let p = PathBuf::from(path);
        if p.exists() {
            return Some(p);
        }
    }
    // PATH
    if let Ok(output) = Command::new("where").arg("ISCC.exe").output() {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(line) = text.lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let candidates = [
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|v| format!("{v}\\Programs\\Inno Setup 6\\ISCC.exe")),
        Some("C:\\Program Files (x86)\\Inno Setup 6\\ISCC.exe".to_string()),
        Some("C:\\Program Files\\Inno Setup 6\\ISCC.exe".to_string()),
    ];
    for c in candidates.into_iter().flatten() {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}
