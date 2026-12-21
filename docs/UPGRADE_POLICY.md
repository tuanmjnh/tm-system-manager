# GPUI Upgrade Policy

GPUI is pre-1.0. Breaking changes may occur between releases.

Current pins:
- `gpui = "=0.3.0"`
- `gpui_platform = { version = "=0.3.0", features = ["font-kit", "wayland", "x11"] }`
- `Cargo.lock` is committed.

For every upgrade:
1. Read GPUI and `gpui_platform` release notes.
2. Update both dependencies together (exact `=` versions).
3. Review the MSRV and system dependency matrix; `rust-toolchain.toml` tracks `stable`, so record the rustc version used for verification.
4. Build on Windows, macOS, Linux X11 and Linux Wayland targets that the app claims to support.
5. Recheck window/titlebar behavior, key binding/context APIs, focus handling and element API changes.
6. Run `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, launch the app, and repeat the manual checklist in `TESTING.md`.
7. Regenerate `Cargo.lock`, update `BUILD_VERIFICATION.md`, `README.md` pins and any doc that describes API behavior; only then merge.

Do not use wildcard dependencies or floating Git branches in release builds. If using Git dependencies for unreleased fixes, pin an immutable commit hash.

Known GPUI 0.3.0 constraints that affect this template:
- `actions!(ns, [...])` defines action structs directly in the current module (no nested module named `ns`).
- There is no modal focus-trap API; overlays rely on backdrop click, buttons and an `App`-context `Escape` binding.
- `Window::start_window_move()` is documented for macOS/Linux; Windows uses a custom titlebar via `appears_transparent: true` and `WindowControlArea`.
- `WindowOptions::app_owns_titlebar_drag` is consumed by the macOS backend only.
