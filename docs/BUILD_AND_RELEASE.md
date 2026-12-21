# Build and Release

## Current baseline

- Rust edition: 2021.
- Rust toolchain: `stable` via `rust-toolchain.toml` (verified locally with rustc/cargo 1.100.1; upstream GPUI does not promise a fixed MSRV).
- GPUI: `=0.3.0`.
- GPUI platform: `=0.3.0` with `font-kit`, `wayland`, `x11` features.
- Native GPU rendering through the GPUI platform backend (D3D11 on Windows).
- Windows Release uses `windows_subsystem = "windows"` so no attached console appears.
- `Cargo.lock` is committed for repeatable builds.

## Clean build

1. Install target platform prerequisites.
2. Run `cargo xtask doctor`.
3. Run `cargo xtask ci` (`cargo fmt --check`, `cargo check`, `cargo clippy`, `cargo test`).
4. Run `cargo xtask build --release`.
5. Run `cargo test` (build output and test scratch files stay under the project's `target/` directory).
5. Test the executable on the same platform.
6. Sign and package only after OS-specific window behavior passes tests.
7. Use `cargo xtask icons` to generate `assets/icons/icon.ico` and `assets/icons/icon.png`.
8. Use `cargo xtask package` to create portable/installer artifacts under `dist/`.
9. Windows `.cmd` wrappers are available in `scripts/` (`dev.cmd`, `build.cmd`, etc.).

## Release profile

```toml
[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
strip = "symbols"
debug = 0
incremental = false
```

The profile is a starting point, not a universal optimum. Benchmark startup time, input latency, GPU rendering, binary size and memory with the actual application. Keep symbols separately if crash diagnostics require them.

## Artifact hygiene

- Do not ship Cargo target output, source maps, local logs, cache, temp, or test data.
- Package only the binary and assets required by the application.
- Generate checksums and signed release metadata for updates.
- Never ship signing secrets.
- Update shipping is partially implemented: manifest fetch, signature verification and installer planning are real; the in-app lifecycle still mirrors a simulated state machine for progress display.
