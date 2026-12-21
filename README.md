# TM System Manager

A standalone, runnable Rust desktop starter using **upstream GPUI from Zed**. This is a separate project: it does not depend on the TM Dioxus or TM Tauri templates.

## Why GPUI

GPUI is a GPU-accelerated Rust UI framework. Unlike Dioxus Desktop and Tauri, it does not render the app UI through a browser WebView/DOM. Views are Rust entities that produce GPUI element trees; changes are explicit and trigger redraw notifications.

GPUI is pre-1.0 and can introduce breaking API changes. This template pins GPUI and `gpui_platform` to `0.3.0`, commits `Cargo.lock`, and tracks Rust `stable` via `rust-toolchain.toml`. Re-check official docs and release notes before upgrading.

## Included

- A native GPUI window (`src/app.rs` `AppView`) with sidebar, header, content area and status bar.
- Six screens: Overview, Downloads, Updates, Resource Center, Settings and a Components showcase. Switch with `Ctrl+1..6` (`Cmd+1..6` on macOS).
- Dark, Light and System themes driven by `ThemeMode` and the platform appearance, saved to `<app config dir>/settings.json`.
- Interactive kit in `src/components/`: buttons, badges, cards, progress bars, switches, tabs/segmented controls, text input with selection/clipboard key bindings, modal dialog overlay, slideover, anchored popover, hover tooltip and toast stack.
- Command palette (`Ctrl/Cmd+K`) with search over screens and documents, a right-click context menu (Cut, Copy, Paste, Select all, Reload), and window state persistence (`window-state.json` stores position, size and maximized state).
- Application services in `src/services/`:
  - `download`: real HTTP download queue (queue/pause/resume/cancel/retry, URL validation, filename sanitizing, resume, SHA-256).
  - `task`: worker-thread task queue with bounded concurrency and cancellation.
  - `update`: real manifest fetch, Ed25519 verification, SemVer/channel/rollout gating and installer planning.
  - `resources`: rolling CPU/memory sample buffer with deterministic demo values (not real system telemetry).
  - `settings`: JSON load/save with defaults, corruption warnings and clamping.
  - `storage`: OS-aware app paths and guarded cleanup of cache/temp/logs (dry-run preview plus execute).
- 34 unit tests (1 network test ignored) covering the services, theme and widget helpers.
- Rust `xtask` build tasks plus Windows `.cmd` wrappers and Bash scripts for dev/check/build/clean.
- Explicit disk cleanup guard: clean scripts remove only the project's `target/` directory.
- Design and lifecycle notes in `docs/`.

## Important implementation status

This is a working starter template, not a production-ready app framework:

- **Task queue is real.** `services/task.rs` runs work on worker threads with bounded concurrency and cancellation.
- **Downloads and updates are real.** Downloads use HTTP with `.part` staging, resume, SHA-256 and bounded concurrency. Updates use manifest fetch, Ed25519 signature verification, SemVer ordering, channel gating, rollout gating and installer planning. Install runs the platform installer; no automatic relaunch is performed.
- **Resource Center samples are demo data.** CPU/memory curves come from deterministic formulas in `ResourceMonitor::collect_sample`, not OS probes. Core count is real.
- **i18n covers EN/VI.** All screen text, dialogs, toasts, notifications, titles, tooltips and component docs go through `src/i18n.rs`. Brand names, demo task titles and input placeholders stay as fixed strings.
- **Notifications** slide over from the bell, track unread count and per-item read state.
- **Window state is persisted** to `window-state.json` in the app config directory and restored at startup.
- **Local account is real.** `services/account.rs` stores one account per device in `<data>/account.json` with a random salt and SHA-256 password hash. The Account slideover supports register, sign in, profile edit, password change and sign out. It is local-only: no server or network authentication is included.
- **Modal overlays are not fully accessible.** Dialog/slideover close on backdrop click, the Close/Cancel buttons and `Escape`; focus is returned to the root on close. GPUI 0.3.0 has no focus-trap API, so Tab can move outside the overlay. Only some controls carry `role`/selected semantics. Do not treat this as WCAG-complete.
- **Settings persistence and storage cleanup are real filesystem operations** under the OS app directories, covered by unit tests. Cleanup skips symlinks, checks canonical containment in app-owned roots and never touches config, data or downloads.
- **Custom titlebar follows the Dioxus layout:** 42px theme-aware bar on every platform with brand/version, Search, Notifications (unread badge), Settings and Account actions, maximize/restore icon switching, window controls and a right-click context menu (Minimize / Maximize or Restore / Close). The Settings slideover opens from the titlebar gear. macOS keeps native traffic-light buttons; Windows hides the native titlebar via `appears_transparent: true`; Linux uses client-side decorations.
- **Settings parity:** the Settings slideover (titlebar gear) covers appearance, language, channel, concurrency, auto update toggles, sidebar mode, accent, corner radius and cache/log limits, with Cancel (restores the values from when the panel opened) and Save buttons. The Updates screen has a Check settings card for provider (GitHub Releases or signed manifest), repository, manifest URL, trusted Ed25519 public key with validation and Ask before installing.
- **Icon pack:** `src/components/icons.rs` embeds 44 Lucide icons as SVG markup from `dioxus-icons`; icons paint through `gpui::svg()` and take their color from the active theme and accent color. Used in the titlebar, sidebar navigation and footer, header and main action buttons.
- **Verified on Windows only** (see `docs/BUILD_VERIFICATION.md`). macOS and Linux paths compile behind `cfg` but have not been runtime-tested here.

