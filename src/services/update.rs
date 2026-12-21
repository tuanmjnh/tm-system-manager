pub use crate::services::settings::UpdateProvider;
pub use crate::services::settings::UpdateSettings;
use crossbeam::channel::{self, Receiver, Sender};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    fmt,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

pub const APPLICATION_ID: &str = "com.tm.system-manager";
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const MANIFEST_ASSET_NAME: &str = "update-manifest.json";
const MAX_MANIFEST_BYTES: u64 = 512 * 1024;
const USER_AGENT: &str = concat!("TM-System-Manager/", env!("CARGO_PKG_VERSION"));

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    InvalidUrl(String),
    Network(String),
    ResponseTooLarge,
    InvalidJson(String),
    MissingSignature,
    MissingTrustedKey,
    InvalidTrustedKey,
    InvalidSignature,
    WrongSchema(u32),
    WrongApplication(String),
    WrongChannel { expected: String, found: String },
    InvalidVersion(String),
    UnsupportedPlatform(String),
    MissingAsset,
    InvalidAsset(String),
    SizeMismatch { expected: u64, actual: u64 },
    ChecksumMismatch { expected: String, actual: String },
    RolloutNotEligible,
    BelowMinimumVersion { minimum: String },
    InstallerUnavailable(String),
    InstallerFailed(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(message) => write!(formatter, "Invalid update URL: {message}"),
            Self::Network(message) => write!(formatter, "Network error: {message}"),
            Self::ResponseTooLarge => write!(formatter, "Update response is too large"),
            Self::InvalidJson(message) => write!(formatter, "Invalid update JSON: {message}"),
            Self::MissingSignature => write!(formatter, "Manifest or asset is not signed"),
            Self::MissingTrustedKey => write!(
                formatter,
                "No trusted update public key is configured; updates are disabled"
            ),
            Self::InvalidTrustedKey => {
                write!(formatter, "Trusted public key is not valid Ed25519 hex")
            }
            Self::InvalidSignature => write!(formatter, "Signature verification failed"),
            Self::WrongSchema(version) => {
                write!(formatter, "Unsupported manifest schema {version}")
            }
            Self::WrongApplication(id) => write!(formatter, "Manifest is for another app: {id}"),
            Self::WrongChannel { expected, found } => {
                write!(
                    formatter,
                    "Manifest channel '{found}' does not match '{expected}'"
                )
            }
            Self::InvalidVersion(version) => write!(formatter, "Invalid version: {version}"),
            Self::UnsupportedPlatform(name) => write!(formatter, "Unsupported platform: {name}"),
            Self::MissingAsset => write!(formatter, "No update asset for this platform"),
            Self::InvalidAsset(message) => write!(formatter, "Invalid release asset: {message}"),
            Self::SizeMismatch { expected, actual } => {
                write!(
                    formatter,
                    "Size mismatch: expected {expected} bytes, got {actual}"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    formatter,
                    "SHA-256 mismatch: expected {expected}, got {actual}"
                )
            }
            Self::RolloutNotEligible => {
                write!(
                    formatter,
                    "Update exists but this device is outside the rollout"
                )
            }
            Self::BelowMinimumVersion { minimum } => write!(
                formatter,
                "Version is below minimum supported version {minimum}; install a full package manually"
            ),
            Self::InstallerUnavailable(message) => {
                write!(formatter, "Installer is not available: {message}")
            }
            Self::InstallerFailed(message) => {
                write!(formatter, "Installer failed: {message}")
            }
        }
    }
}

impl std::error::Error for UpdateError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl SemVer {
    pub fn parse(input: &str) -> Result<Self, UpdateError> {
        let trimmed = input.trim().trim_start_matches('v');
        let without_build = trimmed.split('+').next().unwrap_or(trimmed);
        let (core, pre) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre.to_string())),
            None => (without_build, None),
        };
        let mut parts = core.split('.');
        let major = parts.next().unwrap_or("");
        let minor = parts.next().unwrap_or("");
        let patch = parts.next().unwrap_or("");
        if parts.next().is_some() {
            return Err(UpdateError::InvalidVersion(input.to_string()));
        }
        let parse_part = |part: &str| -> Result<u64, UpdateError> {
            if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
                return Err(UpdateError::InvalidVersion(input.to_string()));
            }
            part.parse::<u64>()
                .map_err(|_| UpdateError::InvalidVersion(input.to_string()))
        };
        Ok(Self {
            major: parse_part(major)?,
            minor: parse_part(minor)?,
            patch: parse_part(patch)?,
            pre,
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(formatter, "-{pre}")?;
        }
        Ok(())
    }
}

