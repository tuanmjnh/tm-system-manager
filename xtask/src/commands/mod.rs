use crate::cli::Command;
use anyhow::Result;
use std::path::PathBuf;

pub mod build;
pub mod ci;
pub mod clean;
pub mod dev;
pub mod doctor;
pub mod icons;
pub mod package;
pub mod tailwind;
pub mod update_tool;

pub fn dispatch(cli: crate::cli::Cli, root: &PathBuf) -> Result<()> {
    match cli.command {
        Command::Doctor { json } => doctor::run(root, json),
        Command::Dev {
            release,
            features,
            args,
        } => dev::run(root, release, features.as_deref(), &args),
        Command::Build {
            release,
            target,
            features,
        } => build::run(root, release, target.as_deref(), features.as_deref()),
        Command::Clean { all, dry_run } => clean::run(root, all, dry_run),
        Command::Tailwind { watch } => tailwind::run(root, watch),
        Command::Icons { check } => icons::run(root, check),
        Command::Package {
            format,
            target,
            skip_build,
            skip_portable,
            skip_installer,
            version,
        } => package::run(
            root,
            &format,
            target.as_deref(),
            skip_build,
            skip_portable,
            skip_installer,
            version.as_deref(),
        ),
        Command::UpdateTool {
            check_only,
            args,
        } => update_tool::run(root, check_only, &args),
        Command::Ci { release } => ci::run(root, release),
    }
}
