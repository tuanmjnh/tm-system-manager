//! Domain entities, value objects and error taxonomy. No OS, UI or storage dependencies.

pub mod app;
pub mod error;

pub use app::{
    APP_REGISTRY_SCHEMA_VERSION, AppId, AppPathOverrides, AppRecord, EffectivePaths,
    PackageManager, PathKey, PathTemplate, StackInfo, StackKind,
};
pub use error::{ErrorCode, TmError};

/// Version of the persisted global settings document.
pub const GLOBAL_SETTINGS_SCHEMA_VERSION: u32 = 3;
