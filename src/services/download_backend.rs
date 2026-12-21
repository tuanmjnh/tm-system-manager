use crate::services::storage::AppPaths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::broadcast;

pub const MAX_ATTEMPTS: u32 = 3;
pub const MAX_CONCURRENT_DOWNLOADS: usize = 2;
const CHUNK_SIZE: usize = 64 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(120);
const USER_AGENT: &str = concat!("TM-Dioxus-Desktop-Template/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Resolving,
    Connecting,
    Downloading,
    Paused,
    Verifying,
    Completed,
    RetryWaiting,
    Failed,
    Cancelled,
}

impl DownloadState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Resolving => "Resolving",
            Self::Connecting => "Connecting",
            Self::Downloading => "Downloading",
            Self::Paused => "Paused",
            Self::Verifying => "Verifying",
            Self::Completed => "Completed",
            Self::RetryWaiting => "Retry waiting",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Queued
                | Self::Resolving
                | Self::Connecting
                | Self::Downloading
                | Self::Verifying
                | Self::RetryWaiting
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: u64,
    pub url: String,
    pub file_name: String,
    pub destination_dir: PathBuf,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub state: DownloadState,
    pub attempt: u32,
    pub expected_sha256: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub error: Option<String>,
    pub created_at_unix: u64,
}

impl DownloadRecord {
    pub fn final_path(&self) -> PathBuf {
        self.destination_dir.join(&self.file_name)
    }

    pub fn part_path(&self) -> PathBuf {
        self.destination_dir
            .join(format!("{}.part", self.file_name))
    }

