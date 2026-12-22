# TM System Manager

Unified native Windows desktop application built with **Rust + GPUI 0.3.0** (no WebView, no HTML/CSS, square/borderless Linear Flat Bento design, Dark / Light / System themes, EN / VI).

## Modules

| Group | Module | Status & Key Capabilities |
|---|---|---|
| **Home** | **Overview** | Unified workspace snapshot and background tasks |
| **Management** | **App Manager** | Reuses `tm-domain`, `tm-platform`, `tm-core`; reads real `registry.json`/`settings.json`, local TCP port probes (`3000`, `5173`, `5432`, `8080`), **Run Doctor** |
| **Management** | **Data Manager** | Provider catalog (`postgresql`, `mysql`, `mongodb`, `sqlite`, `rest`), read-only `UDMT` status, **bundled SQLite adapter** (`rusqlite`: table list, row counts, `PRAGMA table_info`, 100-row preview, JSONL export + SHA-256) |
| **Management** | **Windows Care** | Non-elevated read-only host facts + 8-item cleanup catalog preview (Windows + AI/Dev caches) + bounded folder size scanner |
| **Management** | **License Center** | Read-only Windows edition/version/build and installed Office / Microsoft 365 inventory, masked identifiers, legitimate guidance (no bypass) |
| **Media & Files** | **YouTube** | Multi-line `TextArea` batch URL input (auto-scroll + visible scrollbar), formats (`Best V+A`, `Best Auto`, `Best Video`, `MP3`, `1080p`, `720p`), single-URL real format probing (`yt-dlp -J`), **1–10 threads**, queue with live `%` progress, persistent JSON history, and **yt-dlp Tools** slideover to configure path/folder and download/update `yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe` (not bundled, live `%` progress, explicit user click only) |
| **Media & Files** | **File Downloads** | Shared HTTPS download queue with resume, retry, and SHA-256 verification |
| **Media & Files** | **Resources** | Resource monitoring and app-owned storage cleanup |
| **App** | **Settings** | Theme, language, appearance, account, and app Updates (at the bottom of the Settings slideover) |

## Design Pattern

Every main module keeps its primary page clean and focused on core operations. Per-module paths, versions, tool downloads, and policies live inside each module's header **Settings / Tools slideover**.

## Commands

See [BUILDING.md](BUILDING.md) for prerequisites, dev workflow, disk optimization, and release build commands.
