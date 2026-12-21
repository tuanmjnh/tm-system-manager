use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "xtask", version, about = "TM System Manager build tasks", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Check toolchain and project prerequisites.
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Run the application in development mode.
    Dev {
        #[arg(long)]
        release: bool,
        #[arg(long = "features")]
        features: Option<String>,
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Build the application.
    Build {
        #[arg(long)]
        release: bool,
        #[arg(long)]
        target: Option<String>,
        #[arg(long = "features")]
        features: Option<String>,
    },
    /// Remove build output (target/ only).
    Clean {
        #[arg(long)]
        all: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Build or watch Tailwind CSS (not configured for this GPUI project).
    Tailwind {
        #[arg(long)]
        watch: bool,
    },
    /// Generate or check icon assets.
    Icons {
        #[arg(long)]
        check: bool,
    },
    /// Create a portable package (and installer if available).
    Package {
        #[arg(long, default_value = "portable")]
        format: String,
        #[arg(long)]
        target: Option<String>,
        #[arg(long)]
        skip_build: bool,
        #[arg(long)]
        skip_portable: bool,
        #[arg(long)]
        skip_installer: bool,
        #[arg(long)]
        version: Option<String>,
    },
    /// Update developer tools / run release signing utilities.
    UpdateTool {
        #[arg(long)]
        check_only: bool,
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Run the standard CI checks.
    Ci {
        #[arg(long)]
        release: bool,
    },
}
