//! yt-dlp batch download subsystem (no GPUI dependency).
//!
//! Supports single or multi-URL batch queues, configurable worker concurrency (1..=10),
//! live progress parsing, cooperative cancellation, retry, and persistent JSON history.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const DEFAULT_YTDLP_RELEASE_URL: &str = if cfg!(target_os = "windows") {
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
} else {
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"
};

pub const DEFAULT_FFMPEG_ZIP_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";

pub const BTBN_FFMPEG_GPL_ZIP_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FfmpegSource {
    #[default]
    GyanEssentials,
    BtbNGpl,
}

impl FfmpegSource {
    pub const ALL: [FfmpegSource; 2] = [FfmpegSource::GyanEssentials, FfmpegSource::BtbNGpl];

    pub const fn label(self) -> &'static str {
        match self {
            FfmpegSource::GyanEssentials => "gyan.dev Essentials",
            FfmpegSource::BtbNGpl => "BtbN GPL (fonts)",
        }
    }

    pub const fn download_url(self) -> &'static str {
        match self {
            FfmpegSource::GyanEssentials => DEFAULT_FFMPEG_ZIP_URL,
            FfmpegSource::BtbNGpl => BTBN_FFMPEG_GPL_ZIP_URL,
        }
    }
}

pub const MIN_THREADS: usize = 1;
pub const MAX_THREADS: usize = 10;
const DEFAULT_THREADS: usize = 3;
const MAX_HISTORY_ITEMS: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YtDlpFormat {
    #[default]
    Best,
    BestAuto,
    BestVideo,
    AudioMp3,
    Video1080p,
    Video720p,
}

