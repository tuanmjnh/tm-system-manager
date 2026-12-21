use anyhow::Result;
use std::path::PathBuf;

pub fn run(root: &PathBuf, _watch: bool) -> Result<()> {
    // GPUI template does not use Tailwind. Report not configured.
    let configured = root.join("tailwind.config.js").exists()
        || root.join("tailwind.config.ts").exists()
        || root.join("tailwind.config.cjs").exists();
    if !configured {
        println!("Tailwind is not configured for this project; nothing to do.");
        return Ok(());
    }
    println!("Tailwind configured but build step not implemented yet.");
    Ok(())
}
