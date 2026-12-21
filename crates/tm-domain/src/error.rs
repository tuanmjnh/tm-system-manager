use std::path::PathBuf;

/// Every error crossing the core boundary. Translates to a stable CLI exit code.
#[derive(Debug, thiserror::Error)]
pub enum TmError {
    #[error("invalid configuration: {0}")]
    Config(String),
    #[error("io error at {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("unsupported settings schema version {found} (this build supports {supported})")]
    SchemaVersion { found: u32, supported: u32 },
    #[error("platform error: {0}")]
    Platform(String),
    #[error("not implemented yet: {0}")]
    NotImplemented(String),
    #[error("not found: {0}")]
    NotFound(String),
}

/// Documented in `docs/cli-exit-codes.md`. 2 is reserved for clap usage errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ErrorCode {
    Ok = 0,
    Internal = 1,
    ConfigInvalid = 3,
    SchemaUnsupported = 4,
    PlatformUnsupported = 5,
    DoctorUnhealthy = 6,
    NotFound = 7,
}

impl ErrorCode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TmError {
    pub fn code(&self) -> ErrorCode {
        match self {
            TmError::Config(_) => ErrorCode::ConfigInvalid,
            TmError::SchemaVersion { .. } => ErrorCode::SchemaUnsupported,
            TmError::Platform(_) => ErrorCode::PlatformUnsupported,
            TmError::Io { .. } | TmError::NotImplemented(_) => ErrorCode::Internal,
            TmError::NotFound(_) => ErrorCode::NotFound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_map_per_variant() {
        assert_eq!(TmError::Config("x".into()).code(), ErrorCode::ConfigInvalid);
        assert_eq!(
            TmError::SchemaVersion {
                found: 2,
                supported: 1
            }
            .code(),
            ErrorCode::SchemaUnsupported
        );
        assert_eq!(
            TmError::Platform("x".into()).code(),
            ErrorCode::PlatformUnsupported
        );
        assert_eq!(ErrorCode::DoctorUnhealthy.as_i32(), 6);
        assert_eq!(
            TmError::NotFound("tm-hub".into()).code(),
            ErrorCode::NotFound
        );
        assert_eq!(ErrorCode::NotFound.as_i32(), 7);
    }

    #[test]
    fn schema_version_error_names_both_versions() {
        let msg = TmError::SchemaVersion {
            found: 3,
            supported: 1,
        }
        .to_string();
        assert!(msg.contains('3') && msg.contains('1'), "{msg}");
    }
}