impl YtDlpFormat {
    pub const ALL: [YtDlpFormat; 6] = [
        YtDlpFormat::Best,
        YtDlpFormat::BestAuto,
        YtDlpFormat::BestVideo,
        YtDlpFormat::AudioMp3,
        YtDlpFormat::Video1080p,
        YtDlpFormat::Video720p,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            YtDlpFormat::Best => "Best (V+A)",
            YtDlpFormat::BestAuto => "Best Auto",
            YtDlpFormat::BestVideo => "Best Video",
            YtDlpFormat::AudioMp3 => "MP3",
            YtDlpFormat::Video1080p => "1080p",
            YtDlpFormat::Video720p => "720p",
        }
    }

    pub fn args(self) -> &'static [&'static str] {
        match self {
            YtDlpFormat::Best => &["-f", "bv*+ba/b", "--merge-output-format", "mp4"],
            YtDlpFormat::BestAuto => &["-f", "b"],
            YtDlpFormat::BestVideo => &["-f", "bv*"],
            YtDlpFormat::AudioMp3 => &["-x", "--audio-format", "mp3", "--audio-quality", "0"],
            YtDlpFormat::Video1080p => &[
                "-f",
                "bv*[height<=1080]+ba/b[height<=1080]/b",
                "--merge-output-format",
                "mp4",
            ],
            YtDlpFormat::Video720p => &[
                "-f",
                "bv*[height<=720]+ba/b[height<=720]/b",
                "--merge-output-format",
                "mp4",
            ],
        }
    }

    pub const fn requires_ffmpeg(self) -> bool {
        matches!(
            self,
            YtDlpFormat::Best
                | YtDlpFormat::AudioMp3
                | YtDlpFormat::Video1080p
                | YtDlpFormat::Video720p
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedFormat {
    pub format_id: String,
    pub ext: String,
    pub resolution: String,
    pub has_video: bool,
    pub has_audio: bool,
    pub filesize_bytes: Option<u64>,
}

impl FetchedFormat {
    pub fn display_label(&self) -> String {
        let kind = match (self.has_video, self.has_audio) {
            (true, true) => "V+A",
            (true, false) => "Video",
            (false, true) => "Audio",
            (false, false) => "Other",
        };
        let size = self
            .filesize_bytes
            .map(|b| format!(" · {:.1} MB", b as f64 / (1024.0 * 1024.0)))
            .unwrap_or_default();
        format!(
            "{} ({} · {} · {}{})",
            self.format_id, self.resolution, self.ext, kind, size
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running {
        progress_pct: f32,
        speed: String,
        eta: String,
    },
    Completed,
    Failed {
        error: String,
    },
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct YtDlpJob {
    pub id: u64,
    pub url: String,
    pub format: YtDlpFormat,
    #[serde(default)]
    pub custom_format_id: Option<String>,
    pub output_dir: PathBuf,
    pub status: JobStatus,
    pub title: Option<String>,
    #[serde(default)]
    pub output_file: Option<PathBuf>,
    pub created_at_unix: u64,
    pub finished_at_unix: Option<u64>,
    #[serde(skip)]
    cancel_flag: Arc<AtomicBool>,
}

impl YtDlpJob {
    fn is_terminal(&self) -> bool {
        matches!(
            self.status,
            JobStatus::Completed | JobStatus::Failed { .. } | JobStatus::Cancelled
        )
    }

    fn is_running(&self) -> bool {
        matches!(self.status, JobStatus::Running { .. })
    }
}

#[derive(Clone, Debug, Default)]
pub struct YtDlpSnapshot {
    pub binary_path: Option<PathBuf>,
    pub ffmpeg_path: Option<PathBuf>,
    pub ffmpeg_version: Option<String>,
    pub ffprobe_path: Option<PathBuf>,
    pub ffprobe_version: Option<String>,
    pub ffmpeg_source: FfmpegSource,
    pub configured_binary_path: Option<PathBuf>,
    pub default_binary_path: PathBuf,
    pub version: Option<String>,
    pub update_status: Option<String>,
    pub update_progress_pct: Option<f32>,
    pub update_busy: bool,
    pub ffmpeg_status: Option<String>,
    pub ffmpeg_progress_pct: Option<f32>,
    pub ffmpeg_busy: bool,
    pub output_dir: PathBuf,
    pub options: DownloadOptions,
    pub max_threads: usize,
    pub format: YtDlpFormat,
    pub selected_format_id: Option<String>,
    pub probed_url: Option<String>,
    pub probed_formats: Vec<FetchedFormat>,
    pub probing_formats: bool,
    pub probe_error: Option<String>,
    pub jobs: Vec<YtDlpJob>,
    pub history: Vec<YtDlpJob>,
    pub queued_count: usize,
    pub running_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
}

const DEFAULT_FILE_PATTERN: &str = "%(title).120s [%(id)s].%(ext)s";
pub const OUTPUT_ENCODINGS: [&str; 3] = ["utf-8", "utf-8-sig", "cp1252"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadOptions {
    pub file_pattern: String,
    pub restrict_filenames: bool,
    pub overwrite_existing: bool,
    pub encoding: String,
    pub auto_load_formats: bool,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            file_pattern: DEFAULT_FILE_PATTERN.to_string(),
            restrict_filenames: false,
            overwrite_existing: true,
            encoding: "utf-8".to_string(),
            auto_load_formats: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct YtDlpConfig {
    custom_binary_path: Option<PathBuf>,
    #[serde(default)]
    custom_output_dir: Option<PathBuf>,
    #[serde(default)]
    ffmpeg_source: FfmpegSource,
    #[serde(default)]
    options: DownloadOptions,
    #[serde(default)]
    last_format: YtDlpFormat,
    #[serde(default = "default_threads")]
    last_max_threads: usize,
}

const fn default_threads() -> usize {
    DEFAULT_THREADS
}

#[derive(Debug)]
struct Inner {
    next_id: u64,
    binary_path: Option<PathBuf>,
    ffmpeg_path: Option<PathBuf>,
    ffmpeg_version: Option<String>,
    ffprobe_path: Option<PathBuf>,
    ffprobe_version: Option<String>,
    ffmpeg_source: FfmpegSource,
    configured_binary_path: Option<PathBuf>,
    default_binary_path: PathBuf,
    config_path: Option<PathBuf>,
    app_data_dir: Option<PathBuf>,
    version: Option<String>,
    update_status: Option<String>,
    update_progress_pct: Option<f32>,
    update_busy: bool,
    ffmpeg_status: Option<String>,
    ffmpeg_progress_pct: Option<f32>,
    ffmpeg_busy: bool,
    output_dir: PathBuf,
    options: DownloadOptions,
    history_path: Option<PathBuf>,
    max_threads: usize,
    format: YtDlpFormat,
    selected_format_id: Option<String>,
    probed_url: Option<String>,
    probed_formats: Vec<FetchedFormat>,
    probing_formats: bool,
    probe_error: Option<String>,
    jobs: Vec<YtDlpJob>,
    history: Vec<YtDlpJob>,
}

/// Thread-safe batch manager for `yt-dlp` downloads.
#[derive(Clone)]
pub struct YtDlpManager {
    inner: Arc<Mutex<Inner>>,
}

impl YtDlpManager {
    pub fn new(output_dir: PathBuf, app_data_dir: Option<PathBuf>) -> Self {
        let history_path = app_data_dir.as_ref().map(|d| d.join("ytdlp-history.json"));
        let config_path = app_data_dir.as_ref().map(|d| d.join("ytdlp-config.json"));
        let default_binary_path = default_ytdlp_path(app_data_dir.as_deref());
        let loaded_cfg = config_path.as_deref().and_then(load_config);
        let configured_binary_path = loaded_cfg
            .as_ref()
            .and_then(|c| c.custom_binary_path.clone());
        let output_dir = loaded_cfg
            .as_ref()
            .and_then(|c| c.custom_output_dir.clone())
            .unwrap_or(output_dir);
        let ffmpeg_source = loaded_cfg.as_ref().map(|c| c.ffmpeg_source).unwrap_or_default();
        let options = loaded_cfg
            .as_ref()
            .map(|c| c.options.clone())
            .unwrap_or_default();
        let format = loaded_cfg.as_ref().map(|c| c.last_format).unwrap_or_default();
        let max_threads = loaded_cfg
            .as_ref()
            .map(|c| c.last_max_threads.clamp(MIN_THREADS, MAX_THREADS))
            .unwrap_or(DEFAULT_THREADS);
        let history = history_path
            .as_deref()
            .map(load_history)
            .unwrap_or_default();
        let next_id = history.iter().map(|j| j.id).max().unwrap_or(0) + 1;

        let manager = Self {
            inner: Arc::new(Mutex::new(Inner {
                next_id,
                binary_path: None,
                ffmpeg_path: None,
                ffmpeg_version: None,
                ffprobe_path: None,
                ffprobe_version: None,
                ffmpeg_source,
                configured_binary_path,
                default_binary_path,
                config_path,
                app_data_dir,
                version: None,
                update_status: None,
                update_progress_pct: None,
                update_busy: false,
                ffmpeg_status: None,
                ffmpeg_progress_pct: None,
                ffmpeg_busy: false,
                output_dir,
                options,
                history_path,
                max_threads,
                format,
                selected_format_id: None,
                probed_url: None,
                probed_formats: Vec::new(),
                probing_formats: false,
                probe_error: None,
                jobs: Vec::new(),
                history,
            })),
        };
        let bg = manager.clone();
        thread::spawn(move || {
            bg.refresh_binary();
        });
        manager
    }

    pub fn refresh_binary(&self) {
        let (custom, data_dir) = {
            let Ok(guard) = self.inner.lock() else {
                return;
            };
            (
                guard.configured_binary_path.clone(),
                guard.app_data_dir.clone(),
            )
        };
        let (binary_path, version) = resolve_ytdlp_binary(custom.as_deref(), data_dir.as_deref());
        let (ffmpeg_path, ffprobe_path) =
            resolve_ffmpeg_binaries(custom.as_deref(), data_dir.as_deref());
        let ffmpeg_version = ffmpeg_path.as_deref().and_then(read_tool_version);
        let ffprobe_version = ffprobe_path.as_deref().and_then(read_tool_version);
        if let Ok(mut guard) = self.inner.lock() {
            guard.binary_path = binary_path;
            guard.ffmpeg_path = ffmpeg_path;
            guard.ffmpeg_version = ffmpeg_version;
            guard.ffprobe_path = ffprobe_path;
            guard.ffprobe_version = ffprobe_version;
            guard.version = version;
        }
    }

    /// Downloads official Windows `ffmpeg.exe` + `ffprobe.exe` into the same `tools/` folder
    /// as `yt-dlp.exe` with live percentage progress.
    pub fn trigger_ffmpeg_download(&self) {
        let (tools_dir, custom, data_dir, source) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if guard.ffmpeg_busy {
                return;
            }
            let target_dir = guard
                .configured_binary_path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
                .or_else(|| guard.default_binary_path.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| PathBuf::from("tools"));
            let source = guard.ffmpeg_source;
            guard.ffmpeg_busy = true;
            guard.ffmpeg_progress_pct = Some(0.0);
            guard.ffmpeg_status = Some(format!(
                "Downloading {} — 0.0% ({})...",
                source.label(),
                target_dir.display()
            ));
            (
                target_dir,
                guard.configured_binary_path.clone(),
                guard.app_data_dir.clone(),
                source,
            )
        };
        let manager = self.clone();
        thread::spawn(move || {
            let progress_mgr = manager.clone();
            let result =
                download_ffmpeg_and_probe(&tools_dir, source.download_url(), |pct, done, total| {
                    if let Ok(mut guard) = progress_mgr.inner.lock() {
                        guard.ffmpeg_progress_pct = pct;
                        guard.ffmpeg_status = Some(match (pct, total) {
                            (Some(p), Some(t)) => format!(
                                "Downloading {} — {p:.1}% ({:.1} / {:.1} MB)",
                                source.label(),
                                done as f64 / (1024.0 * 1024.0),
                                t as f64 / (1024.0 * 1024.0)
                            ),
                            _ => format!(
                                "Downloading {} — {:.1} MB...",
                                source.label(),
                                done as f64 / (1024.0 * 1024.0)
                            ),
                        });
                    }
                });
            let (new_ffmpeg, new_ffprobe) =
                resolve_ffmpeg_binaries(custom.as_deref(), data_dir.as_deref());
            let new_ffmpeg_ver = new_ffmpeg.as_deref().and_then(read_tool_version);
            let new_ffprobe_ver = new_ffprobe.as_deref().and_then(read_tool_version);
            let status_msg = match result {
                Ok(()) => format!("Installed ffmpeg & ffprobe to {}", tools_dir.display()),
                Err(err) => format!("ffmpeg download failed: {err}"),
            };
            if let Ok(mut guard) = manager.inner.lock() {
                guard.ffmpeg_path = new_ffmpeg;
                guard.ffmpeg_version = new_ffmpeg_ver;
                guard.ffprobe_path = new_ffprobe;
                guard.ffprobe_version = new_ffprobe_ver;
                guard.ffmpeg_status = Some(status_msg);
                guard.ffmpeg_progress_pct = None;
                guard.ffmpeg_busy = false;
            }
        });
    }

    pub fn set_selected_format_id(&self, format_id: Option<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.selected_format_id = format_id;
        }
    }

    /// Probes real available formats via `yt-dlp -J --no-playlist <url>` when a single URL is entered.
    pub fn probe_single_url_formats(&self, url: &str) {
        let bin = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if guard.probed_url.as_deref() == Some(url)
                && (guard.probing_formats || !guard.probed_formats.is_empty())
            {
                return;
            }
            let Some(bin) = guard.binary_path.clone() else {
                return;
            };
            guard.probed_url = Some(url.to_string());
            guard.probed_formats.clear();
            guard.selected_format_id = None;
            guard.probe_error = None;
            guard.probing_formats = true;
            bin
        };
        let url_owned = url.to_string();
        let manager = self.clone();
        thread::spawn(move || {
            let result = fetch_formats_for_url(&bin, &url_owned);
            if let Ok(mut guard) = manager.inner.lock() {
                if guard.probed_url.as_deref() != Some(url_owned.as_str()) {
                    return;
                }
                guard.probing_formats = false;
                match result {
                    Ok(list) => guard.probed_formats = list,
                    Err(err) => guard.probe_error = Some(err),
                }
            }
        });
    }

    pub fn clear_probed_formats(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.probed_url = None;
            guard.probed_formats.clear();
            guard.selected_format_id = None;
            guard.probe_error = None;
            guard.probing_formats = false;
        }
    }

    /// Saves a custom `yt-dlp.exe` location (or `None` to reset to the default app tools path)
    /// and immediately re-detects the binary and version.
    pub fn set_binary_path(&self, custom: Option<PathBuf>) {
        let (config_path, data_dir, cfg) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.configured_binary_path = custom.clone();
            (
                guard.config_path.clone(),
                guard.app_data_dir.clone(),
                Self::snapshot_config(&guard),
            )
        };
        if let Some(path) = config_path {
            let _ = save_config(&path, &cfg);
        }
        let (binary_path, version) = resolve_ytdlp_binary(custom.as_deref(), data_dir.as_deref());
        if let Ok(mut guard) = self.inner.lock() {
            guard.binary_path = binary_path;
            guard.version = version;
        }
    }

    pub fn set_ffmpeg_source(&self, source: FfmpegSource) {
        let (config_path, cfg) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.ffmpeg_source = source;
            (guard.config_path.clone(), Self::snapshot_config(&guard))
        };
        if let Some(path) = config_path {
            let _ = save_config(&path, &cfg);
        }
    }

    /// Downloads the official `yt-dlp.exe` from GitHub Releases into the default app `tools/`
    /// folder if missing, or runs `yt-dlp --update` if already installed.
    pub fn trigger_self_update(&self) {
        let (existing_bin, default_dest, custom, data_dir) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if guard.update_busy {
                return;
            }
            guard.update_busy = true;
            let download_dest = guard
                .configured_binary_path
                .clone()
                .unwrap_or_else(|| guard.default_binary_path.clone());
            if guard.binary_path.is_some() {
                guard.update_progress_pct = None;
                guard.update_status = Some("Checking / updating yt-dlp...".to_string());
            } else {
                guard.update_progress_pct = Some(0.0);
                guard.update_status = Some(format!(
                    "Downloading yt-dlp from GitHub Releases — 0.0% ({})...",
                    download_dest.display()
                ));
            }
            (
                guard.binary_path.clone(),
                download_dest,
                guard.configured_binary_path.clone(),
                guard.app_data_dir.clone(),
            )
        };
        let manager = self.clone();
        thread::spawn(move || {
            let status_msg = match existing_bin {
                Some(bin) => {
                    let mut cmd = Command::new(&bin);
                    #[cfg(target_os = "windows")]
                    {
                        use std::os::windows::process::CommandExt;
                        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                        cmd.creation_flags(CREATE_NO_WINDOW);
                    }
                    match cmd.arg("--update").output() {
                        Ok(out) => {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            stdout
                                .lines()
                                .chain(stderr.lines())
                                .map(str::trim)
                                .rfind(|l| !l.is_empty())
                                .unwrap_or("Update check finished")
                                .to_string()
                        }
                        Err(err) => format!("Update failed: {err}"),
                    }
                }
                None => {
                    let progress_mgr = manager.clone();
                    let dest_for_msg = default_dest.clone();
                    match download_official_ytdlp(&default_dest, |pct, done, total| {
                        if let Ok(mut guard) = progress_mgr.inner.lock() {
                            guard.update_progress_pct = pct;
                            guard.update_status = Some(match (pct, total) {
                                (Some(p), Some(t)) => format!(
                                    "Downloading yt-dlp.exe — {p:.1}% ({:.1} / {:.1} MB)",
                                    done as f64 / (1024.0 * 1024.0),
                                    t as f64 / (1024.0 * 1024.0)
                                ),
                                _ => format!(
                                    "Downloading yt-dlp.exe — {:.1} MB...",
                                    done as f64 / (1024.0 * 1024.0)
                                ),
                            });
                        }
                    }) {
                        Ok(bytes) => format!(
                            "Downloaded yt-dlp ({:.1} MB) to {}",
                            bytes as f64 / (1024.0 * 1024.0),
                            dest_for_msg.display()
                        ),
                        Err(err) => format!("Download failed: {err}"),
                    }
                }
            };

            let (new_bin, new_ver) = resolve_ytdlp_binary(custom.as_deref(), data_dir.as_deref());
            if let Ok(mut guard) = manager.inner.lock() {
                guard.binary_path = new_bin;
                guard.version = new_ver;
                guard.update_status = Some(status_msg);
                guard.update_progress_pct = None;
                guard.update_busy = false;
            }
        });
    }

    fn snapshot_config(guard: &Inner) -> YtDlpConfig {
        YtDlpConfig {
            custom_binary_path: guard.configured_binary_path.clone(),
            custom_output_dir: Some(guard.output_dir.clone()),
            ffmpeg_source: guard.ffmpeg_source,
            options: guard.options.clone(),
            last_format: guard.format,
            last_max_threads: guard.max_threads,
        }
    }

    pub fn set_max_threads(&self, threads: usize) {
        let clamped = threads.clamp(MIN_THREADS, MAX_THREADS);
        let (config_path, cfg) = if let Ok(mut guard) = self.inner.lock() {
            guard.max_threads = clamped;
            (guard.config_path.clone(), Some(Self::snapshot_config(&guard)))
        } else {
            (None, None)
        };
        if let (Some(path), Some(cfg)) = (config_path, cfg) {
            let _ = save_config(&path, &cfg);
        }
        self.pump_queue();
    }

    pub fn set_format(&self, format: YtDlpFormat) {
        let (config_path, cfg) = if let Ok(mut guard) = self.inner.lock() {
            guard.format = format;
            (guard.config_path.clone(), Some(Self::snapshot_config(&guard)))
        } else {
            (None, None)
        };
        if let (Some(path), Some(cfg)) = (config_path, cfg) {
            let _ = save_config(&path, &cfg);
        }
    }

    pub fn set_output_dir(&self, dir: PathBuf) {
        let (config_path, cfg) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            guard.output_dir = dir.clone();
            (guard.config_path.clone(), Self::snapshot_config(&guard))
        };
        if let Some(path) = config_path {
            let _ = save_config(&path, &cfg);
        }
    }

    pub fn update_options<F>(&self, mutate: F)
    where
        F: FnOnce(&mut DownloadOptions),
    {
        let (config_path, cfg) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            mutate(&mut guard.options);
            if guard.options.file_pattern.trim().is_empty() {
                guard.options.file_pattern = DEFAULT_FILE_PATTERN.to_string();
            }
            (guard.config_path.clone(), Self::snapshot_config(&guard))
        };
        if let Some(path) = config_path {
            let _ = save_config(&path, &cfg);
        }
    }

    /// Parses one or more HTTP(S) URLs, appends them to the queue, and starts workers.
    pub fn enqueue_batch(&self, raw_input: &str) -> Result<usize, String> {
        let urls = parse_urls(raw_input);
        if urls.is_empty() {
            return Err("No valid http:// or https:// URLs found.".to_string());
        }
        let added = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| "yt-dlp manager lock poisoned".to_string())?;
            if guard.binary_path.is_none() {
                return Err(format!(
                    "yt-dlp.exe not found. Download it to {} or click 'Change...' to select a file.",
                    guard.default_binary_path.display()
                ));
            }
            let format = guard.format;
            let custom_format_id = if urls.len() == 1 {
                guard.selected_format_id.clone()
            } else {
                None
            };
            let output_dir = guard.output_dir.clone();
            let now = now_unix();
            for url in &urls {
                let id = guard.next_id;
                guard.next_id += 1;
                guard.jobs.push(YtDlpJob {
                    id,
                    url: url.clone(),
                    format,
                    custom_format_id: custom_format_id.clone(),
                    output_dir: output_dir.clone(),
                    status: JobStatus::Queued,
                    title: None,
                    output_file: None,
                    created_at_unix: now,
                    finished_at_unix: None,
                    cancel_flag: Arc::new(AtomicBool::new(false)),
                });
            }
            urls.len()
        };
        self.pump_queue();
        Ok(added)
    }

    pub fn cancel_job(&self, id: u64) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(job) = guard.jobs.iter_mut().find(|j| j.id == id) {
                job.cancel_flag.store(true, Ordering::SeqCst);
                if matches!(job.status, JobStatus::Queued) {
                    job.status = JobStatus::Cancelled;
                    job.finished_at_unix = Some(now_unix());
                }
            }
        }
    }

    pub fn cancel_all(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            let now = now_unix();
            for job in &mut guard.jobs {
                if !job.is_terminal() {
                    job.cancel_flag.store(true, Ordering::SeqCst);
                    if matches!(job.status, JobStatus::Queued) {
                        job.status = JobStatus::Cancelled;
                        job.finished_at_unix = Some(now);
                    }
                }
            }
        }
    }

    pub fn retry_failed(&self) -> usize {
        let count = if let Ok(mut guard) = self.inner.lock() {
            let mut retried = 0;
            for job in &mut guard.jobs {
                if matches!(job.status, JobStatus::Failed { .. } | JobStatus::Cancelled) {
                    job.status = JobStatus::Queued;
                    job.finished_at_unix = None;
                    job.cancel_flag = Arc::new(AtomicBool::new(false));
                    retried += 1;
                }
            }
            retried
        } else {
            0
        };
        if count > 0 {
            self.pump_queue();
        }
        count
    }

    pub fn clear_finished(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.jobs.retain(|j| !j.is_terminal());
        }
    }

    pub fn clear_history(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.history.clear();
            if let Some(path) = &guard.history_path {
                let _ = save_history(path, &guard.history);
            }
        }
    }

    pub fn snapshot(&self) -> YtDlpSnapshot {
        let Ok(guard) = self.inner.lock() else {
            return YtDlpSnapshot::default();
        };
        let queued_count = guard
            .jobs
            .iter()
            .filter(|j| matches!(j.status, JobStatus::Queued))
            .count();
        let running_count = guard.jobs.iter().filter(|j| j.is_running()).count();
        let completed_count = guard
            .jobs
            .iter()
            .filter(|j| matches!(j.status, JobStatus::Completed))
            .count();
        let failed_count = guard
            .jobs
            .iter()
            .filter(|j| matches!(j.status, JobStatus::Failed { .. }))
            .count();
        YtDlpSnapshot {
            binary_path: guard.binary_path.clone(),
            ffmpeg_path: guard.ffmpeg_path.clone(),
            ffmpeg_version: guard.ffmpeg_version.clone(),
            ffprobe_path: guard.ffprobe_path.clone(),
            ffprobe_version: guard.ffprobe_version.clone(),
            ffmpeg_source: guard.ffmpeg_source,
            configured_binary_path: guard.configured_binary_path.clone(),
            default_binary_path: guard.default_binary_path.clone(),
            version: guard.version.clone(),
            update_status: guard.update_status.clone(),
            update_progress_pct: guard.update_progress_pct,
            update_busy: guard.update_busy,
            ffmpeg_status: guard.ffmpeg_status.clone(),
            ffmpeg_progress_pct: guard.ffmpeg_progress_pct,
            ffmpeg_busy: guard.ffmpeg_busy,
            output_dir: guard.output_dir.clone(),
            options: guard.options.clone(),
            max_threads: guard.max_threads,
            format: guard.format,
            selected_format_id: guard.selected_format_id.clone(),
            probed_url: guard.probed_url.clone(),
            probed_formats: guard.probed_formats.clone(),
            probing_formats: guard.probing_formats,
            probe_error: guard.probe_error.clone(),
            jobs: guard.jobs.clone(),
            history: guard.history.clone(),
            queued_count,
            running_count,
            completed_count,
            failed_count,
        }
    }

    fn pump_queue(&self) {
        let to_spawn: Vec<(u64, PathBuf, Option<PathBuf>, DownloadOptions, YtDlpJob)> = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let Some(bin) = guard.binary_path.clone() else {
                return;
            };
            let ffmpeg = guard.ffmpeg_path.clone();
            let options = guard.options.clone();
            let running = guard.jobs.iter().filter(|j| j.is_running()).count();
            let slots = guard.max_threads.saturating_sub(running);
            let mut batch = Vec::new();
            for job in &mut guard.jobs {
                if batch.len() >= slots {
                    break;
                }
                if matches!(job.status, JobStatus::Queued) {
                    job.status = JobStatus::Running {
                        progress_pct: 0.0,
                        speed: String::new(),
                        eta: String::new(),
                    };
                    batch.push((
                        job.id,
                        bin.clone(),
                        ffmpeg.clone(),
                        options.clone(),
                        job.clone(),
                    ));
                }
            }
            batch
        };

        for (id, bin, ffmpeg, options, job) in to_spawn {
            let manager = self.clone();
            thread::spawn(move || {
                run_ytdlp_job(manager, id, bin, ffmpeg, options, job);
            });
        }
    }

    fn update_progress(&self, id: u64, pct: f32, speed: String, eta: String) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(job) = guard.jobs.iter_mut().find(|j| j.id == id) {
                if job.is_running() {
                    job.status = JobStatus::Running {
                        progress_pct: pct.clamp(0.0, 100.0),
                        speed,
                        eta,
                    };
                }
            }
        }
    }

    fn update_title(&self, id: u64, title: String) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(job) = guard.jobs.iter_mut().find(|j| j.id == id) {
                job.title = Some(title);
            }
        }
    }

    fn update_output_file(&self, id: u64, file_path: PathBuf) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(job) = guard.jobs.iter_mut().find(|j| j.id == id) {
                job.output_file = Some(file_path);
            }
        }
    }

    fn finish_job(&self, id: u64, status: JobStatus) {
        {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let finished_copy = if let Some(job) = guard.jobs.iter_mut().find(|j| j.id == id) {
                job.status = status;
                job.finished_at_unix = Some(now_unix());
                Some(job.clone())
            } else {
                None
            };
            if let Some(done) = finished_copy {
                guard.history.insert(0, done);
                if guard.history.len() > MAX_HISTORY_ITEMS {
                    guard.history.truncate(MAX_HISTORY_ITEMS);
                }
                if let Some(path) = &guard.history_path {
                    let _ = save_history(path, &guard.history);
                }
            }
        }
        self.pump_queue();
    }
}

