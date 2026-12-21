# Download, Batch and Update Managers

This document separates what is implemented in the starter from the contract a production implementation must meet. **Downloads use real HTTP transport** (`services/download.rs` + `services/download_backend.rs`): HTTPS-only URLs, `.part` staging, range resume, SHA-256 verification, bounded concurrency, persistent state. **Update checks use real network fetch** (`services/update.rs`): HTTPS manifest, Ed25519 signature verification, SemVer/channel/rollout gating, asset verification and installer planning. Batch work is still simulated. Lifecycle progress in the UI is still advanced by the 500 ms app tick.

## Implemented in this starter

### Download queue (`src/services/download.rs` + `src/services/download_backend.rs`)

- `DownloadQueue` (adapter) wraps the real `DownloadManager` with `enqueue(url)`, `set_max_concurrent(n)` (1..=4), `pause`, `resume`, `cancel`, `retry`, `clear_finished`.
- States: `Queued`, `Downloading`, `Paused`, `Completed`, `Failed`, `Canceled`.
- Real transport: HTTPS-only URL validation, filename sanitization (Windows reserved names), `.part` staging, range resume, SHA-256 verification, bounded concurrency, persistent `downloads_state.json` reconciled on startup.
- Demo URLs are still seeded by `AppView` for convenience; the Downloads screen supports adding a URL (+ optional SHA-256), changing concurrency, and per-job pause/resume/cancel/retry; clearing finished jobs is also available.

### Batch queue (`src/services/batch.rs`)

- `BatchQueue` with `enqueue(title)`, `set_max_concurrent(n)` (1..=4), `pause`, `resume`, `cancel`, `retry`, `fail`, `clear_finished`, `tick` (step 0.2 per tick so a job takes five ticks).
- Same state pattern as downloads: `Queued`, `Running`, `Paused`, `Completed`, `Canceled`, `Failed`.
- Work is simulated; nothing touches the filesystem or CPU.

### Update manager (`src/services/updates.rs`)

- SemVer `Version` parsing/ordering with prerelease detection; no string comparison.
- Stable channel rejects prereleases; beta channel accepts them; equal or older candidates never offer an update.
- `UpdateManager` enforces the typed lifecycle via a transition table:
  - `Idle -> Checking -> UpToDate | UpdateAvailable | CheckFailed`
  - `UpdateAvailable -> Deferred | Downloading | Checking`
  - `Deferred -> Downloading | Checking`
  - `Downloading -> Verifying | DownloadFailed`
  - `Verifying -> ReadyToInstall | VerificationFailed`
  - `ReadyToInstall -> WaitingForRestart`
  - `WaitingForRestart -> Installing -> Relaunching | InstallFailed`
  - Failure states can retry download or re-check; channel changes are locked while an update is active.
- Built-in `simulated_release(channel)`: stable `0.2.0` (26 MB), beta `0.3.0-beta.1` (31 MB); current version comes from `CARGO_PKG_VERSION` (0.1.0).
- Timed phases advance in `tick()`; `Relaunching` is a simulated phase and does not restart or replace the binary. Install requires explicit confirmation via the dialog.
- Settings hold `channel` (Stable/Beta), `auto_check_updates` and `auto_download_updates`; auto-download triggers once per check result when enabled, auto-check runs at startup when enabled.

## Production contract (not yet implemented)

### Download Manager

- Stream large files directly to disk; never buffer whole payloads in UI state.
- Bounded global and per-host concurrency.
- Show speed and ETA only when calculable.
- Use `.part` files in a managed staging directory.
- Resume only when the server supports byte ranges and validators (ETag/Last-Modified) still match.
- Verify SHA-256 before marking a trusted file complete.
- Sanitize filenames and defend against path traversal (the starter sanitizer is a minimum, not a full defense).
- Do not auto-execute downloaded files.
- Retain download history under an explicit policy.
- Keep user-selected files; cleanup applies only to app-owned partials/temporary data.

### Update provider contract

Implement providers behind a common Rust trait:
- GitHub Releases.
- Signed static JSON manifest on HTTPS hosting/CDN.
- Custom update server.
- User-selected local package.

The UI and update orchestration must not depend on the source provider.

### Manifest fields

`schema_version`, `application_id`, `channel`, `version`, `release_tag`, `published_at`, `minimum_supported_version`, `mandatory`, `rollout`, `notes`, and platform-specific `assets[]`.

Each asset should identify:
- OS and architecture.
- Package/installer format.
- HTTPS download URL.
- File size (when available).
- SHA-256.
- Detached signature or a signed manifest containing the asset digest.

### Trust model

- HTTPS transport is necessary but does not alone authenticate the publisher.
- A checksum fetched from the same untrusted endpoint as the file is not sufficient publisher authentication.
- Verify a signed manifest or cryptographic artifact signature using a trusted public key embedded in the app.
- Never embed the private signing key or a long-lived GitHub token.
- Validate app identity, OS, architecture, channel and size before install.
- Do not execute files automatically.

### Automatic policy defaults

- Optional delayed check at startup.
- Manual "Check now".
- Stable channel by default.
- Auto-download is opt-in.
- User confirmation before install by default.
- Bounded exponential backoff after errors.
- No repeated check loop.
- Show release notes and current/candidate versions.

### Installation safety

Never overwrite the currently running executable directly. Use a signed installer or tested platform helper. Check free disk space, close gracefully, preserve user data and provide recovery behavior on failure.

## GPUI integration

- GPUI views display state and progress; they do not own network streams.
- When adding real transport, let a background service own each task and cancellation token.
- Publish throttled progress snapshots to the view entity instead of an event per chunk.
- Keep the service state machines and their unit tests; swap the tick payload for real progress events.