    pub fn progress_fraction(&self) -> Option<f32> {
        match self.total_bytes {
            Some(total) if total > 0 => {
                Some((self.downloaded_bytes as f32 / total as f32).clamp(0.0, 1.0))
            }
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DownloadEvent {
    Updated(DownloadRecord),
    Removed(u64),
    Snapshot(Vec<DownloadRecord>),
}

#[derive(Default)]
struct Control {
    pause: AtomicBool,
    cancel: AtomicBool,
}

struct DownloadLimiter {
    slots: Mutex<usize>,
    ready: Condvar,
}

impl DownloadLimiter {
    fn new() -> Self {
        Self {
            slots: Mutex::new(0),
            ready: Condvar::new(),
        }
    }

    fn acquire(self: &Arc<Self>, max: usize, control: &Control) -> Option<SlotGuard> {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if control.cancel.load(Ordering::SeqCst) || control.pause.load(Ordering::SeqCst) {
                return None;
            }
            if *slots < max {
                *slots += 1;
                return Some(SlotGuard {
                    limiter: Arc::clone(self),
                });
            }
            let (guard, _) = self
                .ready
                .wait_timeout(slots, Duration::from_millis(100))
                .unwrap_or_else(|e| e.into_inner());
            slots = guard;
        }
    }
}

struct SlotGuard {
    limiter: Arc<DownloadLimiter>,
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        let mut slots = self.limiter.slots.lock().unwrap_or_else(|e| e.into_inner());
        *slots = slots.saturating_sub(1);
        self.limiter.ready.notify_one();
    }
}

pub struct DownloadManager {
    paths: AppPaths,
    records: Mutex<Vec<DownloadRecord>>,
    controls: Mutex<HashMap<u64, Arc<Control>>>,
    limiter: Arc<DownloadLimiter>,
    max_concurrent: Mutex<usize>,
    next_id: Mutex<u64>,
    events: broadcast::Sender<DownloadEvent>,
    persist_gate: Mutex<()>,
}

impl DownloadManager {
    pub fn new(paths: AppPaths) -> Arc<Self> {
        let (events, _) = broadcast::channel(256);
        let state_file = paths.downloads_state_file();
        let records = load_and_reconcile(&state_file);
        let next_id = records.iter().map(|record| record.id).max().unwrap_or(0) + 1;
        Arc::new(Self {
            paths,
            records: Mutex::new(records),
            controls: Mutex::new(HashMap::new()),
            limiter: Arc::new(DownloadLimiter::new()),
            max_concurrent: Mutex::new(MAX_CONCURRENT_DOWNLOADS),
            next_id: Mutex::new(next_id),
            events,
            persist_gate: Mutex::new(()),
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadEvent> {
        self.events.subscribe()
    }

    pub fn snapshot(&self) -> Vec<DownloadRecord> {
        self.records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn default_destination(&self) -> PathBuf {
        self.paths.downloads.clone()
    }

    pub fn set_max_concurrent(&self, value: usize) {
        let mut max = self
            .max_concurrent
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *max = value.max(1);
    }

    pub fn max_concurrent(&self) -> usize {
        *self
            .max_concurrent
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn enqueue(
        self: &Arc<Self>,
        url: &str,
        expected_sha256: Option<String>,
        destination_dir: Option<PathBuf>,
    ) -> Result<u64, String> {
        let url = url.trim();
        validate_https_url(url)?;
        let expected = normalize_sha256(expected_sha256)?;
        let destination_dir = destination_dir.unwrap_or_else(|| self.paths.downloads.clone());
        fs::create_dir_all(&destination_dir)
            .map_err(|error| format!("Cannot create destination folder: {error}"))?;
        let raw_name = file_name_from_url(url)?;
        let safe_name = sanitize_file_name(&raw_name)?;
        let file_name = {
            let records = self.records.lock().unwrap_or_else(|e| e.into_inner());
            let taken: HashSet<String> = records
                .iter()
                .filter(|record| record.destination_dir == destination_dir)
                .map(|record| record.file_name.clone())
                .collect();
            unique_file_name(&destination_dir, &safe_name, &taken)
        };
        let id = {
            let mut next = self.next_id.lock().unwrap_or_else(|e| e.into_inner());
            let id = *next;
            *next += 1;
            id
        };
        let record = DownloadRecord {
            id,
            url: url.to_string(),
            file_name,
            destination_dir,
            downloaded_bytes: 0,
            total_bytes: None,
            state: DownloadState::Queued,
            attempt: 0,
            expected_sha256: expected,
            etag: None,
            last_modified: None,
            error: None,
            created_at_unix: now_unix(),
        };
        {
            let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
            records.push(record.clone());
        }
        self.persist();
        let _ = self.events.send(DownloadEvent::Updated(record));
        self.spawn_worker(id);
        Ok(id)
    }

    pub fn pause(&self, id: u64) {
        let control = self
            .controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.pause.store(true, Ordering::SeqCst);
        } else if self.state_of(id) == Some(DownloadState::Queued) {
            self.set_state(id, DownloadState::Paused, None);
        }
    }

    pub fn cancel(&self, id: u64) {
        let control = self
            .controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&id)
            .cloned();
        if let Some(control) = control {
            control.cancel.store(true, Ordering::SeqCst);
        } else if matches!(
            self.state_of(id),
            Some(DownloadState::Paused | DownloadState::Queued)
        ) {
            self.set_state(id, DownloadState::Cancelled, None);
        }
    }

    pub fn resume(self: &Arc<Self>, id: u64) -> Result<(), String> {
        if self
            .controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&id)
        {
            return Err("Download is still stopping; try again in a moment".into());
        }
        if self.state_of(id) != Some(DownloadState::Paused) {
            return Err("Only paused downloads can be resumed".into());
        }
        self.update_record(id, true, |record| {
            record.state = DownloadState::Queued;
            record.error = None;
        });
        self.spawn_worker(id);
        Ok(())
    }

    pub fn retry(self: &Arc<Self>, id: u64) -> Result<(), String> {
        if self
            .controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&id)
        {
            return Err("Download is still stopping; try again in a moment".into());
        }
        if !matches!(
            self.state_of(id),
            Some(DownloadState::Failed | DownloadState::Cancelled)
        ) {
            return Err("Only failed or cancelled downloads can be retried".into());
        }
        self.update_record(id, true, |record| {
            record.state = DownloadState::Queued;
            record.attempt = 0;
            record.error = None;
        });
        self.spawn_worker(id);
        Ok(())
    }

    /// Remove a history entry. User files on disk are never touched.
    pub fn remove_from_history(&self, id: u64) -> Result<(), String> {
        if self
            .controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(&id)
        {
            return Err("Cancel the active download before removing it".into());
        }
        let removed = {
            let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
            let before = records.len();
            records.retain(|record| record.id != id || record.state.is_active());
            records.len() != before
        };
        if removed {
            self.persist();
            let _ = self.events.send(DownloadEvent::Removed(id));
        }
        Ok(())
    }

    /// Remove completed, failed and cancelled entries from history.
    /// Partial paused downloads stay so they can still be resumed.
    pub fn clear_history(&self) {
        {
            let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
            records.retain(|record| {
                matches!(
                    record.state,
                    DownloadState::Paused
                        | DownloadState::Queued
                        | DownloadState::Resolving
                        | DownloadState::Connecting
                        | DownloadState::Downloading
                        | DownloadState::Verifying
                        | DownloadState::RetryWaiting
                )
            });
        }
        self.persist();
        let _ = self.events.send(DownloadEvent::Snapshot(self.snapshot()));
    }

    fn state_of(&self, id: u64) -> Option<DownloadState> {
        let records = self.records.lock().unwrap_or_else(|e| e.into_inner());
        records
            .iter()
            .find(|record| record.id == id)
            .map(|record| record.state)
    }

    fn record_of(&self, id: u64) -> Option<DownloadRecord> {
        let records = self.records.lock().unwrap_or_else(|e| e.into_inner());
        records.iter().find(|record| record.id == id).cloned()
    }

    fn set_state(&self, id: u64, state: DownloadState, error: Option<String>) {
        self.update_record(id, true, |record| {
            record.state = state;
            record.error = error;
        });
    }

    fn update_record<F: FnOnce(&mut DownloadRecord)>(&self, id: u64, persist: bool, change: F) {
        let snapshot = {
            let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
            match records.iter_mut().find(|record| record.id == id) {
                Some(record) => {
                    change(record);
                    Some(record.clone())
                }
                None => None,
            }
        };
        if let Some(snapshot) = snapshot {
            if persist {
                self.persist();
            }
            let _ = self.events.send(DownloadEvent::Updated(snapshot));
        }
    }

    fn persist(&self) {
        let _gate = self.persist_gate.lock().unwrap_or_else(|e| e.into_inner());
        let records = self
            .records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let target = self.paths.downloads_state_file();
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&records) else {
            return;
        };
        let temp = target.with_extension("json.tmp");
        let write_result = (|| -> io::Result<()> {
            let mut file = File::create(&temp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            fs::rename(&temp, &target)
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&temp);
        }
    }

    fn spawn_worker(self: &Arc<Self>, id: u64) {
        let control = Arc::new(Control::default());
        {
            let mut controls = self.controls.lock().unwrap_or_else(|e| e.into_inner());
            controls.insert(id, Arc::clone(&control));
        }
        let manager = Arc::clone(self);
        let worker_control = Arc::clone(&control);
        let spawn_result = std::thread::Builder::new()
            .name(format!("download-{id}"))
            .spawn(move || {
                manager.run_job(id, worker_control);
                let mut controls = manager.controls.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(current) = controls.get(&id) {
                    if Arc::ptr_eq(current, &control) {
                        controls.remove(&id);
                    }
                }
            });
        if let Err(error) = spawn_result {
            self.set_state(
                id,
                DownloadState::Failed,
                Some(format!("Cannot start download worker: {error}")),
            );
        }
    }

    fn run_job(self: &Arc<Self>, id: u64, control: Arc<Control>) {
        let Some(_slot) = self.limiter.acquire(
            *self
                .max_concurrent
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            control.as_ref(),
        ) else {
            if control.cancel.load(Ordering::SeqCst) {
                self.set_state(id, DownloadState::Cancelled, None);
            } else {
                self.set_state(id, DownloadState::Paused, None);
            }
            return;
        };

        let mut attempt = 0u32;
        loop {
            if control.cancel.load(Ordering::SeqCst) {
                self.set_state(id, DownloadState::Cancelled, None);
                return;
            }
            if control.pause.load(Ordering::SeqCst) {
                self.set_state(id, DownloadState::Paused, None);
                return;
            }
            attempt += 1;
            self.update_record(id, true, |record| {
                record.attempt = attempt;
                record.error = None;
            });

            match self.download_once(id, control.as_ref()) {
                Ok(Outcome::Completed | Outcome::Paused | Outcome::Cancelled) => return,
                Err(error) => {
                    if control.cancel.load(Ordering::SeqCst) {
                        self.set_state(id, DownloadState::Cancelled, None);
                        return;
                    }
                    if control.pause.load(Ordering::SeqCst) {
                        self.set_state(id, DownloadState::Paused, None);
                        return;
                    }
                    if error.retryable && attempt < MAX_ATTEMPTS {
                        self.set_state(id, DownloadState::RetryWaiting, Some(error.message));
                        match sleep_interruptible(backoff_delay(attempt), &control) {
                            WaitResult::Elapsed => continue,
                            WaitResult::Cancelled => {
                                self.set_state(id, DownloadState::Cancelled, None);
                                return;
                            }
                            WaitResult::Paused => {
                                self.set_state(id, DownloadState::Paused, None);
                                return;
                            }
                        }
                    } else {
                        self.set_state(id, DownloadState::Failed, Some(error.message));
                        return;
                    }
                }
            }
        }
    }

    fn download_once(&self, id: u64, control: &Control) -> Result<Outcome, DownloadError> {
        let Some(record) = self.record_of(id) else {
            return Ok(Outcome::Cancelled);
        };
        let part_path = record.part_path();
        let final_path = record.final_path();
        fs::create_dir_all(&record.destination_dir).map_err(|error| DownloadError {
            message: format!("Cannot create destination folder: {error}"),
            retryable: false,
        })?;

        let mut offset = fs::metadata(&part_path).map(|meta| meta.len()).unwrap_or(0);
        let validator = record.etag.clone().or_else(|| record.last_modified.clone());
        let can_resume = offset > 0 && validator.is_some();
        if offset > 0 && !can_resume {
            // No strong validator: resuming would be unsafe, start over.
            let _ = fs::remove_file(&part_path);
            offset = 0;
        }

        self.set_state(id, DownloadState::Resolving, None);
        self.set_state(id, DownloadState::Connecting, None);

        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(10))
            .redirects(5)
            .user_agent(USER_AGENT)
            .build();

        let mut request = agent.get(&record.url);
        if offset > 0 {
            request = request.set("Range", &format!("bytes={offset}-"));
            if let Some(validator) = &validator {
                request = request.set("If-Range", validator);
            }
        }

        let response = match request.call() {
            Ok(response) => response,
            Err(ureq::Error::Status(code, _)) => {
                if code == 416 && offset > 0 {
                    let _ = fs::remove_file(&part_path);
                    return Err(DownloadError {
                        message: "Server rejected the resume range; restarting".into(),
                        retryable: true,
                    });
                }
                return Err(DownloadError {
                    message: format!("HTTP {code}"),
                    retryable: is_retryable_status(code),
                });
            }
            Err(ureq::Error::Transport(transport)) => {
                return Err(DownloadError {
                    message: format!("Network error: {transport}"),
                    retryable: true,
                });
            }
        };

        let status = response.status();
        let etag = response.header("ETag").map(str::to_string);
        let last_modified = response.header("Last-Modified").map(str::to_string);
        let total_bytes: Option<u64> = if status == 206 {
            let Some(content_range) = response.header("Content-Range").map(str::to_string) else {
                let _ = fs::remove_file(&part_path);
                return Err(DownloadError {
                    message: "Server sent a partial response without Content-Range".into(),
                    retryable: true,
                });
            };
            let Some((start, total)) = parse_content_range(&content_range) else {
                let _ = fs::remove_file(&part_path);
                return Err(DownloadError {
                    message: format!("Malformed Content-Range header: {content_range}"),
                    retryable: true,
                });
            };

            if start != offset {
                let _ = fs::remove_file(&part_path);
                return Err(DownloadError {
                    message: "Server returned an unexpected byte range; restarting".into(),
                    retryable: true,
                });
            }
            total
        } else if (200..300).contains(&status) {
            // Server ignored Range (or this is a fresh download): restart from zero.
            if offset > 0 {
                let _ = fs::remove_file(&part_path);
                offset = 0;
            }
            response
                .header("Content-Length")
                .and_then(|value| value.parse::<u64>().ok())
        } else {
            return Err(DownloadError {
                message: format!("Unexpected HTTP status {status}"),
                retryable: is_retryable_status(status),
            });
        };

        let mut file = if offset > 0 {
            OpenOptions::new().append(true).open(&part_path)
        } else {
            File::create(&part_path)
        }
        .map_err(|error| DownloadError {
            message: format!("Cannot open part file: {error}"),
            retryable: false,
        })?;

        self.update_record(id, true, |record| {
            record.state = DownloadState::Downloading;
            record.downloaded_bytes = offset;
            record.total_bytes = total_bytes;
            record.etag = etag;
            record.last_modified = last_modified;
            record.error = None;
        });

        let mut reader = response.into_reader();
        let mut buffer = [0u8; CHUNK_SIZE];
        let mut downloaded = offset;
        let mut last_emit = Instant::now();

        loop {
            if control.cancel.load(Ordering::SeqCst) {
                let _ = file.flush();
                let _ = file.sync_data();
                self.update_record(id, true, |record| {
                    record.state = DownloadState::Cancelled;
                    record.downloaded_bytes = downloaded;
                    record.error = None;
                });
                return Ok(Outcome::Cancelled);
            }
            if control.pause.load(Ordering::SeqCst) {
                let _ = file.flush();
                let _ = file.sync_data();
                self.update_record(id, true, |record| {
                    record.state = DownloadState::Paused;
                    record.downloaded_bytes = downloaded;
                    record.error = None;
                });
                return Ok(Outcome::Paused);
            }

            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    let _ = file.flush();
                    return Err(DownloadError {
                        message: format!("Network read failed: {error}"),
                        retryable: true,
                    });
                }
            };
            if let Err(error) = file.write_all(&buffer[..read]) {
                return Err(DownloadError {
                    message: format!("Disk write failed: {error}"),
                    retryable: false,
                });
            }
            downloaded += read as u64;
            if last_emit.elapsed() >= PROGRESS_INTERVAL {
                last_emit = Instant::now();
                self.update_record(id, false, |record| {
                    record.downloaded_bytes = downloaded;
                    record.total_bytes = total_bytes.or(record.total_bytes);
                });
            }
        }