fn run_ytdlp_job(
    manager: YtDlpManager,
    id: u64,
    bin: PathBuf,
    ffmpeg_path: Option<PathBuf>,
    options: DownloadOptions,
    job: YtDlpJob,
) {
    if let Err(err) = std::fs::create_dir_all(&job.output_dir) {
        manager.finish_job(
            id,
            JobStatus::Failed {
                error: format!("Cannot create output directory: {err}"),
            },
        );
        return;
    }

    let mut cmd = Command::new(&bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let pattern = if options.file_pattern.trim().is_empty() {
        DEFAULT_FILE_PATTERN
    } else {
        options.file_pattern.trim()
    };
    let output_template = job.output_dir.join(pattern).to_string_lossy().into_owned();

    if let Some(ffmpeg) = ffmpeg_path {
        cmd.arg("--ffmpeg-location").arg(ffmpeg);
    }
    if options.restrict_filenames {
        cmd.arg("--restrict-filenames");
    }
    if options.overwrite_existing {
        cmd.arg("--force-overwrites");
    } else {
        cmd.arg("--no-overwrites");
    }
    if !options.encoding.trim().is_empty() {
        cmd.args(["--encoding", options.encoding.trim()]);
    }
    if let Some(fmt_id) = &job.custom_format_id {
        cmd.args(["-f", fmt_id]);
    } else {
        cmd.args(job.format.args());
    }
    cmd.args([
        "--newline",
        "--no-warnings",
        "--progress",
        "--progress-template",
        "download:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s",
        "--print",
        "before_dl:TITLE:%(title)s",
        "--print",
        "after_move:FILE:%(filepath)s",
        "-o",
        &output_template,
        &job.url,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(err) => {
            manager.finish_job(
                id,
                JobStatus::Failed {
                    error: format!("Failed to spawn yt-dlp: {err}"),
                },
            );
            return;
        }
    };

    let stderr_handle = child.stderr.take().map(|stderr| {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            let mut last = String::new();
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    last = trimmed.to_string();
                }
            }
            last
        })
    });

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if job.cancel_flag.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                manager.finish_job(id, JobStatus::Cancelled);
                return;
            }
            if let Some(title) = line.strip_prefix("TITLE:") {
                let t = title.trim();
                if !t.is_empty() {
                    manager.update_title(id, t.to_string());
                }
            } else if let Some(fp) = line.strip_prefix("FILE:") {
                let p = fp.trim();
                if !p.is_empty() {
                    manager.update_output_file(id, PathBuf::from(p));
                }
            } else if let Some((pct, speed, eta)) = parse_progress_line(&line) {
                manager.update_progress(id, pct, speed, eta);
            }
        }
    }

    if job.cancel_flag.load(Ordering::SeqCst) {
        let _ = child.kill();
        let _ = child.wait();
        manager.finish_job(id, JobStatus::Cancelled);
        return;
    }

    let status = child.wait();
    let last_stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    match status {
        Ok(exit) if exit.success() => manager.finish_job(id, JobStatus::Completed),
        Ok(exit) => manager.finish_job(
            id,
            JobStatus::Failed {
                error: if last_stderr.is_empty() {
                    format!("yt-dlp exited with code {}", exit.code().unwrap_or(-1))
                } else {
                    last_stderr
                },
            },
        ),
        Err(err) => manager.finish_job(
            id,
            JobStatus::Failed {
                error: format!("Failed waiting for yt-dlp: {err}"),
            },
        ),
    }
}

