//! Cross-platform shell / PowerShell auto-detection and terminal launcher.
//!
//! On Windows, prefers PowerShell 7+ (`pwsh.exe`) over Windows PowerShell 5.1 (`powershell.exe`)
//! for proper UTF-8 handling and modern scripting support. On macOS/Linux, probes `$SHELL`,
//! `zsh`, `bash`, and optional `pwsh`.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Pwsh,
    WindowsPowerShell,
    PosixSh,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellProfile {
    pub label: String,
    pub path: PathBuf,
    pub kind: ShellKind,
}

impl ShellProfile {
    pub fn path_str(&self) -> String {
        self.path.display().to_string()
    }
}

/// Auto-detects installed shells/PowerShell versions in preferred order (deduplicated).
pub fn detect_shells() -> Vec<ShellProfile> {
    let mut found: Vec<ShellProfile> = Vec::new();
    let mut push_unique = |path: PathBuf, label: &str, kind: ShellKind| {
        if !path.is_file() {
            return;
        }
        let key = path.display().to_string().to_lowercase();
        if found
            .iter()
            .any(|p| p.path.display().to_string().to_lowercase() == key)
        {
            return;
        }
        found.push(ShellProfile {
            label: label.to_string(),
            path,
            kind,
        });
    };

    #[cfg(target_os = "windows")]
    {
        let candidates: [(&str, &str, ShellKind); 4] = [
            (
                r"C:\Program Files\PowerShell\7\pwsh.exe",
                "PowerShell 7 (pwsh.exe)",
                ShellKind::Pwsh,
            ),
            (
                r"C:\Program Files\PowerShell\7-preview\pwsh.exe",
                "PowerShell 7 Preview (pwsh.exe)",
                ShellKind::Pwsh,
            ),
            (
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
                "Windows PowerShell 5.1",
                ShellKind::WindowsPowerShell,
            ),
            (
                r"C:\Windows\SysWOW64\WindowsPowerShell\v1.0\powershell.exe",
                "Windows PowerShell 5.1 (x86)",
                ShellKind::WindowsPowerShell,
            ),
        ];
        for (p, label, kind) in candidates {
            push_unique(PathBuf::from(p), label, kind);
        }
        for (exe, label, kind) in [
            ("pwsh.exe", "PowerShell 7 (PATH)", ShellKind::Pwsh),
            (
                "powershell.exe",
                "Windows PowerShell (PATH)",
                ShellKind::WindowsPowerShell,
            ),
        ] {
            for hit in find_via_where(exe) {
                push_unique(hit, label, kind);
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(sh) = std::env::var("SHELL") {
            let p = PathBuf::from(&sh);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "shell".into());
            push_unique(p, &format!("System ({name})"), ShellKind::PosixSh);
        }
        push_unique(PathBuf::from("/opt/homebrew/bin/pwsh"), "PowerShell 7 (Homebrew)", ShellKind::Pwsh);
        push_unique(PathBuf::from("/usr/local/bin/pwsh"), "PowerShell 7 (pwsh)", ShellKind::Pwsh);
        push_unique(PathBuf::from("/bin/zsh"), "Zsh", ShellKind::PosixSh);
        push_unique(PathBuf::from("/bin/bash"), "Bash", ShellKind::PosixSh);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(sh) = std::env::var("SHELL") {
            let p = PathBuf::from(&sh);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "shell".into());
            push_unique(p, &format!("System ({name})"), ShellKind::PosixSh);
        }
        push_unique(PathBuf::from("/usr/bin/pwsh"), "PowerShell 7 (pwsh)", ShellKind::Pwsh);
        push_unique(PathBuf::from("/bin/bash"), "Bash", ShellKind::PosixSh);
        push_unique(PathBuf::from("/bin/zsh"), "Zsh", ShellKind::PosixSh);
    }

    found
}

