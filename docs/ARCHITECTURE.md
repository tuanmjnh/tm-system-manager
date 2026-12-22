# Architecture

## Framework and component library

This app is built on **gpui-kit 1.1.0** (`gpui-kit = "1.1.0"`), the application-facing facade over GPUI 0.3.0, `gpui-base`, `gpui-component` and `gpui-kit-assets`. The app aliases the facade as `gpui` (`extern crate gpui_kit as gpui;` in `src/main.rs`), so all GPUI types and macros resolve through the kit and no second GPUI copy can enter the build.

- `gpui_kit::application()` + `.with_assets(gpui_kit::assets::AllAssets)` starts the platform with the full Lucide icon catalog (the default `Assets` bundle only holds the icons kit components use).
- `gpui_kit::init(cx)` initializes theme, assets and component state (including the component `Root`).
- `gpui_kit::open_window(...)` wraps `AppView` in the kit `Root`, which hosts notifications, dialogs and sheets.
- GPUI is a native GPU-accelerated UI framework, not an HTML/CSS/WebView shell. It uses Rust entities for retained application state and builds an element tree for each render.

## Layers

```text
GPUI View Layer
  AppView (src/app.rs)
    - Sidebar navigation, titlebar, status bar, content scroll area
    - Screens: Overview, Downloads, Updates, Resources, Settings, Components
    - Modules (src/modules/): App Manager, Data Manager, Windows Care, License Center, YouTube (yt-dlp)
    - Overlay state: dialogs, slideovers, popover, command palette, context/title menus
    - Responsive state: viewport width drives sidebar, padding and width caps
  Adapters (src/components/) + layout (src/layout/)
    - theme      app palette + sync_kit() mirrors tokens into gpui-kit Theme
    - widgets    app helpers over gpui-kit Button, Switch, Checkbox
    - alert      adapter over gpui-kit Alert
    - tooltip    GPUI .tooltip() wired to gpui-kit Tooltip
    - kbd        adapter over gpui-kit Kbd
    - icons      semantic Icon enum mapped to gpui-kit IconName
    - input      app TextInput entity (selection, clipboard, IME, actions)
    - dialog / slideover / modal / popover / overlay: app-owned overlays using kit primitives
    - titlebar / sidebar_menu / grid_list / tree_menu / markdown / form / card / ...
       |
Application Services (src/services/)
  settings   JSON persistence, defaults, clamping
  storage    OS app paths, usage scan, guarded cleanup
  downloads  real HTTP download queue (resume, SHA-256, bounded concurrency)
  task       real worker-thread task queue (TaskManager)
  updates    real manifest fetch, Ed25519 verification, SemVer/channel/rollout, installer planning
  resources  rolling CPU/memory buffer (deterministic demo values)
  i18n       EN/VI translation table (src/i18n.rs)
       |
Platform + Persistence
  gpui-kit (gpui, gpui-base, gpui-component, assets)
  directories (OS config/data/cache/log paths)
  std::fs (settings.json, cache/temp/logs cleanup)
```

SQLite and a separate async runtime are intentionally not included; add them only when an app needs them.

## App shell

- `AppView` is the single GPUI `Entity` created per window in `src/main.rs`.
- `AppView::new` loads settings (or defaults with a warning notification), resolves app paths, seeds the demo download and batch queues, starts the update manager and resource monitor, observes window bounds and appearance, and spawns a 500 ms timer task that calls `on_tick` via a weak entity handle.
- `on_tick` advances download/batch simulations, ticks the update state machine, and collects a resource sample every second (every second tick). `cx.notify()` triggers a redraw.
- `AppView::render` emits pending user notifications through `window.push_notification(...)` as gpui-kit `Notification` items. These are shown by the kit `Root`; the app does not draw its own toast stack.
- Overlays (dialog, slideover, doc modal, popover, command palette, context/title menus) remain `deferred(...).absolute()` layers rendered at the root of `AppView::render`. Backdrop clicks and the `Escape` binding (context `"App"`) close them; inner cards call `cx.stop_propagation()`.
- Downloads focus input via `FocusDownloadInput` (`Ctrl/Cmd+L`); the input uses key context `"TextInput"` and component actions defined in `src/components/input.rs`.

## Responsive layout

- `AppView::viewport_width` stores the last window viewport width. `observe_window_bounds` updates it on every resize (and still persists window state when app paths are available).
- Breakpoint `COMPACT_WIDTH = 1120`: an `Expanded` sidebar falls back to the 64px icon rail; the titlebar brand region narrows to match. The user setting is not modified; widening the window restores the expanded sidebar.
- Content padding: 24px at wide widths, 18px below 1120px, 14px below 900px.
- Window minimum size is 980x640 so the compact layout is reachable.
- Overlays adapt to narrow windows: dialog `max_w(relative(0.92))`, slideover 420px capped at `relative(0.94)`, doc modal and command palette capped relative to the window. Bento rows wrap with `flex_wrap` and smaller minimum widths.
- Long text uses `min_w(0)` + `truncate()` in the titlebar, sidebar, page headers and status bar so labels never push controls off screen or overlap.

## Notifications and feedback policy

- Use gpui-kit `Notification` for **user-requested or asynchronous outcomes that happen out of sight**: settings load failure, update check/download/install results, cleanup results that complete after a dialog closes, account actions, and storage errors.
- Do **not** notify for direct, already-visible UI state changes: selecting a theme, accent, style, radius, opacity, sidebar mode, update channel, provider, or toggling a switch. These save silently; the changed control is the feedback.
- `settings.save` failures surface through `settings_error` text, not a notification per save.
- The Settings slideover closes silently after Save; the demo Components screen still has buttons that push sample notifications on purpose.

## Key conventions

- Keep long-lived UI state in GPUI `Entity` views.
- Call `cx.notify()` after changing a view field that affects rendering.
- Do not store full file payloads, network buffers or large logs in UI entities.
- Use weak entity handles in callbacks/timers to avoid ownership cycles.
- Keep background work in an application service; the current simulations are synchronous state machines advanced by ticks.
- Prefer GPUI's executor facilities for small async tasks. Add a separate async runtime only if a measured workload or library requires it.
- Prefer gpui-kit components over new custom widgets. Add a thin adapter in `src/components/` only when the app needs a domain-specific wrapper; keep that adapter stateless.
- Mirror any new app color token into `theme::sync_kit` so kit controls stay consistent with the app palette.

## Rendering and performance

- Screens and adapters are plain Rust functions returning GPUI elements; `TextInput` is the main custom `Render` entity. Buttons, switches, checkboxes, alerts, tooltips and icons render through gpui-kit elements.
- Avoid needless element-tree complexity and unnecessary redraw notifications; the demo redraws at the 500 ms tick rate plus user input.
- Large lists are not virtualized in this starter; use gpui-kit `VirtualList`/`DataTable` before rendering thousands of rows.
- Keep GPU effects and shadows subtle. The theme uses solid surfaces and a translucent overlay scrim, no blur.

## Known gaps

- Modal dialog/slideover are app-rendered layers, not yet migrated to `window.open_dialog`/`window.open_sheet`, so they are not focus-trapped (GPUI 0.3.0 has no focus-trap API for custom layers) and only partially expose accessibility roles.
- Task queue runs real work on worker threads (TaskManager).
- Downloads and updates use real services; update install runs the platform installer.
- Resource Center samples are demo values; replace `ResourceMonitor::collect_sample` with real probes.
- i18n currently covers EN/VI.
- Verified on Windows only; macOS/Linux paths compile behind `cfg` but are not runtime-tested here.
