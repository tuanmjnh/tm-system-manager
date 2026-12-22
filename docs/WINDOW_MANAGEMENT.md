# Window Management

## Platform strategy

GPUI 0.3 exposes a consistent `WindowOptions` model, but titlebar drag is not equally abstracted on every platform. The template therefore uses an explicit platform policy in `src/main.rs` and `src/components/titlebar.rs`.

Configured window:
- Initial bounds: centered 1280x820 (`WindowBounds::Windowed`), minimum 980x640.
- Window is opened through `gpui_kit::open_window`, which wraps `AppView` in the kit `Root` (hosts notifications and kit layers).
- Title: `TM System Manager`.
- Quit mode: `QuitMode::LastWindowClosed`.
- Startup failure is logged via `TaskExt::detach_and_log_err(cx)` instead of silently dropping the window task.

All platforms share one theme-aware `titlebar::render(app, theme, lang, maximized, notification_count, page_title, sidebar_mode, close_hovered)` bar (42px): brand + page-title drag region on the left, Search / Notifications (unread badge) / Settings / Account actions, then minimize / maximize-or-restore / close controls. Icon buttons show tooltips; the page title truncates. Colors come from `Theme` (light/dark mode + accent color). Right-click on the drag region opens the titlebar context menu (Minimize / Maximize or Restore / Close).
- On compact windows (< 1120px) the titlebar receives the effective sidebar mode, so its brand region narrows to the 64px rail.

### Windows
- Hides the native titlebar via `appears_transparent: true`; the app draws the shared 42px titlebar.
- The drag region uses `WindowControlArea::Drag`; action and window buttons stop propagation on mouse down and click.
- Minimize/maximize/close call `minimize_window()` / `zoom_window()` / `remove_window()`; the maximize glyph switches between `Square` and `Restore` from the tracked `window_maximized` state (`is_maximized()`).
- Resize frame and shadow are preserved by the platform's `WM_NCCALCSIZE` handling.
- Verified on Windows only.

### macOS
- `TitlebarOptions { appears_transparent: true, .. }` and `app_owns_titlebar_drag: true`.
- Keeps native traffic-light controls (the drag region adds left padding); custom window controls are still drawn on the right.

### Linux
- Requests client-side decorations with `WindowDecorations::Client`.
- Drag region uses `Window::start_window_move()`; buttons call `cx.stop_propagation()` on mouse down and click so they do not start a window move.
- Not runtime-tested on X11/Wayland here; verify compositor behavior before claiming support.

## Requirements

- Native titlebar fallback is always available as a compatibility option.
- Drag regions must exclude buttons, menus, inputs and interactive controls.
- Buttons stop event propagation before the parent drag handler sees the event.
- Maximize/restore reflects the actual window state on Windows (updated from `observe_window_bounds`).
- Window size/position is persisted via `services/window_state.rs` to `window-state.json` in the app config directory and restored at startup.
- Validate DPI scaling, multi-monitor, resizing and fullscreen per platform (not yet verified).

## Scope

Implemented: platform policy, shared theme-aware titlebar, drag region, titlebar actions, window controls, maximize-state icon switching, titlebar right-click menu and window state persistence. Not implemented: double-click drag-region maximize on macOS/Linux and compositor-specific edge resizing. Do not mark those items complete until implemented and tested.
