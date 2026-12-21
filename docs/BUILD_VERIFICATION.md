# Build Verification Report

**Verification date:** 2026-12-18
**Platform:** Windows x86_64-pc-windows-msvc, PowerShell 7, rustc/cargo 1.100.1 stable, Cargo target directory `<project>/target`.

## Passed on this machine

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass (exit 0) |
| `cargo check --all-targets` | Pass, no warnings |
| `cargo clippy --all-targets -- -D warnings` | Pass, no warnings |
| `cargo test` | Pass: 33 passed, 0 failed, 1 ignored |
| `cargo build` (debug) | Pass |
| Launch built executable | Process started, created visible window titled `TM GPUI Desktop`, `Responding = True` after 4 s; stopped cleanly |

Unit tests cover: theme mode/appearance mapping, widget formatting and char-safe truncation, batch queue state rules and tick completion, download queue concurrency/state/URL validation/tick completion, update SemVer/ordering/channel gating/full lifecycle/failure retry/invalid transitions, resource sample bounds/statistics/capacity, settings load/save/partial/corrupt/clamping, storage usage scanning and guarded cleanup preview/execute.

Note: the test scratch directory lives under `<project>/target/test-tmp/` because the local session denied creating directories in the system temp folder. `target/` is gitignored.

## Not performed

- No manual click-through test of every screen, dialog, slideover, popover, tooltip, toast or keyboard shortcut.
- No visual/DPI/multi-monitor/resize/fullscreen verification.
- macOS and Linux custom titlebar paths were not compiled or run on those OSes.
- Release build (`--release`) and packaging (portable ZIP + Inno installer) were exercised via `cargo xtask package`.
- Batch work is still simulated; download transport and update fetch/verify/install are real but were not exercised end-to-end against a live server in this verification.
- No automated GPUI UI tests exist (only pure service/component logic tests).

Do not treat this template as production-verified until the platform acceptance checklist in `TESTING.md` passes on the actual target machine(s).