/// Parses one or many HTTP(S) URLs separated by whitespace, commas, or semicolons.
pub fn parse_urls(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for token in raw.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            continue;
        }
        if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
            && seen.insert(trimmed.to_string())
        {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Parses `--progress-template "download:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"`.
pub fn parse_progress_line(line: &str) -> Option<(f32, String, String)> {
    let body = line.trim().strip_prefix("download:")?;
    let mut parts = body.splitn(3, '|');
    let pct_str = parts.next()?.trim().trim_end_matches('%').trim();
    let pct: f32 = pct_str.parse().ok()?;
    let speed = parts.next().unwrap_or("").trim().to_string();
    let eta = parts.next().unwrap_or("").trim().to_string();
    Some((pct.clamp(0.0, 100.0), speed, eta))
}

pub fn default_ytdlp_path(app_data_dir: Option<&Path>) -> PathBuf {
    let exe_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    match app_data_dir {
        Some(dir) => dir.join("tools").join(exe_name),
        None => PathBuf::from("tools").join(exe_name),
    }
}

pub fn resolve_ytdlp_binary(
    configured: Option<&Path>,
    app_data_dir: Option<&Path>,
) -> (Option<PathBuf>, Option<String>) {
    let exe_name = if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(custom) = configured {
        candidates.push(custom.to_path_buf());
    }
    candidates.push(default_ytdlp_path(app_data_dir));
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            candidates.push(exe_dir.join("tools").join(exe_name));
        }
    }

    for candidate in candidates {
        let mut cmd = Command::new(&candidate);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        if let Ok(output) = cmd.arg("--version").output() {
            if output.status.success() {
                let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return (Some(candidate), (!ver.is_empty()).then_some(ver));
            }
        }
    }
    (None, None)
}