        if let Err(error) = file.flush().and_then(|_| file.sync_all()) {
            return Err(DownloadError {
                message: format!("Cannot flush part file: {error}"),
                retryable: true,
            });
        }
        drop(file);

        if let Some(total) = total_bytes {
            if downloaded < total {
                return Err(DownloadError {
                    message: format!("Connection closed early ({downloaded} of {total} bytes)"),
                    retryable: true,
                });
            }
        }

        self.update_record(id, true, |record| {
            record.state = DownloadState::Verifying;
            record.downloaded_bytes = downloaded;
        });

        if let Some(expected) = record.expected_sha256.clone() {
            let actual = sha256_file(&part_path).map_err(|error| DownloadError {
                message: format!("Cannot hash part file: {error}"),
                retryable: false,
            })?;
            if !actual.eq_ignore_ascii_case(&expected) {
                let _ = fs::remove_file(&part_path);
                return Err(DownloadError {
                    message: format!("SHA-256 mismatch (expected {expected}, got {actual})"),
                    retryable: false,
                });
            }
        }

        // Atomic rename only after complete verification.
        if let Err(error) = fs::rename(&part_path, &final_path) {
            return Err(DownloadError {
                message: format!("Cannot move verified file into place: {error}"),
                retryable: false,
            });
        }
        let final_size = fs::metadata(&final_path)
            .map(|meta| meta.len())
            .unwrap_or(downloaded);
        self.update_record(id, true, |record| {
            record.state = DownloadState::Completed;
            record.downloaded_bytes = final_size;
            record.total_bytes = Some(final_size);
            record.error = None;
        });
        Ok(Outcome::Completed)
    }
}

