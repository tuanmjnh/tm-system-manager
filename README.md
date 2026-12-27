# TM System Manager

Unified native Windows desktop application built with **Rust + GPUI 0.3.0** (no WebView, no HTML/CSS, square/borderless Linear Flat Bento design, Dark / Light / System themes, EN / VI).

## Modules

| Group | Module | Status & Key Capabilities |
|---|---|---|
| **Home** | **Overview** | Unified workspace snapshot and background tasks |
| **Management** | **App Manager** | Recursive workspace discovery, independent **Dev & Prod** process tracking with live RAM + child PIDs, 2-pass `auto_assign_ports` (`dev:local` first), `Đổi port...` modal, hidden CMD + UTF-8 log tail, `⋮` & right-click context menus, split `Tiến trình` / `Lịch sử` slideover with footer tabs |
| **Management** | **Data Manager** | Bundled SQLite + multi-connection external profiles (`postgresql`, `mysql`, `mongodb`, `rest`), **MongoDB `TargetMode`** (`Chỉ Local` / `Chỉ Cloud` / `Cả 2`), `mongodump`/`mongorestore` hidden backup/restore/sync with confirm dialogs, empty-dump guard, sequential `Kiểm tra tất cả` probe (including `mongodb+srv://` SRV), and `⋮` / right-click context menus |
| **Management** | **License Center** | Read-only Windows edition/version/build, Office / Microsoft 365 inventory, hardware metadata, **Quick Launch (PowerShell)** (`Check-License.ps1 \| iex`, persisted UAC toggle), and optional **Google Apps Script Sync** (schema v2, masked keys, `TM_PIN` in RAM only) |
| **Management** | **Windows Care** | **6 tabs** (`Dọn rác` 15 targets / 3 groups + checkboxes, `Bảo mật` Security Score 0–100 + suspicious process/service scanner, `Sửa lỗi` DISM/SFC/Network/Disk/BitLocker, `Dịch vụ` Services + `StartupApproved\Run` Enable/Disable + `services.msc`, `Tối ưu` 19 reversible tweaks + real registry status + 1-click presets + History & error log, `Sao lưu & PS` Restore Point + `winget` + Quick Launch), plus live **`Quyền: Admin` / `Mở bằng Admin` (UAC)** badge |
| **Management** | **Telegram Drive** | **Native Rust MTProto** (`grammers-client 0.7` + `keyring`, **lazy-loaded**, no WebView, no ads): OTP/2FA login, OS Credential Manager `api_hash`, `Saved Messages` + private channel Folders, Create Folder, Search filter, multi-file Upload (2 GB check + live status), Download, Delete with confirm, and `⋮` / right-click context menu |
| **Media & Files** | **YouTube** | Multi-line `TextArea` batch URL input (auto-scroll + visible scrollbar), formats (`Best V+A`, `Best Auto`, `Best Video`, `MP3`, `1080p`, `720p`), single-URL real format probing (`yt-dlp -J`), **1–10 threads**, queue with live `%` progress, persistent JSON history, and **yt-dlp Tools** slideover to configure path/folder and download/update `yt-dlp.exe`, `ffmpeg.exe` (`gyan.dev` / `BtbN GPL fonts`), `ffprobe.exe` (not bundled, live `%` progress, explicit user click only) |
| **Media & Files** | **File Downloads** | Shared HTTPS download queue with resume, retry, and SHA-256 verification |
| **Media & Files** | **Resources** | Resource monitoring and app-owned storage cleanup |
| **App** | **Settings** | Theme, language, appearance, account, and app Updates (at the bottom of the Settings slideover) |

## Quick Launch (PowerShell)

You can run the companion `tm-win-care` PowerShell toolkit directly from Windows PowerShell (as Administrator) without downloading or extracting any files. These exact commands are also available inside **Windows Care** and **License Center** with Copy + confirm-before-run (and optional UAC elevation).

### 1. Full TM-WinCare Toolkit (All 13 Modules)

```powershell
irm https://raw.githubusercontent.com/tuanmjnh/tm-system-manager/main/powershell/get.ps1 | iex
```

Direct single-file script URL:

```powershell
irm https://raw.githubusercontent.com/tuanmjnh/tm-system-manager/main/powershell/dist/TM-WinCare-AIO.ps1 | iex
```

DNS/ISP bypassing fallback (Cloudflare `1.1.1.1` DoH):

```powershell
iex (curl.exe -s --doh-url https://1.1.1.1/dns-query https://raw.githubusercontent.com/tuanmjnh/tm-system-manager/main/powershell/dist/TM-WinCare-AIO.ps1 | Out-String)
```

### 2. Fast Launch: Windows & Office License & IT Inventory Tool

Scans Windows and Office license state with product keys masked by default (full keys only after explicit `Y` + `FULL` confirmation), reads hardware IDs, and optionally syncs to Google Sheets / Apps Script:

```powershell
irm https://raw.githubusercontent.com/tuanmjnh/tm-system-manager/main/powershell/dist/Check-License.ps1 | iex
```

## Google Apps Script (`apps-script/`)

The Google Sheets / Apps Script backend lives in [`apps-script/`](apps-script/README.md):
- `apps-script/Windows&OfficeLicenseManagement.js` — Schema v2 (`Devices`, `ScanHistory`, `Licenses`, `SyncEvents`)
- `apps-script/selftest.js` — Offline dependency-free test suite (`node apps-script/selftest.js`, **41/41 passed**)

## Design Pattern

Every main module keeps its primary page clean and focused on core operations. Per-module paths, versions, tool downloads, webhooks, and policies live inside each module's header **Settings / Tools slideover**.

## Versioning (Cargo Workspace)

The root app and all sub-crates (`tm-domain`, `tm-platform`, `tm-core`) share a single version from `[workspace.package]` in `Cargo.toml` (`version.workspace = true`). At runtime, `APP_VERSION` reads `env!("CARGO_PKG_VERSION")` automatically for the sidebar, About dialog, and updater.

- **One-command bump (works with or without `cargo-edit`):**
  ```powershell
  .\scripts\bump-version.ps1 patch          # 0.1.1 -> 0.1.2
  .\scripts\bump-version.ps1 minor          # 0.1.1 -> 0.2.0
  .\scripts\bump-version.ps1 major          # 0.1.1 -> 1.0.0
  .\scripts\bump-version.ps1 -Set 0.2.5     # set explicit semver
  ```
- **Direct `cargo-edit` CLI** (install once with `cargo install cargo-edit`):
  ```powershell
  cargo set-version --workspace --bump patch
  cargo set-version --workspace --bump minor
  cargo set-version --workspace --bump major
  cargo set-version --workspace 0.2.5
  ```
- Rebuild after bumping so the new version is embedded in the binary:
  ```powershell
  cargo build --release
  ```

## Verification & Commands

- Rust checks: `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --quiet`
- Apps Script checks: `node apps-script/selftest.js`
- Build & disk optimization: see [BUILDING.md](BUILDING.md)