/// Streams the official yt-dlp binary from GitHub Releases into `dest` via a `.part` temp file,
/// reporting live percentage progress when `Content-Length` is provided.
pub fn download_official_ytdlp<F>(dest: &Path, mut on_progress: F) -> Result<u64, String>
where
    F: FnMut(Option<f32>, u64, Option<u64>),
{
    use std::io::{Read, Write};

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("Cannot create tools directory: {err}"))?;
    }
    let response = ureq::get(DEFAULT_YTDLP_RELEASE_URL)
        .call()
        .map_err(|err| format!("HTTP request failed: {err}"))?;
    let total_bytes: Option<u64> = response
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0);
    let part_path = dest.with_extension("part");
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&part_path)
        .map_err(|err| format!("Cannot create temp file: {err}"))?;

    let mut buf = [0u8; 65536];
    let mut written: u64 = 0;
    let mut last_reported_pct: i32 = -1;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|err| format!("Failed downloading yt-dlp: {err}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|err| format!("Failed writing yt-dlp: {err}"))?;
        written += n as u64;
        let pct =
            total_bytes.map(|total| ((written as f64 / total as f64) * 100.0).min(100.0) as f32);
        let pct_bucket = pct.map(|p| p as i32).unwrap_or(-2);
        if pct_bucket != last_reported_pct || written == total_bytes.unwrap_or(0) {
            last_reported_pct = pct_bucket;
            on_progress(pct, written, total_bytes);
        }
    }
    drop(file);
    if written < 1024 * 100 {
        let _ = std::fs::remove_file(&part_path);
        return Err("Downloaded file is unexpectedly small; aborted.".to_string());
    }
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&part_path, dest)
        .map_err(|err| format!("Cannot finalize yt-dlp binary: {err}"))?;
    Ok(written)
}

