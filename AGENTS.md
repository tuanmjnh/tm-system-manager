# Working on GPUI

These are traps that past changes fell into. For how GPUI works, read the code
and `docs/`. For what we merge, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Public API and backends

- Implement a platform capability on every backend, or say in the PR which
  backends are left out and why. Say which platforms you did not test.
- When a bug lives in a dependency (wgpu, Swash, cosmic-text, ...), fix or
  report it upstream rather than working around it in GPUI. If GPUI needs a
  workaround until the upstream fix ships, link the upstream issue next to it.
- When renaming or removing public API, keep a deprecated alias for one
  release so applications can migrate. Every deprecation must specify
  `#[deprecated(since = "X.Y.Z", note = "use … instead")]`. Use the first
  release that ships the deprecation, not the removal version. For unreleased
  changes, use the planned next version and verify it at release time.
- Put platform-specific helpers in the platform crate, not in `gpui`.
- Add a [release note fragment](release_notes/README.md) for breaking changes,
  noteworthy new features, observable behavior changes and bug fixes, or
  changes to platform support or system requirements. Skip minor API additions
  unless they give applications a noteworthy new capability. Include nontrivial
  migration steps in the same fragment. Run `./script/release-notes check`.

## Platform backends

- When changing platform behavior, build or test on the affected target. A
  macOS workspace build can compile an empty Linux or Windows backend without
  checking the code you changed. Check `x11` and `wayland` independently when
  touching Linux feature gates.
- Never update `App` or a window synchronously from an OS callback. Win32 and
  AppKit re-enter window procedures and delegates while GPUI is already
  updating, which panics with a double borrow or deadlocks. Defer the work to
  the foreground executor.
- Don't make blocking OS calls on the foreground thread: XPC and notification
  services, modal dialogs, the credential store, and system font refreshes.
- Run work on GPUI's executors, not on threads from `std::thread`. Work that
  needs a thread of its own, such as blocking calls into a COM apartment, goes
  on `BackgroundExecutor::dedicated().name(..).spawn(..)`,
  which the test scheduler can drive.
- When code must pick an implementation for every target, write one
  `cfg_select!` with a `_` arm for the rest, not a run of `#[cfg]` blocks
  closed by a hand-written `not(any(...))`. `cfg_select!` takes the first
  matching arm, so adding a platform can't leave a target matching two blocks
  or none.
- Backends differ in which callbacks fire and when (for example, Wayland does
  not send a resize callback for every configure). Check each backend instead
  of assuming another backend's ordering.

## Unsafe code and FFI

- Don't trust OS nullability annotations. AppKit and Win32 APIs documented as
  non-null do return null; check before use.
- Memory passed to the OS by pointer must outlive every use the OS can make of
  it, not only the call.
- Structs shared with shaders must match the shader's layout on Metal, HLSL and
  WGSL, with no implicit padding.
- Write a `SAFETY` comment for each `unsafe` block. Don't mark a function
  `unsafe fn` only because its body contains `unsafe`.

## Rendering and caching

- Anything that changes what a cached view paints, such as inherited opacity,
  must be part of its reuse key and must be available in prepaint, where reuse
  is decided.
- Frame buffers that cached views index by recorded ranges are append-only.
  Removing or reordering entries makes reused ranges point at the wrong data.
- Atlas and texture lookups can miss after eviction or device loss. Handle the
  `None` instead of unwrapping.
- Callbacks and tasks stored on an entity capture `WeakEntity`, not `Entity`,
  so they don't keep it alive.

## Types and matching

- Match every variant of enums GPUI owns, especially ones each backend
  handles (events, cursor styles, window states). A `_` arm hides a new
  variant from the backends that need to handle it. Wildcards are fine on
  integers, strings, OS constants and other crates' enums.
- In `PartialEq`, `Hash`, and cache or reuse keys written by hand,
  destructure the struct (`let Foo { a, b, c } = self;`) so that adding a
  field fails to compile instead of leaving a stale cache.
- Don't pass identifiers or keys as bare `String`/`SharedString`; give them a
  newtype. Prefer an enum to a `bool` parameter when call sites would read
  as `foo(true, false)`.
- Parse platform and FFI input into precise types at the boundary rather
  than checking it and passing the raw value on.

## Tests and benchmarks