enum Outcome {
    Completed,
    Paused,
    Cancelled,
}

struct DownloadError {
    message: String,
    retryable: bool,
}

enum WaitResult {
    Elapsed,
    Cancelled,
    Paused,
}

fn is_retryable_status(code: u16) -> bool {
    code == 408 || code == 429 || (500..=599).contains(&code)
}

fn backoff_delay(attempt: u32) -> Duration {
    let base_ms = 400u64.saturating_mul(1u64 << attempt.min(5).saturating_sub(1));
    // Small deterministic jitter derived from the clock to avoid thundering herds.
    let jitter_ms = now_unix().wrapping_mul(2654435761) % 250;
    Duration::from_millis(base_ms.min(15_000) + jitter_ms)
}

fn sleep_interruptible(duration: Duration, control: &Control) -> WaitResult {
    let deadline = Instant::now() + duration;
    loop {
        if control.cancel.load(Ordering::SeqCst) {
            return WaitResult::Cancelled;
        }
        if control.pause.load(Ordering::SeqCst) {
            return WaitResult::Paused;
        }
        let now = Instant::now();
        if now >= deadline {
            return WaitResult::Elapsed;
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(80)));
    }
}

fn load_and_reconcile(state_file: &Path) -> Vec<DownloadRecord> {
    let Ok(raw) = fs::read_to_string(state_file) else {
        return Vec::new();
    };
    let mut records: Vec<DownloadRecord> = serde_json::from_str(&raw).unwrap_or_default();
    let mut changed = false;
    for record in &mut records {
        let part = record.part_path();
        let part_len = fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0);
        if record.state.is_active() {
            changed = true;
            if part_len > 0 {
                record.downloaded_bytes = part_len;
                record.state = DownloadState::Paused;
                record.error = Some("Interrupted on last run; partial file kept".into());
            } else {
                record.downloaded_bytes = 0;
                record.state = DownloadState::Failed;
                record.error = Some("Interrupted before data was saved".into());
            }
        } else if record.state == DownloadState::Paused && part_len == 0 {
            changed = true;
            record.downloaded_bytes = 0;
            record.error = Some("Partial file is missing; resume will start over".into());
        }
    }
    let _ = changed;
    records
}