/// Opens a downloaded media file (or folder) with the OS default application.
pub fn open_with_os(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd")
            .args(["/C", "start", "", &path.display().to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

/// Reveals a file inside Windows Explorer (or opens its parent folder if missing).
pub fn reveal_in_folder(file_path: Option<&Path>, fallback_dir: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if let Some(fp) = file_path.filter(|p| p.exists()) {
            let normalized = fp.display().to_string().replace('/', "\\");
            // Windows explorer.exe expects `/select,"C:\path with spaces\file"` verbatim.
            let _ = Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{normalized}\""))
                .spawn();
            return;
        }
        let dir = file_path
            .and_then(Path::parent)
            .filter(|d| d.exists())
            .unwrap_or(fallback_dir);
        let normalized = dir.display().to_string().replace('/', "\\");
        let _ = Command::new("explorer.exe").arg(normalized).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let target = file_path.and_then(Path::parent).unwrap_or(fallback_dir);
        open_with_os(target);
    }
}

/// Reads the first line of `<tool> -version` (e.g. `ffmpeg version 7.1-essentials_build...`).
pub fn read_tool_version(bin: &Path) -> Option<String> {
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.arg("-version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_string)
}

/// Locates `ffmpeg` and `ffprobe` in the custom `yt-dlp` folder, `<app_data_dir>/tools/`,
/// or `<exe_dir>/tools/`.
pub fn resolve_ffmpeg_binaries(
    configured_ytdlp: Option<&Path>,
    app_data_dir: Option<&Path>,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let (ffmpeg_name, ffprobe_name) = if cfg!(target_os = "windows") {
        ("ffmpeg.exe", "ffprobe.exe")
    } else {
        ("ffmpeg", "ffprobe")
    };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = configured_ytdlp.and_then(Path::parent) {
        dirs.push(dir.to_path_buf());
    }
    if let Some(dir) = app_data_dir {
        dirs.push(dir.join("tools"));
    }
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(exe_dir) = current_exe.parent() {
            dirs.push(exe_dir.join("tools"));
        }
    }
    let ffmpeg = dirs
        .iter()
        .map(|d| d.join(ffmpeg_name))
        .find(|p| p.is_file());
    let ffprobe = dirs
        .iter()
        .map(|d| d.join(ffprobe_name))
        .find(|p| p.is_file());
    (ffmpeg, ffprobe)
}

