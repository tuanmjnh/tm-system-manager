//! Application services: the use cases shared by the CLI and the desktop shell.

pub mod atomic;
pub mod discovery;
pub mod doctor;
pub mod gitignore;
pub mod paths;
pub mod registry;
pub mod settings;
pub mod snapshot;

pub use atomic::write_atomic;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};

    use tempfile::TempDir;
    use tm_domain::TmError;
    use tm_platform::Platform;

    /// The agent sandbox denies writes to the system temp directory, and keeping fixtures
    /// inside `target/` keeps them on the same volume as the code being tested.
    pub fn tempdir() -> TempDir {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp");
        std::fs::create_dir_all(&base).expect("create target/test-tmp");
        // Canonicalize so fixture paths carry no `..`; path validation rejects traversal.
        // `canonicalize` yields a verbatim `\\?\D:\...` path on Windows, which collapses `..`
        // inside `join`, so drop the prefix and keep the plain form users type.
        let base = std::fs::canonicalize(&base).expect("canonicalize target/test-tmp");
        let base = match base.to_string_lossy().strip_prefix(r"\\?\") {
            Some(plain) => PathBuf::from(plain),
            None => base,
        };
        tempfile::Builder::new()
            .prefix("tm-")
            .tempdir_in(base)
            .expect("create fixture directory")
    }

    pub struct FakePlatform(PathBuf);

    impl FakePlatform {
        pub fn new(root: &Path) -> Self {
            Self(root.to_path_buf())
        }
    }

    impl Platform for FakePlatform {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn config_dir(&self) -> Result<PathBuf, TmError> {
            Ok(self.0.join("config"))
        }
        fn data_dir(&self) -> Result<PathBuf, TmError> {
            Ok(self.0.join("data"))
        }
        fn temp_dir(&self) -> Result<PathBuf, TmError> {
            Ok(self.0.join("temp"))
        }
        fn home_dir(&self) -> Result<PathBuf, TmError> {
            Ok(self.0.to_path_buf())
        }
    }
}
