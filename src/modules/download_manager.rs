//! Fast multi-connection HTTP/HTTPS/FTP and BitTorrent/Magnet download manager.
//!
//! Architecture (same pattern as Motrix & YouTube/yt-dlp module):
//! - Uses `aria2c` (open-source multi-protocol engine) when installed or pointed to
//!   in settings for up to 16 parallel connections, auto-resume, `.torrent`, and
//!   `magnet:?` links. Never bundles third-party binaries in git.
//! - Falls back cleanly to native Rust HTTP streaming (`ureq`) for direct HTTP/HTTPS
//!   URLs when `aria2c` is not installed.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadKind {
    Http,
    Magnet,
    Torrent,
}

impl DownloadKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Http => "HTTP",
            Self::Magnet => "MAGNET",
            Self::Torrent => "TORRENT",
        }
    }

    pub fn is_torrent(self) -> bool {
        matches!(self, Self::Magnet | Self::Torrent)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadEngine {
    Aria2c,
    NativeHttp,
}

impl DownloadEngine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aria2c => "aria2c",
            Self::NativeHttp => "Native HTTP",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DmItemStatus {
    Queued,
    Running,
    Completed,
    Error,
    Canceled,
}

impl DmItemStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Chờ",
            Self::Running => "Đang tải",
            Self::Completed => "Hoàn tất",
            Self::Error => "Lỗi",
            Self::Canceled => "Đã dừng",
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::Queued)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmFilter {
    All,
    Active,
    Completed,
    Error,
    Torrent,
}