## Requirements

### Windows
- Latest stable Rust via rustup (`rustup update stable`). Upstream GPUI is pre-1.0 and does not promise a fixed MSRV.
- Visual Studio Build Tools with the MSVC C++ toolchain.
- Windows SDK.
- PowerShell 7 recommended (Windows PowerShell 5.1 should also work with the scripts).

### macOS
- Xcode and Command Line Tools.
- `xcode-select --install`, then open Xcode once and accept required components.

### Linux (Ubuntu/Debian example)
```bash
sudo apt-get update
sudo apt-get install -y \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-dev libxcb-shape0-dev libxcb-xfixes0-dev libfontconfig-dev
```
The platform crate enables `font-kit`, `wayland`, and `x11` as recommended by the upstream installation guide. Windows can keep these features enabled; Linux and FreeBSD need at least one window backend. Other distributions need equivalent development packages.

## Run

### Windows (cmd wrappers)
```powershell
.\scripts\dev.cmd
```

Or directly:
```powershell
cargo xtask doctor
cargo xtask dev
```

### macOS / Linux
```bash
chmod +x scripts/*.sh
./scripts/dev.sh
```

## Build Release

```powershell
.\scripts\build.cmd
```

or:

```bash
cargo xtask build --release
```

or:

```bash
./scripts/build.sh
```

Release binary output is `target/release/tm-system-manager.exe` (or the platform equivalent) inside the project. Copy only the required executable and explicitly bundled assets into a separate packaging directory.

## Build output

Cargo writes to `target/` inside the project (gitignored). `cargo xtask clean` (and legacy `scripts/clean.ps1` / `scripts/clean.sh`) remove only that directory after verifying it resolves to `<project>/target`. They do **not** delete the Cargo registry/cache, source files, user data, downloads, app data or other projects' build outputs.

## Useful commands

```bash
cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
```

Unit tests create scratch files under `target/test-tmp/` (gitignored) so they do not depend on write access to the system temp directory.

## Build system

This project uses the Rust native build system: Cargo plus an `xtask` crate.

```powershell
cargo xtask doctor
cargo xtask dev
cargo xtask build
cargo xtask clean
cargo xtask icons
cargo xtask package
cargo xtask update-tool
cargo xtask ci
```

Windows `.cmd` wrappers in `scripts/` call the same commands. No PowerShell Execution Policy change is required.

## Keybindings

| Context | Keys | Action |
|---|---|---|
| App | `F5` | Refresh current screen / run demo refresh |
| App | `Esc` | Close the open dialog or slideover |
| App | `Ctrl/Cmd + 1..6` | Jump to Overview, Downloads, Updates, Resources, Settings, Components |
| App | `Ctrl/Cmd + L` | Focus the download URL input |
| App | `Ctrl/Cmd + K` | Open the command palette |
| App | Right click | Open the context menu |
| TextInput | arrows, `Home`, `End`, `Shift+Left/Right`, `Backspace`, `Delete` | Cursor, selection and editing |
| TextInput | `Ctrl/Cmd + A/C/V/X` | Select all, copy, paste, cut |
| TextInput | `Ctrl/Cmd + Alt + Space` | Character palette |

## Project structure

```text
tm-system-manager/
├── Cargo.toml / Cargo.lock / rust-toolchain.toml
├── src/
│   ├── main.rs              # Keybindings, window options, app startup
│   ├── app.rs               # AppView: shell, screens, overlays, tick loop
│   ├── components/          # theme, widgets, input, dialog, slideover, popover,
│   │                        # tooltip, toast, card, titlebar
│   └── services/            # settings, storage, window_state, download, task,
│                            # update, updates, resources, trusted_key
├── scripts/                 # dev/check/build/clean for PowerShell and Bash
├── docs/                    # architecture, design system, platform and lifecycle notes
└── .gitignore
```

## Official references

- GPUI upstream: https://github.com/zed-industries/gpui
- GPUI docs: https://docs.rs/gpui/latest/gpui/
- GPUI platform crate: https://docs.rs/gpui_platform/latest/gpui_platform/
- GPUI getting started: https://gpui.rs/docs/
