# TM System Manager

Unified native Windows desktop application built with **Rust + GPUI 0.3.0** (no WebView, no HTML/CSS, square/borderless Linear Flat Bento design, Dark / Light / System themes, EN / VI).

## Modules

| Group | Module | Status & Key Capabilities |
|---|---|---|
| **Home** | **Overview** | Unified workspace snapshot and background tasks |
| **Management** | **App Manager** | Reuses `tm-domain`, `tm-platform`, `tm-core`; reads real `registry.json`/`settings.json`, **Workspace Discovery** (`Scan folder`), local TCP port probes (`3000`, `5173`, `5432`, `8080`), **Run Doctor**, background refresh, and `PortConflict` settings slideover (`NextFree` / `AskOverride`) |
| **Management** | **Data Manager** | Provider catalog (`postgresql`, `mysql`, `mongodb`, `sqlite`, `rest`), read-only `UDMT` status, **bundled SQLite adapter** (`rusqlite`: table list, row counts, `PRAGMA table_info`, 100-row preview, JSONL export + SHA-256) |
| **Management** | **Windows Care** | Non-elevated read-only host facts, 8-item cleanup catalog preview with real bounded folder sizes + Windows `SHQueryRecycleBinW` Recycle Bin size + total reclaimable estimate, **Quick Launch (PowerShell)** (`get.ps1 \| iex` & Cloudflare `1.1.1.1` DoH fallback) with optional Admin (UAC) toggle & confirm dialog, background refresh |
| **Management** | **License Center** | Read-only Windows edition/version/build, installed Office / Microsoft 365 inventory, hardware metadata (`BIOS` / `MachineGuid`), **Quick Launch (PowerShell)** (`Check-License.ps1 \| iex`) with optional Admin (UAC) toggle, and optional **Google Apps Script Sync** in slideover (blank/disabled by default, schema v2, masked inventory only, never full keys) |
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

## Verification & Commands

- Rust checks: `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --quiet`
- Apps Script checks: `node apps-script/selftest.js`
- Build & disk optimization: see [BUILDING.md](BUILDING.md)