fn compare_prerelease(left: &Option<String>, right: &Option<String>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) => {
            let left_parts: Vec<&str> = left.split('.').collect();
            let right_parts: Vec<&str> = right.split('.').collect();
            for (a, b) in left_parts.iter().zip(right_parts.iter()) {
                let ordering = match (a.parse::<u64>(), b.parse::<u64>()) {
                    (Ok(a), Ok(b)) => a.cmp(&b),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => a.cmp(b),
                };
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            left_parts.len().cmp(&right_parts.len())
        }
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| compare_prerelease(&self.pre, &other.pre))
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub platform: String,
    pub arch: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub schema_version: u32,
    pub application_id: String,
    pub channel: String,
    pub version: String,
    pub published_at: String,
    #[serde(default)]
    pub mandatory: bool,
    #[serde(default)]
    pub rollout: Option<u32>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub minimum_supported_version: Option<String>,
    pub assets: Vec<ReleaseAsset>,
    #[serde(default)]
    pub signature: Option<String>,
}

/// Canonical bytes covered by the manifest signature: JSON with `signature` cleared.
pub fn canonical_manifest_bytes(manifest: &ReleaseManifest) -> Result<Vec<u8>, UpdateError> {
    let mut unsigned = manifest.clone();
    unsigned.signature = None;
    serde_json::to_vec(&unsigned).map_err(|error| UpdateError::InvalidJson(error.to_string()))
}

/// Check that a trusted key string is a valid 32-byte Ed25519 public key in hex.
pub fn validate_trusted_key(public_key_hex: &str) -> Result<(), UpdateError> {
    let key_bytes =
        hex::decode(public_key_hex.trim()).map_err(|_| UpdateError::InvalidTrustedKey)?;
    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| UpdateError::InvalidTrustedKey)?;
    VerifyingKey::from_bytes(&key_array).map_err(|_| UpdateError::InvalidTrustedKey)?;
    Ok(())
}

pub fn verify_ed25519_hex(
    public_key_hex: &str,
    message: &[u8],
    signature_hex: &str,
) -> Result<(), UpdateError> {
    let key_bytes =
        hex::decode(public_key_hex.trim()).map_err(|_| UpdateError::InvalidTrustedKey)?;
    let key_array: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| UpdateError::InvalidTrustedKey)?;
    let verifying_key =
        VerifyingKey::from_bytes(&key_array).map_err(|_| UpdateError::InvalidTrustedKey)?;
    let signature_bytes =
        hex::decode(signature_hex.trim()).map_err(|_| UpdateError::InvalidSignature)?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| UpdateError::InvalidSignature)?;
    verifying_key
        .verify(message, &signature)
        .map_err(|_| UpdateError::InvalidSignature)
}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

pub fn current_arch() -> &'static str {
    std::env::consts::ARCH
}