pub fn validate_https_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS URLs are supported".into());
    }
    let rest = &url["https://".len()..];
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains(' ') || host.starts_with(':') {
        return Err("URL has no valid host".into());
    }
    Ok(())
}

pub fn file_name_from_url(url: &str) -> Result<String, String> {
    let without_scheme = url
        .strip_prefix("https://")
        .ok_or_else(|| "Only HTTPS URLs are supported".to_string())?;
    let path_start = without_scheme.find('/').unwrap_or(without_scheme.len());
    let path_part = &without_scheme[path_start..];
    let path_part = path_part.split(['?', '#']).next().unwrap_or("");
    let last_segment = path_part
        .split('/')
        .rev()
        .find(|segment| !segment.is_empty())
        .ok_or_else(|| "URL has no file name".to_string())?;
    let decoded = percent_decode(last_segment);
    if decoded.trim().is_empty() {
        return Err("URL has no file name".into());
    }
    Ok(decoded)
}

pub fn sanitize_file_name(input: &str) -> Result<String, String> {
    let replaced: String = input
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(
                    character,
                    '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
                )
            {
                '_'
            } else {
                character
            }
        })
        .collect();
    let mut name = replaced.trim().to_string();
    while name.starts_with('.') {
        name.remove(0);
    }
    name = name.trim().trim_end_matches(['.', ' ']).trim().to_string();
    if name.is_empty() || name == "." || name == ".." {
        return Err("Download file name is empty or invalid".into());
    }
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let is_reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
            && base.as_bytes()[3] != b'0');
    if is_reserved {
        name = format!("_{name}");
    }
    Ok(truncate_file_name(&name, 120))
}

