#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
pub mod components;
mod i18n;
pub mod layout;
pub mod modules;
pub mod services;

use gpui::{
    point, px, size, App, AppContext as _, Bounds, KeyBinding, QuitMode, TaskExt, TitlebarOptions,
    WindowBounds, WindowOptions,
};
use gpui_platform::application;

use crate::app::{
    DismissOverlay, FocusDownloadInput, OpenCommandPalette, Refresh, ShowComponents, ShowDownloads,
    ShowOverview, ShowResources, ShowSettings, ShowUpdates,
};
use crate::components::{input, textarea};

#[cfg(target_os = "linux")]
use gpui::WindowDecorations;

fn binding(
    keystroke: &'static str,
    action: impl gpui::Action + 'static,
    context: &str,
) -> KeyBinding {
    KeyBinding::new(keystroke, action, Some(context))
}

fn input_bindings() -> Vec<KeyBinding> {
    vec![
        binding("backspace", input::Backspace, "TextInput"),
        binding("delete", input::Delete, "TextInput"),
        binding("left", input::Left, "TextInput"),
        binding("right", input::Right, "TextInput"),
        binding("shift-left", input::SelectLeft, "TextInput"),
        binding("shift-right", input::SelectRight, "TextInput"),
        binding("home", input::Home, "TextInput"),
        binding("end", input::End, "TextInput"),
        #[cfg(target_os = "macos")]
        binding("cmd-a", input::SelectAll, "TextInput"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-a", input::SelectAll, "TextInput"),
        #[cfg(target_os = "macos")]
        binding("cmd-v", input::Paste, "TextInput"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-v", input::Paste, "TextInput"),
        #[cfg(target_os = "macos")]
        binding("cmd-c", input::Copy, "TextInput"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-c", input::Copy, "TextInput"),
        #[cfg(target_os = "macos")]
        binding("cmd-x", input::Cut, "TextInput"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-x", input::Cut, "TextInput"),
        #[cfg(target_os = "macos")]
        binding("cmd-alt-space", input::ShowCharacterPalette, "TextInput"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-alt-space", input::ShowCharacterPalette, "TextInput"),
        binding("enter", textarea::InsertNewline, "TextArea"),
        binding("backspace", input::Backspace, "TextArea"),
        binding("delete", input::Delete, "TextArea"),
        binding("left", input::Left, "TextArea"),
        binding("right", input::Right, "TextArea"),
        binding("home", input::Home, "TextArea"),
        binding("end", input::End, "TextArea"),
        #[cfg(target_os = "macos")]
        binding("cmd-a", input::SelectAll, "TextArea"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-a", input::SelectAll, "TextArea"),
        #[cfg(target_os = "macos")]
        binding("cmd-v", input::Paste, "TextArea"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-v", input::Paste, "TextArea"),
        #[cfg(target_os = "macos")]
        binding("cmd-c", input::Copy, "TextArea"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-c", input::Copy, "TextArea"),
        #[cfg(target_os = "macos")]
        binding("cmd-x", input::Cut, "TextArea"),
        #[cfg(not(target_os = "macos"))]
        binding("ctrl-x", input::Cut, "TextArea"),
    ]
}

fn main() {
    if let Some(code) = crate::services::release_tool::maybe_run() {
        std::process::exit(code);
    }

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            cx.bind_keys([
                binding("f5", Refresh, "App"),
                binding("escape", DismissOverlay, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-1", ShowOverview, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-1", ShowOverview, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-2", ShowDownloads, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-2", ShowDownloads, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-3", ShowUpdates, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-3", ShowUpdates, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-4", ShowResources, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-4", ShowResources, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-5", ShowSettings, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-5", ShowSettings, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-6", ShowComponents, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-6", ShowComponents, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-l", FocusDownloadInput, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-l", FocusDownloadInput, "App"),
                #[cfg(target_os = "macos")]
                binding("cmd-k", OpenCommandPalette, "App"),
                #[cfg(not(target_os = "macos"))]
                binding("ctrl-k", OpenCommandPalette, "App"),
            ]);
            cx.bind_keys(input_bindings());

            let paths = crate::services::storage::AppPaths::resolve().ok();
            let saved = paths
                .as_ref()
                .map(crate::services::window_state::WindowState::load)
                .unwrap_or_default();
            let saved_width = saved.width.max(980) as f32;
            let saved_height = saved.height.max(640) as f32;
            let bounds = match (saved.x, saved.y) {
                (Some(x), Some(y)) => Bounds::new(
                    point(px(x as f32), px(y as f32)),
                    size(px(saved_width), px(saved_height)),
                ),
                _ => Bounds::centered(None, size(px(saved_width), px(saved_height)), cx),
            };
            let window_bounds = if saved.maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            };

            // GPUI 0.3 provides different native titlebar capabilities per OS.
            // macOS/Windows can hide the native titlebar with appears_transparent;
            // start_window_move is documented for Linux/macOS only. Therefore
            // Windows deliberately keeps its native titlebar as the safe fallback.
            let options = WindowOptions {
                window_bounds: Some(window_bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some("TM System Manager".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: cfg!(target_os = "macos"),
                window_min_size: Some(size(px(980.0), px(640.0))),
                #[cfg(target_os = "linux")]
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            };

            // App::open_window returns a GPUI Task<Result<...>> in this release.
            // Detach it so dropping the handle does not cancel window creation;
            // log failures instead of silently swallowing them.
            cx.open_window(options, |window, cx| {
                cx.new(|cx| app::AppView::new(window, cx))
            })
            .detach_and_log_err(cx);

            cx.activate(true);
        });
}
