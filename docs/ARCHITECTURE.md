# Architecture

## Framework choice

This template uses upstream `gpui` and `gpui_platform` from Zed. GPUI is a native GPU-accelerated UI framework, not an HTML/CSS/WebView shell. It uses Rust entities for retained application state and builds an element tree for each render.

## Layers

```text
GPUI View Layer
  AppView (src/app.rs)
    - Sidebar navigation, header, status bar, content scroll area
    - Screens: Overview, Downloads, Updates, Resources, Settings, Components
    - Overlay state: dialogs, slideovers, popover, toast stack
  Components (src/components/)
    - theme, widgets, input, dialog, slideover, popover, tooltip, toast,
      card, titlebar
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
  gpui / gpui_platform (window, events, rendering, timers)
  directories (OS config/data/cache/log paths)
  std::fs (settings.json, cache/temp/logs cleanup)
```

SQLite and a separate async runtime are intentionally not included; add them only when an app needs them.

## App shell

- `AppView` is the single GPUI `Entity` created per window in `src/main.rs`.
- `AppView::new` loads settings (or defaults with a warning toast), resolves app paths, seeds the demo download and batch queues, starts the update manager and resource monitor, observes window appearance changes, and spawns a 500 ms timer task that calls `on_tick` via a weak entity handle.
- `on_tick` advances download/batch simulations, ticks the update state machine, collects a resource sample every second (every second tick), and prunes expired toasts. `cx.notify()` triggers a redraw.
- Overlays are `deferred(...).absolute().inset_0().occlude()` layers rendered at the root of `AppView::render`. Backdrop clicks and the `Escape` binding (context `"App"`) close them; inner cards call `cx.stop_propagation()`.
- Downloads focus input via `FocusDownloadInput` (`Ctrl/Cmd+L`); the input uses key context `"TextInput"` and component actions defined in `src/components/input.rs`.

## Key conventions

- Keep long-lived UI state in GPUI `Entity` views.
- Call `cx.notify()` after changing a view field that affects rendering.
- Do not store full file payloads, network buffers or large logs in UI entities.
- Use weak entity handles in callbacks/timers to avoid ownership cycles (toast dismissal and the tick loop already do this).
- Keep background work in an application service; the current simulations are synchronous state machines advanced by ticks.
- Prefer GPUI's executor facilities for small async tasks. Add a separate async runtime only if a measured workload or library requires it.

## Rendering and performance

- Components are plain Rust functions returning GPUI elements with typed inputs, plus `Render` entities for `TextInput` and `TooltipView`.
- Avoid needless element-tree complexity and unnecessary redraw notifications; the demo redraws at the 500 ms tick rate plus user input.
- Large lists are not virtualized in this starter; add virtualization before rendering thousands of rows.
- Keep GPU effects and shadows subtle. The current theme uses solid surfaces and a translucent dialog scrim, no blur or shadows.
- Don't introduce custom allocators before profiling proves a need.

## Known gaps

- Modal dialog/slideover do not trap focus (no GPUI 0.3.0 focus-trap API) and only partially expose accessibility roles.
- Task queue runs real work on worker threads (TaskManager).
- Downloads and updates use real services; update install runs the platform installer.
- Resource Center samples are demo values; replace `ResourceMonitor::collect_sample` with real probes.
- i18n currently covers EN/VI; most UI strings still use English literals.