- Prefer [shared platform tests](CONTRIBUTING.md#where-to-put-tests) for
  behavior implemented by multiple backends, even when fixing only one.
  Use the same inputs and assertions against each real implementation in
  `crates/gpui_platform/tests/`, as in `text_system.rs`. Keep only private
  implementation details and platform-specific guarantees in backend tests.
- Put `#[cfg(test)]` modules at the end of the file, after all non-test code,
  not between the items they test.
- When fixing a bug, write the regression test first and confirm it fails, then
  make the fix and confirm the test passes. Drive the real event sequence rather
  than calling the fixed function directly.
- A new test that passes has not yet shown that it checks anything. Break the
  code it covers by hand (invert a condition, drop a call, return early), watch
  the test fail, then revert. If it still passes, it is not exercising the
  branch you meant it to.
- In GPUI tests that drive `run_until_parked()`, use
  `cx.background_executor().timer(duration)` rather than `async_io::Timer::after` or `smol::Timer::after`.
  The test dispatcher needs to see the timer to advance the task.
- Use `cx.is_test()` for behavior that must differ under tests, not
  `cfg(feature = "test-support")`: applications may compile `test-support` into
  production builds. Gate test-only helpers with
  `cfg(any(test, feature = "test-support"))`.
- Never assert wall-clock durations in tests, and never sleep in a test to wait
  for, order or make time pass for other work. Wait on a channel, barrier or
  task, and advance the test scheduler's clock. Sleep only when real elapsed
  time is the behavior under test, such as a timeout or a profiler measuring a
  slow poll, and then assert only lower bounds, which a sleep always meets.
- Keep performance benchmarks on `bench-support`, not `test-support`. The
  deterministic test scheduler is not representative of the platform executor.
- The `gpui-test` and `gpui-bench` skills serve both work in this repository
  and applications built on GPUI, so keep details that only apply here out of
  them. Benchmark specifics for this repository go in
  `gpui-bench-contributing`, which agents load alongside `gpui-bench` here.
- `SCHEDULER_NONINTERACTIVE=1` suppresses the seed progress output of
  `gpui_scheduler::TestScheduler::many` in the `gpui_scheduler` crate's own
  tests. It does not affect `#[gpui::test]`.
- The browser gallery in `crates/gpui_platform_web/examples/hello_web` has its own Cargo
  workspace and toolchain. Test it from that directory; root workspace tests
  do not build or run the gallery.
- The gallery and `website/demos/counter` don't commit a `Cargo.lock`.
  `script/sync-lockfile <dir>` derives one from the root lockfile, so update
  only the root `Cargo.lock` when dependencies change.

---

## TM System Manager Conventions & Gotchas

### Popover / `⋮` & Right-Click Context Menus (`src/components/dropdown_menu.rs`)

- **Always anchor `⋮` menus to the button, never the row.** Wrap the trigger
  button in `let mut more_wrap = div().relative().child(more_btn);` and attach
  `deferred(dropdown_menu::anchored_at(pos).child(panel)).with_priority(800)` to
  `more_wrap`. Attaching it to a full-width row/card misaligns the popover when
  `pos` is `None`.
- Always reuse `dropdown_menu::anchored_at(pos)` (uses
  `.snap_to_window_with_margin(px(8.))` so menus never clip window edges); do
  not duplicate inline `anchored()` blocks in screens.
- For **right-click**, store `Some(event.position)` in `*_menu_pos`, clear all
  other modules' `*_open_menu`/`*_menu_pos` flags, and call
  `cx.stop_propagation()`. For **`⋮` button click**, reset `*_menu_pos = None`.
- `dropdown_menu::menu_item(id, label, color, &theme, on_click)` returns
  `AnyElement` directly (do not chain `.child()` / `.on_click()` on it).
- Register every `*_open_menu` / `*_menu_pos` pair in **both**:
  1. `click_away_backdrop` (priority `799`)
  2. `close_top_overlay` (`Escape`)
- Stop propagation on `MouseButton::Left` inside the popover panel so clicking
  a menu item does not get dismissed by the backdrop first.
- Never clear `*_open_menu` inside `render()`.
- Use `Icon::Ellipsis` for the `⋮` button (`Icon::MoreHorizontal` does not exist).

### Dynamic Height & Inner Scroll on List Pages

- Keep `page_header` and compact status strips fixed at the top; wrap list
  bodies in:
  `div().id("...").w_full().max_h(px((self.viewport_height - OFFSET).max(240.0))).overflow_y_scroll()`
  - `app_manager_screen`: `OFFSET = 305.0`
  - `data_manager_screen`, `windows_care_screen`, `license_center_screen`: `OFFSET = 235.0`
- Always assign `.id(...)` before `.overflow_y_scroll()`.

### Loading & Busy States (2-Tier Pattern — Never Block Whole App)

- **Do NOT add a full-window blocking loading overlay** for normal async
  actions. Multi-module desktop apps must let users switch tabs, view logs, or
  manage other modules while background work runs.
- **Tier 1 — Per-button / per-row disable + spinner (default):** Use
  `widgets::loading_button(id, label, loading_label, busy, &theme)` or
  `widgets::secondary_loading_button(...)` to disable only the triggering
  action and guard duplicate runs with `*_busy` flags.
- **Tier 2 — Scoped overlay (conflicting bulk/destructive ops only):** Mount
  `widgets::scoped_loading_overlay(label, &theme)` inside a tight `relative()`
  card, tab panel, or modal (e.g. batch tweak preset, DB restore/sync
  `--drop`, OTP/2FA submit) — never over the sidebar or entire window.
- **Status bar visibility:** Surface active background work via
  `widgets::activity_pill(label, &theme)` in `layout::status_bar` so users see
  running jobs even after switching modules.

### Slideovers, Modals & Confirm Dialogs

- Put sticky tab switchers and destructive bulk actions (e.g. `Đóng toàn bộ`,
  `Xóa lịch sử`) in `slideover_footer`, not inside the scrollable body.
- Require a `destructive` confirm dialog (`DialogKind` + `open_confirm_dialog`)
  for deleting DB profiles / MongoDB pairs, cleaning Windows targets, stopping
  all processes, or clearing history.
- Keep `DialogKind` `Copy`: store pending IDs/paths on `AppView` instead of
  inside enum variants.

### Persistence (`settings.json` & module JSON files)

- Shared UI preferences (including `preferred_shell`, `quick_launch_as_admin`)
  live in `Settings` with `#[serde(default)]` and save to `settings.json`.
- Module configs: `app-manager-workspace.json`, `app-deploy-configs.json`,
  `app-running-procs.json`, `data-manager-backup.json`,
  `data-manager-profiles.json`, `mongo-projects.json`,
  `license-center-config.json`, `ytdlp-config.json`, `ytdlp-history.json`,
  `window-state.json`.
- Never persist `TM_PIN` or plaintext DB passwords to disk.

### Windows Shell, Paths & Processes

- Explorer folder opens (`open_folder`, `open_target_folder`): strip `\\?\`,
  replace `/` with `\`, and invoke `explorer.exe` with
  `.raw_arg(format!("\"{cleaned}\""))`.
- PowerShell log tail windows: force UTF-8 console encoding and
  `Get-Content -Encoding UTF8` via `crate::services::shell::resolve_shell(...)`.
- App Manager tracks `active_dev_run` and `active_prod_run` independently; kill
  trees via `kill_process_tree` (`taskkill /T /F`).

### Apps Script, `clasp` & Public Repo Safety

- Never bundle `yt-dlp.exe`, `ffmpeg.exe`, or `ffprobe.exe`.
- Never commit `apps-script/.clasp.json` or `apps-script/deploy.local.json`
  (keep both gitignored; commit only `.example` templates).
- `apps-script/.claspignore` is a strict allowlist (`**/**`,
  `!Windows&OfficeLicenseManagement.js`, `!appsscript.json`).
- Deploy via `.\apps-script\deploy.ps1 -Message "..."` (updates the existing
  versioned deployment, keeping the `/exec` URL intact). Do not run `clasp pull`
  over local edits. Do not delete `@HEAD`.
- PowerShell dist scripts (`powershell/dist/Check-License.ps1`,
  `TM-WinCare-AIO.ps1`) declare `$global:TM_WEB_APP_URL` and related URLs at the
  top of each file. Remember `irm ... | iex` loads from GitHub `main`, so local
  edits only take effect after commit + push.

### Verification Before Finishing

- Rust changes:
  `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --quiet && cargo build --release`
- Apps Script changes:
  `node apps-script/selftest.js`
- PowerShell script changes: parse-check with
  `[System.Management.Automation.Language.Parser]::ParseFile(...)`.