pub fn verify_manifest_signature(
    manifest: &ReleaseManifest,
    trusted_key_hex: &str,
) -> Result<(), UpdateError> {
    if trusted_key_hex.trim().is_empty() {
        return Err(UpdateError::MissingTrustedKey);
    }
    let signature = manifest
        .signature
        .as_deref()
        .ok_or(UpdateError::MissingSignature)?;
    let canonical = canonical_manifest_bytes(manifest)?;
    verify_ed25519_hex(trusted_key_hex, &canonical, signature)
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum UpdateDecision {
    UpToDate {
        latest: String,
    },
    Available {
        manifest: ReleaseManifest,
        asset: ReleaseAsset,
    },
}

/// Validate a manifest and decide whether an update applies to this build.
pub fn validate_manifest(
    manifest: &ReleaseManifest,
    expected_channel: &str,
    current_version: &str,
    trusted_key_hex: &str,
    rollout_seed: &str,
) -> Result<UpdateDecision, UpdateError> {
    verify_manifest_signature(manifest, trusted_key_hex)?;
    if manifest.schema_version != MANIFEST_SCHEMA_VERSION {
        return Err(UpdateError::WrongSchema(manifest.schema_version));
    }
    if manifest.application_id != APPLICATION_ID {
        return Err(UpdateError::WrongApplication(
            manifest.application_id.clone(),
        ));
    }
    if manifest.channel != expected_channel {
        return Err(UpdateError::WrongChannel {
            expected: expected_channel.to_string(),
            found: manifest.channel.clone(),
        });
    }
    let candidate = SemVer::parse(&manifest.version)?;
    let current = SemVer::parse(current_version)?;

    if let Some(minimum) = &manifest.minimum_supported_version {
        let minimum = SemVer::parse(minimum)?;
        if current < minimum {
            return Err(UpdateError::BelowMinimumVersion {
                minimum: minimum.to_string(),
            });
        }
    }

    if candidate <= current {
        return Ok(UpdateDecision::UpToDate {
            latest: candidate.to_string(),
        });
    }

    if let Some(rollout) = manifest.rollout {
        if rollout < 100 && !rollout_eligible(rollout, rollout_seed, &manifest.version) {
            return Err(UpdateError::RolloutNotEligible);
        }
    }

    let asset = select_asset(manifest, current_platform(), current_arch())
        .ok_or(UpdateError::MissingAsset)?;
    validate_asset_descriptor(&asset)?;

    Ok(UpdateDecision::Available {
        manifest: manifest.clone(),
        asset,
    })
}

fn rollout_eligible(percent: u32, seed: &str, version: &str) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    hasher.update(b":");
    hasher.update(version.as_bytes());
    let digest = hasher.finalize();
    let bucket = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 100;
    bucket < percent
}

pub fn select_asset(
    manifest: &ReleaseManifest,
    platform: &str,
    arch: &str,
) -> Option<ReleaseAsset> {
    manifest
        .assets
        .iter()
        .find(|asset| asset.platform.eq_ignore_ascii_case(platform))
        .filter(|asset| asset.arch.eq_ignore_ascii_case(arch))
        .cloned()
}

pub fn validate_asset_descriptor(asset: &ReleaseAsset) -> Result<(), UpdateError> {
    if !asset.url.starts_with("https://") {
        return Err(UpdateError::InvalidAsset("asset URL must use HTTPS".into()));
    }
    if asset.size == 0 {
        return Err(UpdateError::InvalidAsset("asset size must be > 0".into()));
    }
    if asset.sha256.len() != 64 || !asset.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(UpdateError::InvalidAsset(
            "sha256 must be 64 hex characters".into(),
        ));
    }
    if asset.signature.as_deref().unwrap_or("").trim().is_empty() {
        return Err(UpdateError::InvalidAsset(
            "asset signature is missing".into(),
        ));
    }
    Ok(())
}