#[cfg(target_os = "windows")]
fn find_via_where(exe: &str) -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = std::process::Command::new("where")
        .arg(exe)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| PathBuf::from(l.trim()))
        .filter(|p| p.is_file())
        .collect()
}

/// Resolves the user's preferred shell path, falling back to the best detected shell.
pub fn resolve_shell(preferred_path: &str, detected: &[ShellProfile]) -> Option<ShellProfile> {
    let trimmed = preferred_path.trim();
    if !trimmed.is_empty() {
        if let Some(found) = detected
            .iter()
            .find(|p| p.path.display().to_string().eq_ignore_ascii_case(trimmed))
        {
            return Some(found.clone());
        }
    }
    detected.first().cloned()
}

/// Opens a visible terminal window tailing `log_path` live in UTF-8.
pub fn open_log_tail_window(shell: Option<&ShellProfile>, log_path: &Path, title: &str) {
    #[cfg(target_os = "windows")]
    {
        let bin = shell
            .map(|s| s.path.display().to_string())
            .unwrap_or_else(|| "powershell.exe".to_string());
        let escaped = log_path.display().to_string().replace('\'', "''");
        let ps_cmd = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; chcp 65001 > $null; if (Test-Path '{escaped}') {{ Get-Content -Path '{escaped}' -Encoding UTF8 -Tail 150 -Wait }} else {{ Write-Host 'No log file yet: {escaped}' }}"
        );
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", title, &bin, "-NoExit", "-Command", &ps_cmd])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (shell, title);
        let script = format!(
            "tell application \"Terminal\" to do script \"tail -n 150 -f '{}'\"",
            log_path.display().to_string().replace('\'', "'\\''")
        );
        let _ = std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = (shell, title);
        let cmd = format!("tail -n 150 -f '{}'", log_path.display());
        let _ = std::process::Command::new("x-terminal-emulator")
            .args(["-e", "sh", "-c", &cmd])
            .spawn();
    }
}

/// Launches an explicit user-approved PowerShell command using the selected shell.
pub fn open_powershell_script(shell: Option<&ShellProfile>, command: &str, as_admin: bool) {
    #[cfg(target_os = "windows")]
    {
        let bin = shell
            .map(|s| s.path.display().to_string())
            .unwrap_or_else(|| "powershell.exe".to_string());
        if as_admin {
            let escaped_cmd = command.replace('\'', "''");
            let escaped_bin = bin.replace('\'', "''");
            let wrapper = format!(
                "Start-Process '{escaped_bin}' -Verb RunAs -ArgumentList '-NoExit','-Command','{escaped_cmd}'"
            );
            let _ = std::process::Command::new(&bin)
                .args(["-NoProfile", "-Command", &wrapper])
                .spawn();
        } else {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "TM-WinCare", &bin, "-NoExit", "-Command", command])
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (shell, command, as_admin);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_shell_prefers_matching_path_and_falls_back_to_first() {
        let detected = vec![
            ShellProfile {
                label: "PowerShell 7".into(),
                path: PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe"),
                kind: ShellKind::Pwsh,
            },
            ShellProfile {
                label: "Windows PowerShell 5.1".into(),
                path: PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"),
                kind: ShellKind::WindowsPowerShell,
            },
        ];
        assert_eq!(
            resolve_shell("", &detected).unwrap().kind,
            ShellKind::Pwsh
        );
        assert_eq!(
            resolve_shell(
                r"c:\windows\system32\windowspowershell\v1.0\powershell.exe",
                &detected
            )
            .unwrap()
            .kind,
            ShellKind::WindowsPowerShell
        );
        assert_eq!(
            resolve_shell(r"C:\missing\pwsh.exe", &detected)
                .unwrap()
                .kind,
            ShellKind::Pwsh
        );
    }

    #[test]
    fn detect_shells_finds_at_least_one_shell_on_host() {
        let shells = detect_shells();
        assert!(!shells.is_empty(), "expected at least one shell installed");
    }
}
