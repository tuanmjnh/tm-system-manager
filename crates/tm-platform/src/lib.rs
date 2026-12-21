//! OS abstraction. Platform facts (directories, and later processes) live behind traits.

mod native;
mod path_dialog;

pub use native::NativePlatform;
pub use path_dialog::{PathDialog, PathDialogResult, null_path_dialog};
#[cfg(feature = "rfd")]
pub use path_dialog::default_path_dialog;

use std::path::PathBuf;

use tm_domain::TmError;

pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;
    fn config_dir(&self) -> Result<PathBuf, TmError>;
    fn data_dir(&self) -> Result<PathBuf, TmError>;
    fn temp_dir(&self) -> Result<PathBuf, TmError>;
    fn home_dir(&self) -> Result<PathBuf, TmError>;
}