#[cfg(target_os = "windows")]
pub fn download_ffmpeg_and_probe<F>(
    tools_dir: &Path,
    download_url: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(Option<f32>, u64, Option<u64>),
{
    use std::io::{Read, Write};
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    std::fs::create_dir_all(tools_dir)
        .map_err(|err| format!("Cannot create tools directory: {err}"))?;
    let part_path = tools_dir.join("ffmpeg-download.zip.part");
    let zip_path = tools_dir.join("ffmpeg-download.zip");
    let extract_dir = tools_dir.join("_ffmpeg_extract_tmp");

    let _ = std::fs::remove_file(&part_path);
    let _ = std::fs::remove_file(&zip_path);
    let _ = std::fs::remove_dir_all(&extract_dir);

    let response = ureq::get(download_url)
        .call()
        .map_err(|err| format!("HTTP request failed: {err}"))?;
    let total_bytes: Option<u64> = response
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0);
    let mut reader = response.into_reader();
    let mut file =
        std::fs::File::create(&part_path).map_err(|err| format!("Cannot create temp zip: {err}"))?;
    let mut buf = [0u8; 65536];
    let mut written: u64 = 0;
    let mut last_pct: i32 = -1;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|err| format!("Failed downloading ffmpeg: {err}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|err| format!("Failed writing ffmpeg zip: {err}"))?;
        written += n as u64;
        let pct =
            total_bytes.map(|total| ((written as f64 / total as f64) * 100.0).min(100.0) as f32);
        let bucket = pct.map(|p| p as i32).unwrap_or(-2);
        if bucket != last_pct || written == total_bytes.unwrap_or(0) {
            last_pct = bucket;
            on_progress(pct, written, total_bytes);
        }
    }
    drop(file);

    // PowerShell Expand-Archive strictly requires a `.zip` extension (rejects `.part`).
    std::fs::rename(&part_path, &zip_path)
        .map_err(|err| format!("Failed finalizing temp zip: {err}"))?;

    // PowerShell Expand-Archive can fail on Windows when Microsoft.PowerShell.Archive
    // cannot autoload. Use Windows' built-in tar.exe (libarchive handles .zip natively).
    std::fs::create_dir_all(&extract_dir)
        .map_err(|err| format!("Cannot create extract directory: {err}"))?;
    let output = Command::new("tar")
        .args(["-xf"])
        .arg(&zip_path)
        .args(["-C"])
        .arg(&extract_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| format!("Failed to launch tar.exe: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let _ = std::fs::remove_file(&zip_path);
        let _ = std::fs::remove_dir_all(&extract_dir);
        return Err(if stderr.is_empty() {
            "Failed to extract ffmpeg archive.".to_string()
        } else {
            format!("Failed to extract ffmpeg archive: {stderr}")
        });
    }

    let mut found_ffmpeg = false;
    let mut found_ffprobe = false;
    let mut stack = vec![extract_dir.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.eq_ignore_ascii_case("ffmpeg.exe") {
                let dst = tools_dir.join("ffmpeg.exe");
                let _ = std::fs::remove_file(&dst);
                std::fs::rename(&path, &dst)
                    .or_else(|_| std::fs::copy(&path, &dst).map(|_| ()))
                    .map_err(|err| format!("Failed placing ffmpeg.exe: {err}"))?;
                found_ffmpeg = true;
            } else if name.eq_ignore_ascii_case("ffprobe.exe") {
                let dst = tools_dir.join("ffprobe.exe");
                let _ = std::fs::remove_file(&dst);
                std::fs::rename(&path, &dst)
                    .or_else(|_| std::fs::copy(&path, &dst).map(|_| ()))
                    .map_err(|err| format!("Failed placing ffprobe.exe: {err}"))?;
                found_ffprobe = true;
            }
        }
    }

    let _ = std::fs::remove_file(&zip_path);
    let _ = std::fs::remove_dir_all(&extract_dir);
    if !found_ffmpeg || !found_ffprobe {
        return Err("Archive did not contain both ffmpeg.exe and ffprobe.exe.".to_string());
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn download_ffmpeg_and_probe<F>(
    _tools_dir: &Path,
    _download_url: &str,
    _on_progress: F,
) -> Result<(), String>
where
    F: FnMut(Option<f32>, u64, Option<u64>),
{
    Err("Automatic ffmpeg download is currently implemented for Windows only.".to_string())
}

/// Parses `yt-dlp -J` JSON output into a compact, readable list of real formats.
pub fn parse_formats_json(json_str: &str) -> Result<Vec<FetchedFormat>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_str).map_err(|err| format!("Invalid format JSON: {err}"))?;
    let Some(arr) = value.get("formats").and_then(|v| v.as_array()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(format_id) = item.get("format_id").and_then(|v| v.as_str()) else {
            continue;
        };
        let ext = item
            .get("ext")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        if ext == "mhtml" {
            continue;
        }
        let vcodec = item
            .get("vcodec")
            .and_then(|v| v.as_str())
            .unwrap_or("none");
        let acodec = item
            .get("acodec")
            .and_then(|v| v.as_str())
            .unwrap_or("none");
        let has_video = vcodec != "none";
        let has_audio = acodec != "none";
        let resolution = item
            .get("resolution")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| {
                let h = item.get("height").and_then(|v| v.as_u64())?;
                Some(format!("{h}p"))
            })
            .unwrap_or_else(|| {
                if has_audio && !has_video {
                    "audio".to_string()
                } else {
                    "—".to_string()
                }
            });
        let filesize_bytes = item
            .get("filesize")
            .or_else(|| item.get("filesize_approx"))
            .and_then(|v| v.as_u64());
        out.push(FetchedFormat {
            format_id: format_id.to_string(),
            ext,
            resolution,
            has_video,
            has_audio,
            filesize_bytes,
        });
    }
    Ok(out)
}

