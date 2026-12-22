# Platform Support

GPUI targets native desktop platforms but each platform has different system dependencies and windowing behavior.

Current scope:
- **Windows 10/11 x86_64** using MSVC + Windows SDK: built and launched in verification (debug build).
- **Linux x86_64** on X11 and Wayland: code paths exist behind `cfg` but were not built or run on Linux in this environment.
- **macOS**: code paths exist behind `cfg` but were not built or run on macOS in this environment.

Platform behavior in this starter:
- Windows hides the native titlebar via `appears_transparent: true` and draws the shared 42px theme-aware titlebar; the drag region uses `WindowControlArea::Drag` and action/window buttons stop propagation so Snap Layouts and native hit-testing still work.
- macOS uses a transparent titlebar (`appears_transparent: true`, `app_owns_titlebar_drag: true`) and draws the shared 42px titlebar with extra left padding for native traffic lights, which remain.
- Linux requests client-side decorations (`WindowDecorations::Client`) and draws the shared 42px titlebar with drag region plus minimize (`minimize_window`), maximize (`zoom_window`) and close (`remove_window`) buttons.

Only claim a platform as production-supported after:
- Clean build succeeds on that OS.
- Custom titlebar/drag/resize works (macOS/Linux).
- DPI/scale and multi-monitor are validated.
- GPU/backend initialization is tested.
- App-data paths (`directories` crate) and cleanup are verified.
- Packaging, signing and (once implemented) updater install/relaunch are tested.

The platform layer comes from `gpui-kit` (which re-exports `gpui_platform` 0.3.0); `Cargo.toml` no longer lists `gpui` or `gpui_platform` directly. Linux builds need the system packages listed in the README. Windows builds ignore the X11/Wayland code.
