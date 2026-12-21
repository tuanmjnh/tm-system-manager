pub const MAX_CONCURRENCY: usize = 8;

use crate::services::download_backend::{DownloadManager, DownloadRecord, DownloadState};
use crate::services::storage::AppPaths;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
    Canceled,
}

impl DownloadStatus {
    pub fn label(&self) -> &'static str {
        match self {
            DownloadStatus::Queued => "Queued",
            DownloadStatus::Downloading => "Downloading",
            DownloadStatus::Paused => "Paused",
            DownloadStatus::Completed => "Completed",
            DownloadStatus::Failed => "Failed",
            DownloadStatus::Canceled => "Canceled",
        }
    }
    pub fn is_finished(&self) -> bool {
        matches!(self, DownloadStatus::Completed | DownloadStatus::Canceled)
    }
}

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub status: DownloadStatus,
    pub progress: f32,
    pub attempts: u32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
}

impl DownloadJob {
    pub fn fraction(&self) -> f32 {
        self.progress
    }
}

#[derive(Clone)]
pub struct DownloadQueue {
    pub max_concurrent: usize,
    manager: Arc<DownloadManager>,
}

impl Default for DownloadQueue {
    fn default() -> Self {
        Self::new(2)
    }
}

impl DownloadQueue {
    pub fn new(max_concurrent: usize) -> Self {
        let paths = AppPaths::new();
        let _ = paths.ensure();
        let manager = DownloadManager::new(paths);
        manager.set_max_concurrent(max_concurrent.max(1));
        Self {
            max_concurrent: max_concurrent.max(1),
            manager,
        }
    }

    pub fn manager(&self) -> Arc<DownloadManager> {
        Arc::clone(&self.manager)
    }

    fn map_record(record: &DownloadRecord) -> DownloadJob {
        let status = match record.state {
            DownloadState::Queued => DownloadStatus::Queued,
            DownloadState::Paused => DownloadStatus::Paused,
            DownloadState::Completed => DownloadStatus::Completed,
            DownloadState::Failed => DownloadStatus::Failed,
            DownloadState::Cancelled => DownloadStatus::Canceled,
            _ => DownloadStatus::Downloading,
        };
        DownloadJob {
            id: record.id,
            url: record.url.clone(),
            filename: record.file_name.clone(),
            status,
            progress: record.progress_fraction().unwrap_or(0.0),
            attempts: record.attempt,
            downloaded_bytes: record.downloaded_bytes,
            total_bytes: record.total_bytes.unwrap_or(0),
            error: record.error.clone(),
        }
    }

    pub fn jobs(&self) -> Vec<DownloadJob> {
        self.manager
            .snapshot()
            .iter()
            .map(Self::map_record)
            .collect()
    }

    pub fn enqueue(&mut self, url: &str) -> Result<u64, String> {
        self.manager.set_max_concurrent(self.max_concurrent);
        self.manager
            .enqueue(url, None, Some(self.manager.default_destination()))
    }

    pub fn tick(&mut self) {
        self.manager.set_max_concurrent(self.max_concurrent);
    }

    pub fn active_count(&self) -> usize {
        self.jobs()
            .iter()
            .filter(|j| {
                j.status == DownloadStatus::Downloading || j.status == DownloadStatus::Queued
            })
            .count()
    }

    pub fn completed_count(&self) -> usize {
        self.jobs()
            .iter()
            .filter(|j| j.status == DownloadStatus::Completed)
            .count()
    }

    pub fn clear_finished(&mut self) -> usize {
        let before = self.jobs().len();
        self.manager.clear_history();
        let after = self.jobs().len();
        before.saturating_sub(after)
    }

    pub fn max_concurrent(&self) -> usize {
        self.max_concurrent
    }

    pub fn pause(&mut self, id: u64) -> Result<(), String> {
        self.manager.pause(id);
        Ok(())
    }

    pub fn resume(&mut self, id: u64) -> Result<(), String> {
        self.manager.resume(id)
    }

    pub fn cancel(&mut self, id: u64) -> Result<(), String> {
        self.manager.cancel(id);
        Ok(())
    }

    pub fn retry(&mut self, id: u64) -> Result<(), String> {
        self.manager.retry(id)
    }

    pub fn fail(&mut self, id: u64, _err: &str) -> Result<(), String> {
        self.manager.cancel(id);
        Ok(())
    }

    pub fn set_max_concurrent(&mut self, value: usize) {
        self.max_concurrent = value.max(1);
        self.manager.set_max_concurrent(self.max_concurrent);
    }
}