impl DmFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Tất cả",
            Self::Active => "Đang tải",
            Self::Completed => "Hoàn tất",
            Self::Error => "Lỗi",
            Self::Torrent => "Torrent / Magnet",
        }
    }

    pub fn matches(self, item: &DownloadItem) -> bool {
        match self {
            Self::All => true,
            Self::Active => item.status.is_running(),
            Self::Completed => item.status == DmItemStatus::Completed,
            Self::Error => matches!(item.status, DmItemStatus::Error | DmItemStatus::Canceled),
            Self::Torrent => item.kind.is_torrent(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadManagerConfig {
    pub aria2c_path: String,
    pub download_dir: String,
    pub connections_per_server: u8,
    pub seed_ratio: String,
    pub auto_use_aria2c: bool,
}

impl Default for DownloadManagerConfig {
    fn default() -> Self {
        let dl = directories::UserDirs::new()
            .and_then(|u| u.download_dir().map(|p| p.display().to_string()))
            .unwrap_or_default();
        Self {
            aria2c_path: String::new(),
            download_dir: dl,
            connections_per_server: 16,
            seed_ratio: "0.0".to_string(),
            auto_use_aria2c: true,
        }
    }
}

impl DownloadManagerConfig {
    pub fn load(data_dir: Option<&Path>) -> Self {
        let Some(dir) = data_dir else {
            return Self::default();
        };
        let path = dir.join("download-manager-config.json");
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut cfg: Self = serde_json::from_str(&raw).unwrap_or_default();
        cfg.connections_per_server = cfg.connections_per_server.clamp(1, 16);
        if cfg.download_dir.trim().is_empty() {
            cfg.download_dir = Self::default().download_dir;
        }
        cfg
    }

    pub fn save(&self, data_dir: Option<&Path>) -> Result<(), String> {
        let Some(dir) = data_dir else {
            return Err("Không tìm thấy thư mục cấu hình app.".into());
        };
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("download-manager-config.json");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub source: String,
    pub kind: DownloadKind,
    pub title: String,
    pub save_dir: String,
    pub engine: DownloadEngine,
    pub status: DmItemStatus,
    pub progress_pct: f32,
    pub speed_text: String,
    pub size_text: String,
    pub eta_text: String,
    pub error: Option<String>,
    pub pid: Option<u32>,
    pub log_path: Option<String>,
    pub created_at: String,
}

pub fn load_items(data_dir: Option<&Path>) -> Vec<DownloadItem> {
    let Some(dir) = data_dir else {
        return Vec::new();
    };
    let path = dir.join("download-manager-items.json");
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut items: Vec<DownloadItem> = serde_json::from_str(&raw).unwrap_or_default();
    // Mark previously running items as canceled on fresh startup (no stale spinner).
    for item in &mut items {
        if item.status == DmItemStatus::Running {
            item.status = DmItemStatus::Canceled;
            item.pid = None;
            item.speed_text.clear();
            item.eta_text.clear();
        }
    }
    items
}

pub fn save_items(data_dir: Option<&Path>, items: &[DownloadItem]) {
    let Some(dir) = data_dir else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("download-manager-items.json");
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(path, json);
    }
}

/// Validates and classifies a download source (URL, magnet link, or local `.torrent` file).
pub fn classify_source(raw: &str) -> Result<DownloadKind, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("Hãy nhập URL, magnet link hoặc đường dẫn file .torrent.".into());
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("magnet:?") {
        return Ok(DownloadKind::Magnet);
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("sftp://")
    {
        return Ok(DownloadKind::Http);
    }
    if lower.ends_with(".torrent") {
        let p = Path::new(s);
        if p.is_file() {
            return Ok(DownloadKind::Torrent);
        }
        return Err(format!("Không tìm thấy file .torrent: {s}"));
    }
    Err("Nguồn tải không hợp lệ. Hỗ trợ: http(s)://, ftp://, magnet:?, hoặc file .torrent.".into())
}

/// Minimal percent-decoder for magnet `dn=` and URL filenames.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(s) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(s, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn extract_display_title(source: &str, kind: DownloadKind) -> String {
    let s = source.trim();
    match kind {
        DownloadKind::Magnet => {
            if let Some(q) = s.split_once('?').map(|x| x.1) {
                for part in q.split('&') {
                    if let Some(val) = part.strip_prefix("dn=") {
                        let decoded = percent_decode(val).trim().to_string();
                        if !decoded.is_empty() {
                            return decoded;
                        }
                    }
                }
            }
            "Magnet Torrent".to_string()
        }
        DownloadKind::Torrent => Path::new(s)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Torrent File".to_string()),
        DownloadKind::Http => {
            let no_frag = s.split('#').next().unwrap_or(s);
            let no_query = no_frag.split('?').next().unwrap_or(no_frag);
            let last = no_query.rsplit('/').next().unwrap_or("").trim();
            let decoded = percent_decode(last);
            if decoded.is_empty() {
                "download.bin".to_string()
            } else {
                decoded
            }
        }
    }
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

/// Locates `aria2c.exe` from custom config, `PATH`, or common Windows package manager dirs.
pub fn detect_aria2c(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new("where.exe")
            .arg("aria2c.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                if let Some(first) = txt.lines().map(str::trim).find(|l| !l.is_empty()) {
                    let p = PathBuf::from(first);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }

        let mut candidates = Vec::new();
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let pkgs = PathBuf::from(&local).join("Microsoft").join("WinGet").join("Packages");
            if let Ok(entries) = std::fs::read_dir(pkgs) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                    if name.starts_with("aria2.aria2") {
                        candidates.push(e.path().join("aria2c.exe"));
                        if let Ok(subs) = std::fs::read_dir(e.path()) {
                            for s in subs.flatten() {
                                if s.path().is_dir() {
                                    candidates.push(s.path().join("aria2c.exe"));
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            candidates.push(
                PathBuf::from(&profile)
                    .join("scoop")
                    .join("shims")
                    .join("aria2c.exe"),
            );
        }
        candidates.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin\aria2c.exe"));
        for p in candidates {
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn aria2c_version(path: &Path) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new(path)
            .arg("--version")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let txt = String::from_utf8_lossy(&out.stdout);
        let first = txt.lines().next()?.trim();
        Some(first.replace("aria2 version ", "v"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        None
    }
}

pub fn install_aria2c_via_winget() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("winget.exe")
            .args([
                "install",
                "--id",
                "aria2.aria2",
                "-e",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Không chạy được winget: {e}"))?;
        if out.status.success() {
            Ok("Đã cài đặt aria2c thành công!".into())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            let brief = err
                .lines()
                .chain(stdout.lines())
                .map(str::trim)
                .rfind(|l| !l.is_empty())
                .unwrap_or("winget trả về lỗi.");
            Err(format!("Cài aria2c lỗi: {brief}"))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Chỉ hỗ trợ cài winget trên Windows.".into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TorrentFileEntry {
    pub index: usize,
    pub path: String,
    pub size_text: String,
}

#[derive(Clone, Debug)]
pub struct TorrentPreview {
    pub source: String,
    pub title: String,
    pub total_size: String,
    pub info_hash: String,
    pub files: Vec<TorrentFileEntry>,
    pub save_dir: String,
}

/// Parses the output of `aria2c --show-files <file.torrent>`.
pub fn parse_aria2c_show_files(raw: &str, source: &str, default_save_dir: &str) -> TorrentPreview {
    let mut title = extract_display_title(source, DownloadKind::Torrent);
    let mut total_size = String::new();
    let mut info_hash = String::new();
    let mut files = Vec::new();
    let mut current_idx: Option<usize> = None;
    let mut current_path: Option<String> = None;

    for line in raw.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("Name:") {
            let v = v.trim();
            if !v.is_empty() {
                title = v.to_string();
            }
        } else if let Some(v) = t.strip_prefix("Info Hash:") {
            info_hash = v.trim().to_string();
        } else if let Some(v) = t.strip_prefix("Total Length:") {
            total_size = v.trim().to_string();
        } else if t.starts_with('|') {
            let sz = t.trim_start_matches('|').trim();
            if let (Some(idx), Some(path)) = (current_idx.take(), current_path.take()) {
                files.push(TorrentFileEntry {
                    index: idx,
                    path,
                    size_text: sz.to_string(),
                });
            }
        } else if let Some((idx_str, rest)) = t.split_once('|') {
            if let Ok(idx) = idx_str.trim().parse::<usize>() {
                let p = rest.trim();
                if p != "path/length" && !p.is_empty() {
                    current_idx = Some(idx);
                    current_path = Some(p.to_string());
                }
            }
        }
    }
    if let (Some(idx), Some(path)) = (current_idx, current_path) {
        files.push(TorrentFileEntry {
            index: idx,
            path,
            size_text: String::new(),
        });
    }

    TorrentPreview {
        source: source.to_string(),
        title,
        total_size,
        info_hash,
        files,
        save_dir: default_save_dir.to_string(),
    }
}

/// Probes HTTP/HTTPS headers (`HEAD`) to show content type and size before downloading.
pub fn inspect_http_url(url: &str) -> Result<String, String> {
    let resp = ureq::head(url)
        .call()
        .map_err(|e| format!("Không kiểm tra được URL: {e}"))?;
    let title = extract_display_title(url, DownloadKind::Http);
    let ctype = resp
        .header("content-type")
        .unwrap_or("không rõ")
        .split(';')
        .next()
        .unwrap_or("không rõ")
        .trim();
    let len_txt = resp
        .header("content-length")
        .and_then(|s| s.parse::<u64>().ok())
        .map(|b| crate::modules::windows_care::format_bytes(b, false))
        .unwrap_or_else(|| "không rõ".to_string());
    Ok(format!("Tên: {title} · Loại: {ctype} · Dung lượng: {len_txt}"))
}

/// Runs `aria2c --show-files <torrent_path>` hidden to inspect metadata before downloading.
pub fn inspect_torrent_file(
    aria2_exe: &Path,
    torrent_path: &Path,
    default_save_dir: &str,
) -> Result<TorrentPreview, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new(aria2_exe)
            .args(["--show-files", &torrent_path.display().to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Không đọc được thông tin torrent: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let brief = err
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("File .torrent không hợp lệ.");
            return Err(format!("Không kiểm tra được .torrent: {brief}"));
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        Ok(parse_aria2c_show_files(
            &raw,
            &torrent_path.display().to_string(),
            default_save_dir,
        ))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (aria2_exe, torrent_path, default_save_dir);
        Err("Chỉ hỗ trợ trên Windows.".into())
    }
}

pub fn build_aria2c_args(source: &str, save_dir: &str, cfg: &DownloadManagerConfig) -> Vec<String> {
    let conn = cfg.connections_per_server.clamp(1, 16).to_string();
    let ratio = if cfg.seed_ratio.trim().is_empty() {
        "0.0".to_string()
    } else {
        cfg.seed_ratio.trim().to_string()
    };
    vec![
        "-d".to_string(),
        save_dir.to_string(),
        "-x".to_string(),
        conn.clone(),
        "-s".to_string(),
        conn,
        "-k".to_string(),
        "1M".to_string(),
        "-c".to_string(),
        "--file-allocation=none".to_string(),
        "--summary-interval=1".to_string(),
        "--seed-ratio".to_string(),
        ratio,
        "--console-log-level=notice".to_string(),
        source.to_string(),
    ]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aria2Progress {
    pub progress_pct: Option<f32>,
    pub size_text: Option<String>,
    pub speed_text: Option<String>,
    pub eta_text: Option<String>,
}

/// Parses a single `aria2c` progress line such as:
/// `[#1a2b3c 12MiB/100MiB(12%) CN:16 DL:8.5MiB ETA:10s]`
pub fn parse_aria2c_progress(line: &str) -> Option<Aria2Progress> {
    let trimmed = line.trim();
    if !trimmed.starts_with("[#") {
        return None;
    }
    let inner = trimmed.strip_prefix("[#")?.strip_suffix(']')?;
    let mut out = Aria2Progress::default();
    for tok in inner.split_whitespace() {
        if let Some(rest) = tok.strip_prefix("DL:") {
            out.speed_text = Some(rest.to_string());
        } else if let Some(rest) = tok.strip_prefix("ETA:") {
            out.eta_text = Some(rest.to_string());
        } else if tok.contains('/') && tok.contains('%') && tok.ends_with(')') {
            if let Some((sz, pct_part)) = tok.split_once('(') {
                out.size_text = Some(sz.to_string());
                if let Some(num) = pct_part.strip_suffix("%)") {
                    if let Ok(v) = num.parse::<f32>() {
                        out.progress_pct = Some(v.clamp(0.0, 100.0));
                    }
                }
            }
        }
    }
    if out.progress_pct.is_some() || out.speed_text.is_some() || out.size_text.is_some() {
        Some(out)
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub enum DmEvent {
    Started {
        id: String,
        pid: Option<u32>,
    },
    Progress {
        id: String,
        pct: f32,
        speed: String,
        size: String,
        eta: String,
    },
    Finished {
        id: String,
        ok: bool,
        error: Option<String>,
    },
}

/// Runs an `aria2c` download in a background thread and streams live progress via `tx`.
pub fn run_aria2c_download(
    id: String,
    aria2_exe: PathBuf,
    source: String,
    save_dir: String,
    cfg: DownloadManagerConfig,
    log_path: PathBuf,
    tx: Sender<DmEvent>,
) {
    use std::io::{BufRead, BufReader};
    let _ = std::fs::create_dir_all(&save_dir);
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let args = build_aria2c_args(&source, &save_dir, &cfg);
    let mut cmd = std::process::Command::new(&aria2_exe);
    cmd.args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: false,
                error: Some(format!("Không chạy được aria2c: {e}")),
            });
            return;
        }
    };

    let pid = child.id();
    let _ = tx.send(DmEvent::Started {
        id: id.clone(),
        pid: Some(pid),
    });

    let mut log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok();

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(f) = log_file.as_mut() {
                let _ = writeln!(f, "{line}");
            }
            if let Some(p) = parse_aria2c_progress(&line) {
                let _ = tx.send(DmEvent::Progress {
                    id: id.clone(),
                    pct: p.progress_pct.unwrap_or(0.0),
                    speed: p.speed_text.unwrap_or_default(),
                    size: p.size_text.unwrap_or_default(),
                    eta: p.eta_text.unwrap_or_default(),
                });
            }
        }
    }

    let status = child.wait();
    match status {
        Ok(st) if st.success() => {
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: true,
                error: None,
            });
        }
        Ok(st) => {
            let code = st.code().unwrap_or(-1);
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: false,
                error: Some(format!("aria2c dừng với mã lỗi {code}. Xem log để biết chi tiết.")),
            });
        }
        Err(e) => {
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: false,
                error: Some(e.to_string()),
            });
        }
    }
}

