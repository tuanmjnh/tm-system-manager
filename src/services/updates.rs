use crate::services::settings::Channel;
use crate::services::update::{ReleaseAsset, ReleaseManifest};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Option<String>,
}

impl Version {
    pub fn parse(input: &str) -> Result<Self, String> {
        let trimmed = input.trim().trim_start_matches('v');
        let (core, pre) = match trimmed.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (trimmed, None),
        };
        let mut parts = core.split('.');
        let major: u64 = parts
            .next()
            .unwrap_or("0")
            .parse()
            .map_err(|_| "bad version".to_string())?;
        let minor: u64 = parts
            .next()
            .unwrap_or("0")
            .parse()
            .map_err(|_| "bad version".to_string())?;
        let patch: u64 = parts
            .next()
            .unwrap_or("0")
            .parse()
            .map_err(|_| "bad version".to_string())?;
        Ok(Self {
            major,
            minor,
            patch,
            prerelease: pre,
        })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.prerelease {
            write!(f, "-{}", pre)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdatePhase {
    Checking,
    Idle,
    UpToDate,
    CheckFailed,
    UpdateAvailable,
    Deferred,
    Downloading,
    Verifying,
    ReadyToInstall,
    WaitingForRestart,
    Installing,
    Relaunching,
    DownloadFailed,
    VerificationFailed,
    InstallFailed,
}

impl UpdatePhase {
    pub fn label(&self) -> &'static str {
        match self {
            UpdatePhase::Checking => "Checking",
            UpdatePhase::Idle => "Idle",
            UpdatePhase::UpToDate => "Up to date",
            UpdatePhase::CheckFailed => "Check failed",
            UpdatePhase::UpdateAvailable => "Update available",
            UpdatePhase::Deferred => "Deferred",
            UpdatePhase::Downloading => "Downloading",
            UpdatePhase::Verifying => "Verifying",
            UpdatePhase::ReadyToInstall => "Ready to install",
            UpdatePhase::WaitingForRestart => "Waiting for restart",
            UpdatePhase::Installing => "Installing",
            UpdatePhase::Relaunching => "Relaunching",
            UpdatePhase::DownloadFailed => "Download failed",
            UpdatePhase::VerificationFailed => "Verification failed",
            UpdatePhase::InstallFailed => "Install failed",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub size_bytes: u64,
}

impl Version {
    pub fn is_prerelease(&self) -> bool {
        self.prerelease.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct UpdateManager {
    current: Version,
    channel: Channel,
    phase: UpdatePhase,
    release: Option<Release>,
    pending_manifest: Option<ReleaseManifest>,
    pending_asset: Option<ReleaseAsset>,
    install_pending: bool,
    progress: f32,
    error: Option<String>,
}

impl UpdateManager {
    pub fn new(current: Version, channel: Channel) -> Self {
        Self {
            current,
            channel,
            phase: UpdatePhase::Idle,
            release: None,
            pending_manifest: None,
            pending_asset: None,
            install_pending: false,
            progress: 0.0,
            error: None,
        }
    }

    pub fn phase(&self) -> UpdatePhase {
        self.phase
    }
    pub fn release(&self) -> Option<Release> {
        self.release.clone()
    }
    pub fn pending_manifest(&self) -> Option<ReleaseManifest> {
        self.pending_manifest.clone()
    }
    pub fn pending_asset(&self) -> Option<ReleaseAsset> {
        self.pending_asset.clone()
    }
    pub fn channel(&self) -> Channel {
        self.channel.clone()
    }
    pub fn current(&self) -> Version {
        self.current.clone()
    }
    pub fn progress(&self) -> f32 {
        self.progress
    }
    pub fn set_progress(&mut self, value: f32) {
        self.progress = value.clamp(0.0, 1.0);
    }
    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    pub fn check_now(&mut self) -> Result<(), String> {
        self.begin_check();
        Ok(())
    }

    pub fn start_download(&mut self) -> Result<(), String> {
        self.phase = UpdatePhase::Downloading;
        self.progress = 0.0;
        Ok(())
    }

    pub fn defer(&mut self) -> Result<(), String> {
        self.phase = UpdatePhase::Deferred;
        Ok(())
    }

    pub fn set_channel(&mut self, channel: Channel) -> Result<(), String> {
        self.channel = channel;
        Ok(())
    }

    pub fn confirm_install(&mut self) -> Result<(), String> {
        self.phase = UpdatePhase::ReadyToInstall;
        Ok(())
    }

    pub fn begin_install(&mut self) -> Result<(), String> {
        self.phase = UpdatePhase::Installing;
        self.install_pending = true;
        Ok(())
    }

    pub fn begin_check(&mut self) {
        self.phase = UpdatePhase::Checking;
        self.error = None;
    }

    pub fn apply_check_result(
        &mut self,
        result: Result<crate::services::update::UpdateDecision, String>,
    ) {
        match result {
            Ok(crate::services::update::UpdateDecision::UpToDate { .. }) => {
                self.pending_manifest = None;
                self.pending_asset = None;
                self.phase = UpdatePhase::UpToDate;
                self.error = None;
            }
            Ok(crate::services::update::UpdateDecision::Available { manifest, asset }) => {
                self.release = Some(Release {
                    version: Version::parse(&manifest.version)
                        .unwrap_or_else(|_| self.current.clone()),
                    notes: manifest.notes.clone(),
                    size_bytes: asset.size,
                });
                self.pending_manifest = Some(manifest);
                self.pending_asset = Some(asset);
                self.phase = UpdatePhase::UpdateAvailable;
                self.error = None;
            }
            Err(err) => {
                self.phase = UpdatePhase::CheckFailed;
                self.error = Some(err);
            }
        }
    }

    pub fn apply_install_result(&mut self, result: Result<(), String>) {
        self.install_pending = false;
        match result {
            Ok(()) => self.phase = UpdatePhase::WaitingForRestart,
            Err(err) => {
                self.phase = UpdatePhase::InstallFailed;
                self.error = Some(err);
            }
        }
    }

    pub fn finish_download(&mut self) {
        self.progress = 1.0;
        self.phase = UpdatePhase::ReadyToInstall;
    }

    pub fn fail_download(&mut self, error: String) {
        self.phase = UpdatePhase::DownloadFailed;
        self.error = Some(error);
    }

    pub fn clear_pending_update(&mut self) {
        self.pending_manifest = None;
        self.pending_asset = None;
    }

    pub fn tick(&mut self) {
        if self.phase == UpdatePhase::Installing && !self.install_pending {
            self.phase = UpdatePhase::WaitingForRestart;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_does_not_fake_download_completion() {
        let mut mgr = UpdateManager::new(
            Version::parse("0.1.5").unwrap(),
            Channel::Stable,
        );
        mgr.start_download().unwrap();
        mgr.set_progress(0.25);
        for _ in 0..20 {
            mgr.tick();
        }
        assert_eq!(mgr.phase(), UpdatePhase::Downloading);
        assert!((mgr.progress() - 0.25).abs() < f32::EPSILON);
    }
}
