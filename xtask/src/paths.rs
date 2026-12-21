use std::path::PathBuf;

pub fn project_root() -> PathBuf {
    // xtask is a workspace member; its manifest dir is <root>/xtask.
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or(manifest_dir)
}
