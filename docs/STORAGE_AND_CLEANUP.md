# Storage and Cleanup Policy

## Directory classes (`src/services/storage.rs`)

`AppPaths::resolve()` uses `directories::ProjectDirs::from("com", "TM", "TM-GPUI-Desktop-Template")`:

- Config: `<config_dir>` — `settings.json` (on Windows `%APPDATA%\TM\TM-GPUI-Desktop-Template\config`).
- Data: `<data_dir>` — user-owned app records.
- Cache: `<cache_dir>` — regenerable only, includes `temp/`.
- Temp: `<cache_dir>/temp` — files for a specific operation.
- Logs: `<data_local_dir>/logs` — rotating, bounded diagnostics (created on demand; no logger is wired yet).

`AppPaths::resolve()` only resolves paths; it does not create every directory. Each service/app startup calls `ensure_*` before first use.

## Implemented behavior

- `AppPaths::storage_usage()` scans each category and returns bytes/files/existence. `temp` is excluded from the cache count to avoid double counting. Symlinks are not traversed (they count as 0 bytes).
- `AppPaths::cleanup_preview()` is a dry run: it lists direct children of three app-owned, regenerable roots — cache (excluding temp), temp and logs — with bytes and file counts. It skips symlinks and entries it cannot stat.
- `AppPaths::cleanup_execute()` deletes only the direct children previewed in those roots. Each target is re-checked: symlinks are skipped, the canonical child must stay inside the canonical root, and errors are collected in the report. Cache cleanup skips the `temp` child; temp then cleans itself. Config and data directories are never cleanup targets.
- The UI exposes Storage in the sidebar slideover: usage table, "Preview cleanup" (dry run), then a confirmation dialog with the listed files/bytes before "Clean now". The cleanup report is shown afterwards.
- Settings JSON (`src/services/settings.rs`): missing file → defaults with no warning; corrupt/partial JSON → defaults (or missing fields filled via `#[serde(default)]`) with a warning toast on load; `save` sanitizes (clamps concurrency to 1..=4), writes a `.json.tmp` then renames over the target. Loading/saving is wired in `AppView::new` / `persist_settings`, with errors surfaced as toasts/status text.

## Hard rules

- Never store runtime output in the project source directory.
- Do not create empty directories before a feature needs them (app startup currently ensures all app dirs once).
- Keep build output in the project's gitignored `target/`; the scripts use it by default. Unit tests use `<project>/target/test-tmp` (gitignored) only because the local environment denied writes under the system temp folder.
- Never clear the global Cargo registry as routine cleanup.
- Do not delete user data, databases, downloads or projects through generic cleanup.
- Cleanup only canonical paths inside app-owned roots.
- Reject symlinks/reparse points that escape approved roots.
- Use dry-run, preview counts/bytes and report failures.
- Cache needs TTL and size quota; log files need rotation and retention. **Not implemented:** there is no TTL/quota policy or log rotation yet; cleanup is manual via the UI/API.

## Build output

Cargo writes to `<project>/target` (gitignored). `cargo xtask clean` (and legacy `scripts/clean.ps1` / `scripts/clean.sh`) resolve the directory, require it to be exactly `<project>/target`, then remove only that directory. They never touch the global Cargo registry/cache, source files, app data, downloads or other projects' outputs.