/// Fallback direct HTTP/HTTPS downloader using `ureq` when `aria2c` is not installed.
pub fn run_native_http_download(
    id: String,
    url: String,
    save_dir: String,
    title: String,
    tx: Sender<DmEvent>,
) {
    let _ = tx.send(DmEvent::Started {
        id: id.clone(),
        pid: None,
    });
    let dir = PathBuf::from(&save_dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        let _ = tx.send(DmEvent::Finished {
            id,
            ok: false,
            error: Some(format!("Không tạo được thư mục lưu: {e}")),
        });
        return;
    }
    let final_name = sanitize_filename(&title);
    let final_path = dir.join(&final_name);
    let part_path = dir.join(format!("{final_name}.part"));

    let resp = match ureq::get(&url).call() {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: false,
                error: Some(format!("Lỗi tải HTTP: {e}")),
            });
            return;
        }
    };
    let total = resp
        .header("content-length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file = match std::fs::File::create(&part_path) {
        Ok(f) => f,
        Err(e) => {
            let _ = tx.send(DmEvent::Finished {
                id,
                ok: false,
                error: Some(format!("Không tạo được file tạm: {e}")),
            });
            return;
        }
    };

    let mut buf = [0u8; 64 * 1024];
    let mut got: u64 = 0;
    let mut last_emit = std::time::Instant::now();
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Err(e) = file.write_all(&buf[..n]) {
                    let _ = tx.send(DmEvent::Finished {
                        id,
                        ok: false,
                        error: Some(format!("Lỗi ghi file: {e}")),
                    });
                    return;
                }
                got += n as u64;
                if last_emit.elapsed().as_millis() >= 250 {
                    last_emit = std::time::Instant::now();
                    let pct = if total > 0 {
                        (got as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
                    } else {
                        0.0
                    };
                    let size = if total > 0 {
                        format!(
                            "{}/{}",
                            crate::modules::windows_care::format_bytes(got, false),
                            crate::modules::windows_care::format_bytes(total, false)
                        )
                    } else {
                        crate::modules::windows_care::format_bytes(got, false)
                    };
                    let _ = tx.send(DmEvent::Progress {
                        id: id.clone(),
                        pct,
                        speed: String::new(),
                        size,
                        eta: String::new(),
                    });
                }
            }
            Err(e) => {
                let _ = tx.send(DmEvent::Finished {
                    id,
                    ok: false,
                    error: Some(format!("Mất kết nối khi tải: {e}")),
                });
                return;
            }
        }
    }
    drop(file);
    if let Err(e) = std::fs::rename(&part_path, &final_path) {
        let _ = tx.send(DmEvent::Finished {
            id,
            ok: false,
            error: Some(format!("Lỗi đổi tên file hoàn tất: {e}")),
        });
        return;
    }
    let _ = tx.send(DmEvent::Finished {
        id,
        ok: true,
        error: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_http_magnet_and_rejects_invalid() {
        assert_eq!(
            classify_source("https://example.com/file.zip").unwrap(),
            DownloadKind::Http
        );
        assert_eq!(
            classify_source("magnet:?xt=urn:btih:1234&dn=Ubuntu+ISO").unwrap(),
            DownloadKind::Magnet
        );
        assert!(classify_source("").is_err());
        assert!(classify_source("not-a-valid-url").is_err());
    }

    #[test]
    fn extracts_titles_for_http_and_magnet() {
        assert_eq!(
            extract_display_title("https://example.com/path/my%20file.iso?token=1", DownloadKind::Http),
            "my file.iso"
        );
        assert_eq!(
            extract_display_title("magnet:?xt=urn:btih:abc&dn=Ubuntu+24.04+Desktop", DownloadKind::Magnet),
            "Ubuntu 24.04 Desktop"
        );
    }

    #[test]
    fn parses_aria2c_progress_lines() {
        let line = "[#1a2b3c 12MiB/100MiB(12%) CN:16 DL:8.5MiB ETA:10s]";
        let p = parse_aria2c_progress(line).unwrap();
        assert_eq!(p.progress_pct, Some(12.0));
        assert_eq!(p.size_text.as_deref(), Some("12MiB/100MiB"));
        assert_eq!(p.speed_text.as_deref(), Some("8.5MiB"));
        assert_eq!(p.eta_text.as_deref(), Some("10s"));
        assert!(parse_aria2c_progress("01/01 12:00:00 [NOTICE] Downloading").is_none());
    }

    #[test]
    fn builds_aria2c_args_with_clamped_connections() {
        let cfg = DownloadManagerConfig {
            connections_per_server: 64,
            seed_ratio: "0.0".into(),
            ..Default::default()
        };
        let args = build_aria2c_args("https://example.com/a.zip", "D:\\Downloads", &cfg);
        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"16".to_string()));
        assert!(args.contains(&"-c".to_string()));
        assert_eq!(args.last().unwrap(), "https://example.com/a.zip");
    }

    #[test]
    fn parses_aria2c_show_files_output() {
        let sample = "\
>>> Printing the contents of file 'test.torrent'...
*** BitTorrent File Information ***
Name: Ubuntu 24.04
Info Hash: 0123456789abcdef
Total Length: 5.7GiB (6,120,000,000)
idx|path/length
===+===========================================================================
  1|./ubuntu-24.04-desktop-amd64.iso
   |5.7GiB (6,100,000,000)
---+---------------------------------------------------------------------------
  2|./SHA256SUMS
   |2.0KiB (2,048)
---+---------------------------------------------------------------------------";
        let p = parse_aria2c_show_files(sample, "D:\\test.torrent", "D:\\Downloads");
        assert_eq!(p.title, "Ubuntu 24.04");
        assert_eq!(p.info_hash, "0123456789abcdef");
        assert_eq!(p.total_size, "5.7GiB (6,120,000,000)");
        assert_eq!(p.files.len(), 2);
        assert_eq!(p.files[0].index, 1);
        assert_eq!(p.files[0].path, "./ubuntu-24.04-desktop-amd64.iso");
        assert_eq!(p.files[1].size_text, "2.0KiB (2,048)");
    }
}
