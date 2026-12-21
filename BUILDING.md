# Building TM System Manager

## Prerequisites

- Rust stable toolchain (rustup).
- Visual Studio Build Tools with MSVC C++ toolchain (Windows).
- Windows SDK (Windows).

## Quick start

```powershell
cargo xtask doctor
cargo xtask dev
```

Or on Windows:

```powershell
.\\scripts\\dev.cmd
```

## Commands

```powershell
cargo xtask help
cargo xtask doctor
cargo xtask dev
cargo xtask build
cargo xtask build --release
cargo xtask clean
cargo xtask clean --dry-run
cargo xtask tailwind
cargo xtask icons
cargo xtask package
cargo xtask update-tool
cargo xtask ci
```

Windows `.cmd` wrappers are in `scripts/`.

## Output

- Cargo output: `target/`
- Release binary: `target/release/tm-system-manager.exe`
- Packages: `dist/`

## Cleaning

`cargo xtask clean` removes only `target/`. It never touches source, assets, app data, or downloads.

## Tailwind

This GPUI project does not use Tailwind. `cargo xtask tailwind` reports that Tailwind is not configured and does nothing else.

## Icons

Run `cargo xtask icons` to generate `assets/icons/icon.ico` and `assets/icons/icon.png` from `assets/icons/icon-source.png`.

## Packaging

Run `cargo xtask package` to build a portable ZIP in `dist/`. If Inno Setup (`ISCC.exe`) is available, an installer is also built.

## Code signing

Code signing is optional and not configured by default. Release artifacts are unsigned unless you configure signing separately. No secrets are stored in the repository.

## Troubleshooting

- If `cargo` is not in `PATH`, install Rust via rustup.
- No PowerShell Execution Policy change is required.
- Run `cargo xtask doctor` to check prerequisites.
```