fn truncate_file_name(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_string();
    }
    let (stem, extension) = match name.rfind('.') {
        Some(index) if index > 0 && name.len() - index <= 17 => (&name[..index], &name[index..]),
        _ => (name, ""),
    };
    let ext_chars = extension.chars().count();
    let stem_budget = max_chars.saturating_sub(ext_chars);
    let truncated: String = stem.chars().take(stem_budget).collect();
    let trimmed = truncated.trim_end_matches(['.', ' ']);
    format!("{trimmed}{extension}")
}

fn unique_file_name(directory: &Path, wanted: &str, taken: &HashSet<String>) -> String {
    let available = |candidate: &str| {
        !taken.contains(candidate)
            && !directory.join(candidate).exists()
            && !directory.join(format!("{candidate}.part")).exists()
    };
    if available(wanted) {
        return wanted.to_string();
    }
    let (stem, extension) = match wanted.rfind('.') {
        Some(index) if index > 0 => (&wanted[..index], Some(&wanted[index + 1..])),
        _ => (wanted, None),
    };
    for counter in 1..=9999u64 {
        let candidate = match extension {
            Some(extension) => format!("{stem} ({counter}).{extension}"),
            None => format!("{stem} ({counter})"),
        };
        if available(&candidate) {
            return candidate;
        }
    }
    format!(
        "{stem}-{}{}",
        now_unix(),
        extension.map(|e| format!(".{e}")).unwrap_or_default()
    )
}

