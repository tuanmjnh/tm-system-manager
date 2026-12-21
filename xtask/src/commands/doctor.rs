use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, _json: bool) -> Result<()> {
    println!("[CHECK] Project root: {}", root.display());

    // Rust toolchain
    let rustc = Command::new("rustc").arg("--version").output();
    match rustc {
        Ok(output) if output.status.success() => {
            println!(
                "[OK] {}",
                String::from_utf8_lossy(&output.stdout).trim()
            );
        }
        _ => println!("[FAIL] rustc not found"),
    }
    let cargo = Command::new("cargo").arg("--version").output();
    match cargo {
        Ok(output) if output.status.success() => {
            println!(
                "[OK] {}",
                String::from_utf8_lossy(&output.stdout).trim()
            );
        }
        _ => println!("[FAIL] cargo not found"),
    }

    // Manifest
    if root.join("Cargo.toml").exists() {
        println!("[OK] Cargo.toml found");
    } else {
        println!("[FAIL] Cargo.toml missing");
    }

    // Icon source
    let icon_source = root.join("assets/icons/icon-source.png");
    if icon_source.exists() {
        println!("[OK] Icon source present");
    } else {
        println!("[WARN] Icon source missing: {}", icon_source.display());
    }

    // Tailwind: not configured
    if root.join("tailwind.config.js").exists()
        || root.join("tailwind.config.ts").exists()
        || root.join("package.json").exists()
    {
        // package.json may exist for other reasons; only treat tailwind as configured
        // when tailwindcss is declared in it.
        let configured = root.join("package.json").exists()
            && std::fs::read_to_string(root.join("package.json"))
                .unwrap_or_default()
                .contains("tailwind");
        if configured {
            println!("[OK] Tailwind configured");
        } else {
            println!("[SKIP] Tailwind (not configured)");
        }
    } else {
        println!("[SKIP] Tailwind (not configured)");
    }

    // Output dirs writable
    let target = root.join("target");
    if std::fs::create_dir_all(&target).is_ok() {
        println!("[OK] target/ writable");
    } else {
        println!("[WARN] target/ not writable");
    }

    println!("[OK] Code signing not configured; release will be unsigned");
    Ok(())
}