fn fetch_formats_for_url(bin: &Path, url: &str) -> Result<Vec<FetchedFormat>, String> {
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd
        .args(["-J", "--no-playlist", "--no-warnings", url])
        .output()
        .map_err(|err| format!("Failed to probe formats: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "yt-dlp failed to fetch formats.".to_string()
        } else {
            stderr
        });
    }
    parse_formats_json(&String::from_utf8_lossy(&output.stdout))
}

fn load_config(path: &Path) -> Option<YtDlpConfig> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

fn save_config(path: &Path, cfg: &YtDlpConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let data = serde_json::to_vec_pretty(cfg).map_err(|err| err.to_string())?;
    std::fs::write(path, data).map_err(|err| err.to_string())
}

fn load_history(path: &Path) -> Vec<YtDlpJob> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_history(path: &Path, history: &[YtDlpJob]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let data = serde_json::to_vec_pretty(history).map_err(|err| err.to_string())?;
    std::fs::write(path, data).map_err(|err| err.to_string())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_urls_handles_batch_and_deduplicates() {
        let raw = "https://youtube.com/watch?v=1, https://youtu.be/abc\n\
                   not-a-url ftp://example.com/a\n\
                   https://youtube.com/watch?v=1; http://example.com/v";
        let urls = parse_urls(raw);
        assert_eq!(
            urls,
            vec![
                "https://youtube.com/watch?v=1",
                "https://youtu.be/abc",
                "http://example.com/v",
            ]
        );
    }

    #[test]
    fn parse_progress_line_extracts_percent_speed_eta() {
        let parsed = parse_progress_line("download: 42.3%|  3.2MiB/s|00:12").expect("parse");
        assert!((parsed.0 - 42.3).abs() < 0.01);
        assert_eq!(parsed.1, "3.2MiB/s");
        assert_eq!(parsed.2, "00:12");
        assert!(parse_progress_line("random log line").is_none());
    }

    #[test]
    fn thread_limit_clamps_to_one_through_ten() {
        let mgr = YtDlpManager::new(PathBuf::from("."), None);
        mgr.set_max_threads(0);
        assert_eq!(mgr.snapshot().max_threads, MIN_THREADS);
        mgr.set_max_threads(99);
        assert_eq!(mgr.snapshot().max_threads, MAX_THREADS);
        mgr.set_max_threads(6);
        assert_eq!(mgr.snapshot().max_threads, 6);
    }

    #[test]
    fn default_ytdlp_path_uses_app_tools_folder() {
        let dir = Path::new("app-data");
        let resolved = default_ytdlp_path(Some(dir));
        assert!(resolved.starts_with(dir.join("tools")));
        let name = resolved.file_name().unwrap().to_string_lossy();
        assert!(name == "yt-dlp.exe" || name == "yt-dlp");
    }

    #[test]
    fn parse_formats_json_extracts_real_streams_and_skips_mhtml() {
        let sample = r#"{
            "formats": [
                {"format_id": "sb0", "ext": "mhtml", "vcodec": "none", "acodec": "none"},
                {"format_id": "18", "ext": "mp4", "resolution": "640x360", "vcodec": "avc1", "acodec": "mp4a", "filesize": 1048576},
                {"format_id": "137", "ext": "mp4", "height": 1080, "vcodec": "avc1", "acodec": "none"},
                {"format_id": "251", "ext": "webm", "vcodec": "none", "acodec": "opus"}
            ]
        }"#;
        let parsed = parse_formats_json(sample).expect("parse formats");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].format_id, "18");
        assert!(parsed[0].has_video && parsed[0].has_audio);
        assert_eq!(parsed[1].resolution, "1080p");
        assert!(parsed[1].has_video && !parsed[1].has_audio);
        assert!(!parsed[2].has_video && parsed[2].has_audio);
    }

    #[test]
    fn format_args_include_best_auto_and_best_video() {
        assert_eq!(YtDlpFormat::BestAuto.args(), &["-f", "b"]);
        assert_eq!(YtDlpFormat::BestVideo.args(), &["-f", "bv*"]);
        assert!(!YtDlpFormat::BestAuto.requires_ffmpeg());
        assert!(!YtDlpFormat::BestVideo.requires_ffmpeg());
        assert!(YtDlpFormat::Best.requires_ffmpeg());
    }

    #[test]
    fn ffmpeg_source_defaults_and_exposes_btbn_url() {
        assert_eq!(FfmpegSource::default(), FfmpegSource::GyanEssentials);
        assert!(FfmpegSource::BtbNGpl
            .download_url()
            .contains("BtbN/FFmpeg-Builds"));
        let cfg: YtDlpConfig = serde_json::from_str("{}").expect("deserialize default");
        assert_eq!(cfg.ffmpeg_source, FfmpegSource::GyanEssentials);
    }
}