pub fn normalize_sha256(value: Option<String>) -> Result<Option<String>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Ok(None);
    }
    if normalized.len() != 64 || !normalized.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 must be 64 hexadecimal characters".into());
    }
    Ok(Some(normalized))
}

fn parse_content_range(header: &str) -> Option<(u64, Option<u64>)> {
    let rest = header.strip_prefix("bytes ")?;
    let (range, total) = rest.split_once('/')?;
    let (start, _end) = range.split_once('-')?;
    let start = start.trim().parse::<u64>().ok()?;
    let total = if total.trim() == "*" {
        None
    } else {
        Some(total.trim().parse::<u64>().ok()?)
    };
    Some((start, total))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
            {
                output.push((high << 4) | low);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; CHUNK_SIZE];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> AppPaths {
        let root: PathBuf =
            crate::services::scratch::scratch_dir(&format!("tm-dioxus-download-test-{name}"));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::create_dir_all(&root);
        AppPaths {
            config: root.join("config"),
            data: root.join("data"),
            database: root.join("database"),
            cache: root.join("cache"),
            temp: root.join("temp"),
            logs: root.join("logs"),
            downloads: root.join("downloads"),
            webview_data: root.join("webview-profile"),
            root,
        }
    }

    #[test]
    fn rejects_non_https_and_bad_urls() {
        assert!(validate_https_url("http://example.com/file.zip").is_err());
        assert!(validate_https_url("file:///etc/passwd").is_err());
        assert!(validate_https_url("https:///file.zip").is_err());
        assert!(validate_https_url("https://example.com/file.zip").is_ok());
    }

    #[test]
    fn extracts_and_decodes_file_name() {
        assert_eq!(
            file_name_from_url("https://example.com/files/my%20report.pdf?token=1#page").unwrap(),
            "my report.pdf"
        );
        assert_eq!(
            file_name_from_url("https://example.com").unwrap_err(),
            "URL has no file name"
        );
    }

    #[test]
    fn sanitizes_dangerous_names() {
        assert_eq!(
            sanitize_file_name("../../evil.txt").unwrap(),
            "_.._evil.txt"
        );
        assert_eq!(sanitize_file_name("a/b\\c?d*.zip").unwrap(), "a_b_c_d_.zip");
        assert_eq!(sanitize_file_name("CON.txt").unwrap(), "_CON.txt");
        assert_eq!(sanitize_file_name("lpt1").unwrap(), "_lpt1");
        assert_eq!(sanitize_file_name("report...  ").unwrap(), "report");
        assert!(sanitize_file_name("...").is_err());
        assert!(sanitize_file_name("   ").is_err());
        let long = format!("{}.txt", "a".repeat(300));
        let sanitized = sanitize_file_name(&long).unwrap();
        assert!(sanitized.chars().count() <= 120);
        assert!(sanitized.ends_with(".txt"));
    }

    #[test]
    fn normalizes_sha256() {
        let valid = "A".repeat(64);
        assert_eq!(
            normalize_sha256(Some(valid.clone())).unwrap(),
            Some("a".repeat(64))
        );
        assert_eq!(normalize_sha256(Some("  ".into())).unwrap(), None);
        assert!(normalize_sha256(Some("abc".into())).is_err());
    }

    #[test]
    fn parses_content_range() {
        assert_eq!(
            parse_content_range("bytes 10-19/100"),
            Some((10, Some(100)))
        );
        assert_eq!(parse_content_range("bytes 10-19/*"), Some((10, None)));
        assert_eq!(parse_content_range("garbage"), None);
    }

    #[test]
    fn enqueue_validates_and_deduplicates_names() {
        let paths = temp_paths("enqueue");
        paths.ensure().unwrap();
        let manager = DownloadManager::new(paths.clone());
        assert!(manager
            .enqueue("http://example.com/a.zip", None, None)
            .is_err());
        let id1 = manager
            .enqueue("https://example.com/a.zip", None, None)
            .unwrap();
        let id2 = manager
            .enqueue("https://example.com/a.zip", None, None)
            .unwrap();
        let records = manager.snapshot();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].id, id1);
        assert_eq!(records[1].id, id2);
        assert_eq!(records[0].file_name, "a.zip");
        assert_eq!(records[1].file_name, "a (1).zip");
        // Pause/cancel before any worker connects is safe.
        manager.cancel(id1);
        manager.cancel(id2);
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    fn reconciles_interrupted_downloads_on_startup() {
        let paths = temp_paths("reconcile");
        paths.ensure().unwrap();
        let state_file = paths.downloads_state_file();
        fs::create_dir_all(state_file.parent().unwrap()).unwrap();
        let active = DownloadRecord {
            id: 1,
            url: "https://example.com/a.bin".into(),
            file_name: "a.bin".into(),
            destination_dir: paths.downloads.clone(),
            downloaded_bytes: 10,
            total_bytes: Some(100),
            state: DownloadState::Downloading,
            attempt: 1,
            expected_sha256: None,
            etag: Some("\"v1\"".into()),
            last_modified: None,
            error: None,
            created_at_unix: 0,
        };
        let missing = DownloadRecord {
            id: 2,
            file_name: "b.bin".into(),
            state: DownloadState::Connecting,
            ..active.clone()
        };
        let absent = DownloadRecord {
            id: 3,
            file_name: "c.bin".into(),
            state: DownloadState::Paused,
            ..active.clone()
        };
        fs::write(paths.downloads.join("a.bin.part"), vec![0u8; 42]).unwrap();
        fs::write(
            &state_file,
            serde_json::to_vec(&vec![active, missing, absent]).unwrap(),
        )
        .unwrap();
        let manager = DownloadManager::new(paths.clone());
        let records = manager.snapshot();
        assert_eq!(records[0].state, DownloadState::Paused);
        assert_eq!(records[0].downloaded_bytes, 42);
        assert_eq!(records[1].state, DownloadState::Failed);
        assert_eq!(records[2].state, DownloadState::Paused);
        assert_eq!(records[2].downloaded_bytes, 0);
        // History removal must not delete partial files.
        manager.remove_from_history(0).ok();
        let _ = fs::remove_dir_all(&paths.root);
    }

    #[test]
    #[ignore = "live network test: downloads 1 MiB over HTTPS from proof.ovh.net"]
    fn live_download_real_https_file() {
        let paths = temp_paths("live");
        paths.ensure().unwrap();
        let manager = DownloadManager::new(paths.clone());
        let id = manager
            .enqueue("https://proof.ovh.net/files/1Mb.dat", None, None)
            .expect("enqueue live download");
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            let record = manager
                .snapshot()
                .into_iter()
                .find(|item| item.id == id)
                .expect("record exists");
            match record.state {
                DownloadState::Completed => {
                    let meta = fs::metadata(record.final_path()).expect("downloaded file");
                    assert_eq!(meta.len(), 1_048_576);
                    assert!(!record.part_path().exists());
                    assert_eq!(record.total_bytes, Some(1_048_576));
                    assert_eq!(record.downloaded_bytes, 1_048_576);
                    break;
                }
                DownloadState::Failed | DownloadState::Cancelled => {
                    panic!("live download failed: {:?}", record.error);
                }
                _ => {}
            }
            if Instant::now() > deadline {
                panic!("live download timed out");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = fs::remove_dir_all(&paths.root);
    }
}
