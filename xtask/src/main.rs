use anyhow::Result;
use clap::Parser;

mod cli;
mod commands;
mod paths;

use cli::Cli;

fn main() {
    // On Windows, the linker can fail to create its temporary files when the
    // process runs from the default user temp directory location inherited from
    // cargo. Point TMP/TEMP at a project-local directory instead.
    #[cfg(windows)]
    {
        let root = paths::project_root();
        let tmp = root.join(".tmp");
        let _ = std::fs::create_dir_all(&tmp);
        std::env::set_var("TMP", &tmp);
        std::env::set_var("TEMP", &tmp);
    }

    if let Err(error) = run() {
        eprintln!("xtask: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let root = paths::project_root();
    commands::dispatch(cli, &root)
}
