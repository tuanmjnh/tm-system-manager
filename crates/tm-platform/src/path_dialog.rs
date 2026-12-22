//! Abstracts native file/folder picking. Keeps the desktop shell free of
//! platform specifics and allows swapping implementations (e.g. for testing).
//!
//! The initial implementation uses `rfd` behind the scenes. The dialog is always
//! launched off the UI thread so it never blocks a latency-sensitive frame.

use std::path::PathBuf;

/// Outcome of a folder picker request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathDialogResult {
    Selected(PathBuf),
    Cancelled,
}

/// Trait for picking a folder. Implementations must not block the calling thread.
pub trait PathDialog: Send + Sync {
    /// Spawns a native folder picker and calls `callback` with the result.
    /// This returns immediately; the dialog runs asynchronously.
    fn pick_folder(&self, callback: Box<dyn FnOnce(PathDialogResult) + Send + 'static>);
}

/// No-op implementation that always returns `Cancelled`. Useful for tests
/// or headless environments.
pub struct NullPathDialog;

impl PathDialog for NullPathDialog {
    fn pick_folder(&self, callback: Box<dyn FnOnce(PathDialogResult) + Send + 'static>) {
        callback(PathDialogResult::Cancelled);
    }
}

/// rfd-based implementation. Requires the `rfd` feature.
#[cfg(feature = "rfd")]
mod rfd_impl {
    use super::*;
    use rfd::AsyncFileDialog;
    use std::sync::Arc;

    /// Zero-sized inner type; the Arc is only needed to make the wrapper Clone + Send + Sync.
    #[derive(Clone)]
    struct RfdPathDialogInner;

    /// Wrapper around Arc<RfdPathDialogInner> to satisfy `Clone + Send + Sync` for trait objects.
    /// The inner Arc is never directly read; it only enables cloning the dialog handle.
    #[allow(dead_code)]
    #[derive(Clone)]
    pub struct RfdPathDialog(Arc<RfdPathDialogInner>);

    impl Default for RfdPathDialog {
        fn default() -> Self {
            Self(Arc::new(RfdPathDialogInner))
        }
    }

    impl PathDialog for RfdPathDialog {
        fn pick_folder(&self, callback: Box<dyn FnOnce(PathDialogResult) + Send + 'static>) {
            // Launch the dialog on a background thread to avoid blocking the UI thread
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                let result = rt.block_on(async {
                    AsyncFileDialog::new()
                        .pick_folder()
                        .await
                        .map(|handle| PathDialogResult::Selected(handle.path().to_path_buf()))
                        .unwrap_or(PathDialogResult::Cancelled)
                });
                callback(result);
            });
        }
    }
}

/// Factory to create the default platform-specific PathDialog.
/// Requires the `rfd` feature to be enabled.
#[cfg(feature = "rfd")]
pub fn default_path_dialog() -> Box<dyn PathDialog> {
    Box::new(rfd_impl::RfdPathDialog::default())
}

/// Factory that returns the null implementation (for testing/headless).
pub fn null_path_dialog() -> Box<dyn PathDialog> {
    Box::new(NullPathDialog)
}
