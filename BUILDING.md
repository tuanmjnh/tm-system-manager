# Building TM System Manager

## Prerequisites

- Rust stable toolchain (`rustup`).
- Visual Studio Build Tools with MSVC C++ toolchain (Windows).
- Windows SDK (Windows).
- External media tools (`yt-dlp.exe`, `ffmpeg.exe`, `ffprobe.exe`) are **not** bundled into the binary; download or configure them directly inside the app under **YouTube → yt-dlp Tools**.

## Daily Dev Workflow

```powershell
# Fast syntax/type check while editing
cargo check --workspace

# Run the desktop app (debug, incremental)
cargo run

# Auto-restart on file save (optional: cargo install cargo-watch)
cargo watch -x "run -p tm-system-manager"

# Quality gates
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --quiet
```

## Disk Size Optimization

`Cargo.toml` is configured to keep `target/debug` small while preserving line numbers on crash:

```toml
[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
debug = false
```

Safe cleanup commands:

```powershell
# Remove only debug artifacts while keeping target/release/tm-system-manager.exe
Remove-Item -Recurse -Force target\debug

# Remove the entire target/ directory
cargo clean
```

## Release Build

```powershell
cargo build --release
```

Output: `target/release/tm-system-manager.exe` (Windows release launches without a console window).