/// Verify a downloaded package: size, SHA-256 and Ed25519 signature over the
/// SHA-256 digest bytes. This is the gate before any installer runs.
#[allow(dead_code)]
pub fn verify_asset_file(
    path: &PathBuf,
    asset: &ReleaseAsset,
    trusted_key_hex: &str,
) -> Result<(), UpdateError> {
    if trusted_key_hex.trim().is_empty() {
        return Err(UpdateError::MissingTrustedKey);
    }
    validate_asset_descriptor(asset)?;
    let metadata =
        std::fs::metadata(path).map_err(|error| UpdateError::Network(error.to_string()))?;
    if metadata.len() != asset.size {
        return Err(UpdateError::SizeMismatch {
            expected: asset.size,
            actual: metadata.len(),
        });
    }
    let mut file = File::open(path).map_err(|error| UpdateError::Network(error.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| UpdateError::Network(error.to_string()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let digest = hasher.finalize();
    let actual_hex = hex::encode(digest);
    if !actual_hex.eq_ignore_ascii_case(&asset.sha256) {
        return Err(UpdateError::ChecksumMismatch {
            expected: asset.sha256.to_ascii_lowercase(),
            actual: actual_hex,
        });
    }
    let signature = asset
        .signature
        .as_deref()
        .ok_or(UpdateError::MissingSignature)?;
    verify_ed25519_hex(trusted_key_hex, &digest, signature)
}

fn https_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(20))
        .redirects(5)
        .user_agent(USER_AGENT)
        .build()
}

fn fetch_text(url: &str, accept: &str, max_bytes: u64) -> Result<String, UpdateError> {
    if !url.starts_with("https://") {
        return Err(UpdateError::InvalidUrl(url.to_string()));
    }
    let response = https_agent()
        .get(url)
        .set("Accept", accept)
        .call()
        .map_err(|error| UpdateError::Network(error.to_string()))?;
    let mut reader = response.into_reader().take(max_bytes + 1);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| UpdateError::Network(error.to_string()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(UpdateError::ResponseTooLarge);
    }
    String::from_utf8(bytes).map_err(|error| UpdateError::InvalidJson(error.to_string()))
}

pub fn fetch_manifest(url: &str) -> Result<ReleaseManifest, UpdateError> {
    let text = fetch_text(url, "application/json", MAX_MANIFEST_BYTES)?;
    serde_json::from_str(&text).map_err(|error| UpdateError::InvalidJson(error.to_string()))
}

pub trait UpdateProviderTrait {
    fn fetch_latest(&self, channel: &str) -> Result<ReleaseManifest, UpdateError>;
}

/// Signed manifest served from HTTPS/CDN/object storage.
pub struct SignedManifestProvider {
    pub manifest_url: String,
}

impl UpdateProviderTrait for SignedManifestProvider {
    fn fetch_latest(&self, _channel: &str) -> Result<ReleaseManifest, UpdateError> {
        fetch_manifest(&self.manifest_url)
    }
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Public GitHub Releases provider. It looks for a signed
/// `update-manifest.json` asset in the selected release; the signature is
/// verified by `validate_manifest`, never by this provider.
pub struct GithubReleasesProvider {
    pub repo: String,
}

impl UpdateProviderTrait for GithubReleasesProvider {
    fn fetch_latest(&self, channel: &str) -> Result<ReleaseManifest, UpdateError> {
        let repo = self.repo.trim().trim_matches('/');
        if repo.is_empty() || !repo.contains('/') || repo.contains(char::is_whitespace) {
            return Err(UpdateError::InvalidUrl(
                "GitHub repository must be in owner/repo form".into(),
            ));
        }
        let endpoint = format!("https://api.github.com/repos/{repo}/releases?per_page=30");
        let text = fetch_text(&endpoint, "application/vnd.github+json", MAX_MANIFEST_BYTES)?;
        let releases: Vec<GithubRelease> = serde_json::from_str(&text)
            .map_err(|error| UpdateError::InvalidJson(error.to_string()))?;
        let wanted = channel.to_ascii_lowercase();
        let mut candidates: Vec<(SemVer, &GithubRelease)> = releases
            .iter()
            .filter(|release| !release.draft)
            .filter(|release| match wanted.as_str() {
                "stable" => !release.prerelease,
                "beta" => {
                    release.prerelease && release.tag_name.to_ascii_lowercase().contains("beta")
                }
                _ => release.prerelease,
            })
            .filter_map(|release| {
                SemVer::parse(&release.tag_name)
                    .ok()
                    .map(|version| (version, release))
            })
            .collect();
        candidates.sort_by(|left, right| right.0.cmp(&left.0));
        let (_, release) = candidates
            .first()
            .ok_or_else(|| UpdateError::InvalidJson("No matching GitHub release found".into()))?;
        let manifest_asset = release
            .assets
            .iter()
            .find(|asset| asset.name == MANIFEST_ASSET_NAME)
            .ok_or_else(|| {
                UpdateError::InvalidJson(format!(
                    "Release {} has no {MANIFEST_ASSET_NAME} asset",
                    release.tag_name
                ))
            })?;
        if !manifest_asset.browser_download_url.starts_with("https://") {
            return Err(UpdateError::InvalidUrl(
                manifest_asset.browser_download_url.clone(),
            ));
        }
        let manifest_text = fetch_text(
            &manifest_asset.browser_download_url,
            "application/json",
            MAX_MANIFEST_BYTES,
        )?;
        let mut manifest: ReleaseManifest = serde_json::from_str(&manifest_text)
            .map_err(|error| UpdateError::InvalidJson(error.to_string()))?;
        if manifest.notes.is_empty() {
            if let Some(body) = &release.body {
                manifest.notes = body.clone();
            }
        }
        if manifest.published_at.is_empty() {
            if let Some(published) = &release.published_at {
                manifest.published_at = published.clone();
            }
        }
        Ok(manifest)
    }
}

pub fn check_for_update(
    provider: &dyn UpdateProviderTrait,
    channel: &str,
    current_version: &str,
    trusted_key_hex: &str,
    rollout_seed: &str,
) -> Result<UpdateDecision, UpdateError> {
    if trusted_key_hex.trim().is_empty() {
        return Err(UpdateError::MissingTrustedKey);
    }
    let manifest = provider.fetch_latest(channel)?;
    validate_manifest(
        &manifest,
        channel,
        current_version,
        trusted_key_hex,
        rollout_seed,
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateCheckResult {
    pub outcome: Result<UpdateDecision, String>,
    pub checked_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInstallResult {
    pub package_path: PathBuf,
    pub outcome: Result<(), String>,
}

pub struct UpdateService {
    events_tx: Sender<UpdateCheckResult>,
    events_rx: Receiver<UpdateCheckResult>,
    install_tx: Sender<UpdateInstallResult>,
    install_rx: Receiver<UpdateInstallResult>,
}

impl UpdateService {
    pub fn new() -> Arc<Self> {
        let (events_tx, events_rx) = channel::unbounded();
        let (install_tx, install_rx) = channel::unbounded();
        Arc::new(Self {
            events_tx,
            events_rx,
            install_tx,
            install_rx,
        })
    }

    pub fn subscribe(&self) -> Receiver<UpdateCheckResult> {
        // Crossbeam channels don't support cloning receivers directly
        // In a real app we'd use a broadcast channel; for now we return the receiver
        // Note: Only one consumer can use this - for multiple subscribers we'd need broadcast
        self.events_rx.clone()
    }

    pub fn subscribe_install(&self) -> Receiver<UpdateInstallResult> {
        self.install_rx.clone()
    }

    /// Verify an already-downloaded package again, run the platform installer
    /// and report the result. Runs on a background thread so the UI stays live.
    pub fn install_in_background(
        self: &Arc<Self>,
        package_path: PathBuf,
        manifest: ReleaseManifest,
        asset: ReleaseAsset,
        trusted_key_hex: String,
    ) {
        let install_tx = self.install_tx.clone();
        let _ = std::thread::Builder::new()
            .name("update-install".into())
            .spawn(move || {
                let outcome = (|| -> Result<(), UpdateError> {
                    verify_manifest_signature(&manifest, &trusted_key_hex)?;
                    if manifest.application_id != APPLICATION_ID {
                        return Err(UpdateError::WrongApplication(
                            manifest.application_id.clone(),
                        ));
                    }
                    let request = InstallRequest {
                        package_path: package_path.clone(),
                        asset,
                        manifest,
                        trusted_key_hex,
                    };
                    PlatformInstaller.install(&request)
                })()
                .map_err(|error| error.to_string());
                let _ = install_tx.send(UpdateInstallResult {
                    package_path,
                    outcome,
                });
            });
    }

    /// Run a check on a background thread so the UI thread never blocks on I/O.
    pub fn check_in_background(
        self: &Arc<Self>,
        settings: &UpdateSettings,
        current_version: &str,
        rollout_seed: &str,
    ) {
        let settings = settings.clone();
        let current_version = current_version.to_string();
        let rollout_seed = rollout_seed.to_string();
        let events_tx = self.events_tx.clone();
        let _ = std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let provider: Box<dyn UpdateProviderTrait> = match settings.provider {
                    crate::services::settings::UpdateProvider::GithubReleases => {
                        Box::new(GithubReleasesProvider {
                            repo: settings.github_repo.clone(),
                        })
                    }
                    crate::services::settings::UpdateProvider::SignedManifest => {
                        Box::new(SignedManifestProvider {
                            manifest_url: settings.manifest_url.clone(),
                        })
                    }
                };
                let outcome = check_for_update(
                    provider.as_ref(),
                    settings.channel.label().to_ascii_lowercase().as_str(),
                    &current_version,
                    &settings.trusted_public_key,
                    &rollout_seed,
                )
                .map_err(|error| error.to_string());
                let _ = events_tx.send(UpdateCheckResult {
                    outcome,
                    checked_at_unix: now_unix(),
                });
            });
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[allow(dead_code)]
pub struct InstallRequest {
    pub package_path: PathBuf,
    pub asset: ReleaseAsset,
    pub manifest: ReleaseManifest,
    pub trusted_key_hex: String,
}

/// Platform installer adapter. Implementations must never overwrite the
/// running executable directly; they hand off to a signed installer/helper.
#[allow(dead_code)]
pub trait InstallerAdapter {
    fn install(&self, request: &InstallRequest) -> Result<(), UpdateError>;
}

/// Command that applies a verified update package on the current platform.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub needs_elevation: bool,
}

/// Build the platform installer command for a package path.
/// Windows: `.msi` (msiexec passive) or NSIS `.exe` (silent /S).
/// macOS: `.pkg` (installer). Linux: `.deb` (pkexec dpkg) or `.rpm` (pkexec rpm).
#[allow(dead_code)]
pub fn plan_install(platform: &str, package_path: &Path) -> Result<InstallPlan, UpdateError> {
    let path_string = package_path.to_string_lossy().to_string();
    let extension = package_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match platform.to_ascii_lowercase().as_str() {
        "windows" => match extension.as_str() {
            "msi" => Ok(InstallPlan {
                program: PathBuf::from("msiexec.exe"),
                args: vec![
                    "/i".into(),
                    path_string,
                    "/passive".into(),
                    "/norestart".into(),
                ],
                needs_elevation: true,
            }),
            "exe" => Ok(InstallPlan {
                program: package_path.to_path_buf(),
                args: vec!["/S".into()],
                needs_elevation: true,
            }),
            other => Err(UpdateError::InstallerUnavailable(format!(
                "Unsupported Windows package format '.{other}'; expected .msi or NSIS .exe"
            ))),
        },
        "macos" => match extension.as_str() {
            "pkg" => Ok(InstallPlan {
                program: PathBuf::from("/usr/sbin/installer"),
                args: vec!["-pkg".into(), path_string, "-target".into(), "/".into()],
                needs_elevation: true,
            }),
            other => Err(UpdateError::InstallerUnavailable(format!(
                "Unsupported macOS package format '.{other}'; expected .pkg"
            ))),
        },
        "linux" => match extension.as_str() {
            "deb" => Ok(InstallPlan {
                program: PathBuf::from("pkexec"),
                args: vec!["dpkg".into(), "-i".into(), path_string],
                needs_elevation: true,
            }),
            "rpm" => Ok(InstallPlan {
                program: PathBuf::from("pkexec"),
                args: vec!["rpm".into(), "-U".into(), path_string],
                needs_elevation: true,
            }),
            other => Err(UpdateError::InstallerUnavailable(format!(
                "Unsupported Linux package format '.{other}'; expected .deb or .rpm"
            ))),
        },
        other => Err(UpdateError::UnsupportedPlatform(other.to_string())),
    }
}

pub struct PlatformInstaller;

impl InstallerAdapter for PlatformInstaller {
    fn install(&self, request: &InstallRequest) -> Result<(), UpdateError> {
        if !request
            .asset
            .platform
            .eq_ignore_ascii_case(current_platform())
            || !request.asset.arch.eq_ignore_ascii_case(current_arch())
        {
            return Err(UpdateError::InvalidAsset(
                "asset does not target this platform and architecture".into(),
            ));
        }
        // Size, SHA-256 and Ed25519 signatures are verified before anything runs.
        verify_asset_file(
            &request.package_path,
            &request.asset,
            &request.trusted_key_hex,
        )?;
        let current_exe = std::env::current_exe().ok();
        if let Some(current_exe) = &current_exe {
            if current_exe == &request.package_path {
                return Err(UpdateError::InstallerUnavailable(
                    "Refusing to overwrite the running executable".into(),
                ));
            }
        }
        let plan = plan_install(current_platform(), &request.package_path)?;
        let status = Command::new(&plan.program)
            .args(&plan.args)
            .status()
            .map_err(|error| {
                UpdateError::InstallerUnavailable(format!(
                    "Cannot start installer '{}': {error}",
                    plan.program.display()
                ))
            })?;
        if !status.success() {
            let detail = status
                .code()
                .map(|code| format!("exit code {code}"))
                .unwrap_or_else(|| "terminated by signal".into());
            return Err(UpdateError::InstallerFailed(detail));
        }
        // Relaunch only after the installer reports success.
        if let Some(current_exe) = current_exe {
            Command::new(current_exe).spawn().map_err(|error| {
                UpdateError::InstallerFailed(format!(
                    "package installed, but the app could not relaunch: {error}"
                ))
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_key() -> (SigningKey, String) {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public_hex = hex::encode(signing.verifying_key().to_bytes());
        (signing, public_hex)
    }

    fn signed_manifest(signing: &SigningKey, version: &str, channel: &str) -> ReleaseManifest {
        let mut manifest = ReleaseManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            application_id: APPLICATION_ID.into(),
            channel: channel.into(),
            version: version.into(),
            published_at: "2026-01-01T00:00:00Z".into(),
            mandatory: false,
            rollout: Some(100),
            notes: "Release notes".into(),
            minimum_supported_version: None,
            assets: vec![ReleaseAsset {
                platform: current_platform().into(),
                arch: current_arch().into(),
                url: "https://example.com/app-installer.bin".into(),
                size: 5,
                sha256: hex::encode(Sha256::digest(b"12345")),
                signature: Some(hex::encode(signing.sign(b"placeholder").to_bytes())),
            }],
            signature: None,
        };
        let canonical = canonical_manifest_bytes(&manifest).unwrap();
        manifest.signature = Some(hex::encode(signing.sign(&canonical).to_bytes()));
        manifest
    }

    #[test]
    fn semver_ordering() {
        assert!(SemVer::parse("1.0.0").unwrap() > SemVer::parse("0.9.9").unwrap());
        assert!(SemVer::parse("1.0.0").unwrap() > SemVer::parse("1.0.0-beta.1").unwrap());
        assert!(SemVer::parse("1.0.0-beta.2").unwrap() > SemVer::parse("1.0.0-beta.1").unwrap());
        assert!(SemVer::parse("v2.1.3+meta").is_ok());
        assert!(SemVer::parse("1.2").is_err());
        assert!(SemVer::parse("1.2.x").is_err());
    }

    #[test]
    fn signed_manifest_is_accepted_and_tampering_is_rejected() {
        let (signing, public_hex) = test_key();
        let manifest = signed_manifest(&signing, "0.2.0", "stable");
        let decision =
            validate_manifest(&manifest, "stable", "0.1.0", &public_hex, "device-1").unwrap();
        match decision {
            UpdateDecision::Available { asset, .. } => {
                assert_eq!(asset.platform, current_platform());
            }
            UpdateDecision::UpToDate { .. } => panic!("expected an available update"),
        }

        let mut tampered = manifest.clone();
        tampered.version = "9.9.9".into();
        assert_eq!(
            validate_manifest(&tampered, "stable", "0.1.0", &public_hex, "device-1"),
            Err(UpdateError::InvalidSignature)
        );
    }

    #[test]
    fn rejects_wrong_app_channel_and_downgrade() {
        let (signing, public_hex) = test_key();
        let mut wrong_app = signed_manifest(&signing, "0.2.0", "stable");
        wrong_app.application_id = "com.other.app".into();
        let canonical = canonical_manifest_bytes(&wrong_app).unwrap();
        wrong_app.signature = Some(hex::encode(signing.sign(&canonical).to_bytes()));
        assert!(matches!(
            validate_manifest(&wrong_app, "stable", "0.1.0", &public_hex, "seed"),
            Err(UpdateError::WrongApplication(_))
        ));

        let beta = signed_manifest(&signing, "0.2.0", "beta");
        assert!(matches!(
            validate_manifest(&beta, "stable", "0.1.0", &public_hex, "seed"),
            Err(UpdateError::WrongChannel { .. })
        ));

        let older = signed_manifest(&signing, "0.0.9", "stable");
        assert_eq!(
            validate_manifest(&older, "stable", "0.1.0", &public_hex, "seed").unwrap(),
            UpdateDecision::UpToDate {
                latest: "0.0.9".into()
            }
        );
    }

    #[test]
    fn missing_key_and_unsigned_manifest_are_rejected() {
        let (signing, public_hex) = test_key();
        let manifest = signed_manifest(&signing, "0.2.0", "stable");
        assert_eq!(
            validate_manifest(&manifest, "stable", "0.1.0", "", "seed"),
            Err(UpdateError::MissingTrustedKey)
        );
        let mut unsigned = manifest.clone();
        unsigned.signature = None;
        assert_eq!(
            validate_manifest(&unsigned, "stable", "0.1.0", &public_hex, "seed"),
            Err(UpdateError::MissingSignature)
        );
    }

    #[test]
    fn asset_file_verification_checks_size_hash_and_signature() {
        let (signing, public_hex) = test_key();
        let dir = crate::services::scratch::scratch_dir("update-asset")
            .join(format!("tm-dioxus-update-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let package = dir.join("package.bin");
        std::fs::write(&package, b"12345").unwrap();
        let digest = Sha256::digest(b"12345");
        let asset = ReleaseAsset {
            platform: current_platform().into(),
            arch: current_arch().into(),
            url: "https://example.com/package.bin".into(),
            size: 5,
            sha256: hex::encode(digest),
            signature: Some(hex::encode(signing.sign(&digest).to_bytes())),
        };
        assert!(verify_asset_file(&package, &asset, &public_hex).is_ok());

        let mut bad_hash = asset.clone();
        bad_hash.sha256 = "0".repeat(64);
        assert!(matches!(
            verify_asset_file(&package, &bad_hash, &public_hex),
            Err(UpdateError::ChecksumMismatch { .. })
        ));

        std::fs::write(&package, b"123456").unwrap();
        assert!(matches!(
            verify_asset_file(&package, &asset, &public_hex),
            Err(UpdateError::SizeMismatch { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installer_plan_matches_platform_package_formats() {
        let windows_msi = plan_install("windows", Path::new("C:/updates/app.msi")).unwrap();
        assert_eq!(windows_msi.program, PathBuf::from("msiexec.exe"));
        assert!(windows_msi.args.contains(&"/passive".to_string()));
        let windows_exe = plan_install("windows", Path::new("C:/updates/app.exe")).unwrap();
        assert_eq!(windows_exe.args, vec!["/S".to_string()]);
        assert!(plan_install("windows", Path::new("C:/updates/app.bin")).is_err());

        let mac_pkg = plan_install("macos", Path::new("/tmp/app.pkg")).unwrap();
        assert_eq!(mac_pkg.program, PathBuf::from("/usr/sbin/installer"));
        assert!(plan_install("macos", Path::new("/tmp/app.dmg")).is_err());

        let deb = plan_install("linux", Path::new("/tmp/app.deb")).unwrap();
        assert_eq!(deb.program, PathBuf::from("pkexec"));
        assert_eq!(deb.args[0], "dpkg");
        let rpm = plan_install("linux", Path::new("/tmp/app.rpm")).unwrap();
        assert_eq!(rpm.args[0], "rpm");
        assert!(plan_install("linux", Path::new("/tmp/app.zip")).is_err());
        assert!(matches!(
            plan_install("plan9", Path::new("/tmp/app.msi")),
            Err(UpdateError::UnsupportedPlatform(_))
        ));
    }

    #[test]
    fn trusted_key_validation_rejects_bad_keys() {
        let (_, public_hex) = test_key();
        assert!(validate_trusted_key(&public_hex).is_ok());
        assert!(matches!(
            validate_trusted_key("zz"),
            Err(UpdateError::InvalidTrustedKey)
        ));
        assert!(matches!(
            validate_trusted_key(&"0".repeat(62)),
            Err(UpdateError::InvalidTrustedKey)
        ));
        assert!(matches!(
            validate_trusted_key(&"zz".repeat(32)),
            Err(UpdateError::InvalidTrustedKey)
        ));
    }

    #[test]
    fn installer_verifies_package_then_rejects_unsupported_format() {
        let (signing, public_hex) = test_key();
        let manifest = signed_manifest(&signing, "0.2.0", "stable");
        let dir = crate::services::scratch::scratch_dir("update-install").join(format!(
            "tm-dioxus-update-install-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let package = dir.join("package.bin");
        std::fs::write(&package, b"12345").unwrap();
        let digest = Sha256::digest(b"12345");
        let asset = ReleaseAsset {
            signature: Some(hex::encode(signing.sign(&digest).to_bytes())),
            ..manifest.assets[0].clone()
        };
        let request = InstallRequest {
            package_path: package,
            asset,
            manifest,
            trusted_key_hex: public_hex,
        };
        assert!(matches!(
            PlatformInstaller.install(&request),
            Err(UpdateError::InstallerUnavailable(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
