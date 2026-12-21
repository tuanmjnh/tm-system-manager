use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tm_domain::TmError;
use uuid::Uuid;

/// Write through a temp file in the same directory, then rename over the target.
/// `std::fs::rename` replaces an existing file on Windows (MoveFileEx) and on Unix, so a
/// reader never sees a truncated document.
///
/// The caller must create the parent directory first; this never creates it.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), TmError> {
    let parent = path.parent().ok_or_else(|| {
        TmError::Config(format!("path has no parent directory: {}", path.display()))
    })?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| TmError::Config(format!("path has no file name: {}", path.display())))?;
    let tmp = parent.join(format!(".{file_name}.tmp-{}", Uuid::new_v4()));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();

    if let Err(source) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(TmError::Io { path: tmp, source });
    }

    fs::rename(&tmp, path).map_err(|source| {
        let _ = fs::remove_file(&tmp);
        TmError::Io {
            path: PathBuf::from(path),
            source,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::tempdir;

    #[test]
    fn replaces_existing_file_and_leaves_no_temp_behind() {
        let dir = tempdir();
        let path = dir.path().join("a.json");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
