use anyhow::Result;
use std::path::PathBuf;
use std::process::Command;

pub fn run(root: &PathBuf, release: bool) -> Result<()> {
    let steps: &[(&str, &[&str])] = &[
        ("cargo", &["fmt", "--all", "--", "--check"]),
        ("cargo", &["check", "-p", "tm-system-manager", "--all-targets"]),
        ("cargo", &["clippy", "-p", "tm-system-manager", "--all-targets", "--", "-D", "warnings"]),
        ("cargo", &["test", "-p", "tm-system-manager"]),
    ];
    for (program, args) in steps {
        println!("Running: {} {}", program, args.join(" "));
        let status = Command::new(program).args(*args).current_dir(root).status()?;
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
    }
    if release {
        let status = Command::new("cargo")
            .arg("build")
            .arg("--release")
            .current_dir(root)
            .status()?;
        if !status.success() {
            std::process::exit(status.code().unwrap_or(1));
        }
    }
    Ok(())
}
