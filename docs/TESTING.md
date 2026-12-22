# Testing and Acceptance

## Build and lint

```bash
cargo fmt --all -- --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests live next to the code (`#[cfg(test)] mod tests`) and run through the binary target (`cargo test`, not `cargo test --lib`). There are 33 unit tests (1 network test ignored) at the time of writing; see `BUILD_VERIFICATION.md` for the latest results.

Unit tests must not write to the system temp directory (it may be read-only in sandboxed environments); use `crate::services::scratch_dir(name)` under `<project>/target/test-tmp` (gitignored) or an in-memory state only.

## Automated coverage today

- Theme: Dark/Light explicit modes ignore OS appearance; System follows it; text contrast ordering.
- Widgets: byte formatting; char-safe truncation.
- Downloads: concurrency cap, queue promotion when concurrency increases, completion after ticks, pause/resume/cancel/retry/fail validity and invalid-action errors, URL validation and filename sanitizing.
- Batch: enqueue validation and concurrency, overall progress, pause/resume/cancel/retry, clear finished.
- Updates: SemVer parse/order, stable/beta channel gating, no downgrade, full happy path to `Relaunching`, failure paths retry/re-check, channel lock during active update, invalid transitions rejected.
- Resources: sample bounds/capacity, rolling statistics, minimum buffer size.
- Settings: missing file → defaults, partial JSON filled from defaults, corrupt file warning, save round-trip and clamping.
- Storage: path resolution has no side effects, usage scan excluding temp, dry-run preview vs execute only touching cache/temp/logs, cleanup no-op on missing dirs.

## Manual UI acceptance checklist (not automated)

- Window opens at 1280x820 with minimum 980x640; resizing below 1120px collapses the expanded sidebar to the icon rail and widens back above it; content padding shrinks and overlay widths stay inside the window; titlebar drag works (macOS/Linux).
- Sidebar navigation and `Ctrl/Cmd+1..6` switch all six screens; active item highlighted.
- Theme switch (System/Light/Dark) redraws immediately and persists to `settings.json`; light/dark persists after restart.
- Downloads: `Ctrl/Cmd+L` focuses URL input; invalid URL shows inline error; valid URL enqueues; concurrency selector changes active slots; pause/resume/cancel/retry buttons follow state rules; removing finished jobs works.
- Batch jobs tick to completion; pause/resume/cancel/retry work.
- Updates: Check now → Checking → UpdateAvailable/UpToDate; Defer, Download, Verify, confirm-install dialog, Installing → Relaunching (simulated); failure states rebuild. Auto-check toggle triggers a check on next launch; auto-download toggle starts download when an update is available.
- Resources: CPU/memory cards/chart update every second (demo values, labelled as such); storage slideover opens from sidebar, Preview cleanup shows entries, confirm dialog executes cleanup and shows report.
- Components: gpui-kit buttons/badges/cards/switches/checkboxes/alerts/tooltips/kbd, text input editing/selection/clipboard, dialog, slideover, popover, progress bars.
- Notifications: gpui-kit notification stack shows for async results and errors; changing a setting (theme, accent, switch, channel) saves silently with no notification; the Settings slideover Save closes silently.
- Dialog/slideover: backdrop click and `Esc` close; focus returns to root; inner clicks do not close. Note Tab can leave the overlay (no focus trap in GPUI 0.3.0).
- Popover closes on outside click.
- Notifications auto-dismiss after the gpui-kit default lifetime and can be dismissed.

## Resource and disk

- Cargo build output stays in the project's gitignored `target/` directory.
- Clean removes only `<project>/target` after verifying the resolved path and final directory name.
- Clean does not remove global Cargo caches or app data directories.
- `AppPaths::resolve()` does not create directories.
- Cache/log/temp TTL, size quotas and log rotation are **not implemented yet**; cleanup is manual through the Storage UI/API.

## Download/update production acceptance (not implemented yet)

- Resume validates server support and validators.
- Checksum mismatch fails verification.
- Invalid signature fails verification.
- Wrong app ID/platform/channel is rejected.
- No automatic execution of downloads.
- Update does not overwrite the running binary.
- Interrupted downloads recover or clean up according to policy.
