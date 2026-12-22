use std::rc::Rc;

use gpui::{div, prelude::*, px, white, ClickEvent, Entity, FontWeight, Hsla, MouseButton};

#[cfg(target_os = "windows")]
use gpui::WindowControlArea;

use crate::app::AppView;
use crate::components::icons::{icon, Icon};
use crate::components::theme::Theme;
use crate::components::tooltip;
use crate::i18n::t;
use crate::services::settings::{Language, SidebarMode};

/// Height of the shared custom titlebar.
pub const HEIGHT: f32 = 42.;

/// Maximize the window, or restore it when it is already maximized.
///
/// GPUI 0.3 `zoom_window()` only maximizes on Windows, so a second click on
/// the maximize button would not restore the window. On Windows we ask the
/// OS to restore directly; other platforms toggle through `zoom_window()`.
pub fn toggle_maximize(window: &mut gpui::Window) {
    #[cfg(target_os = "windows")]
    if window.is_maximized() {
        use raw_window_handle::RawWindowHandle;

        #[link(name = "user32")]
        extern "system" {
            fn ShowWindowAsync(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        }

        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                // SW_RESTORE = 9
                unsafe {
                    ShowWindowAsync(win32.hwnd.get() as *mut core::ffi::c_void, 9);
                }
                return;
            }
        }
    }
    window.zoom_window();
}

fn titlebar_button(
    id: &'static str,
    icon_value: Icon,
    label: &'static str,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let theme = *theme;
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .size(px(32.))
        .rounded(theme.r(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.surface_hover))
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_mouse_down(MouseButton::Right, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(icon(icon_value, 15., theme.muted))
}

type HoverHandler = Rc<dyn Fn(&bool, &mut gpui::Window, &mut gpui::App)>;

#[allow(clippy::too_many_arguments)]
fn window_control_button(
    id: &'static str,
    icon_value: Icon,
    label: &'static str,
    theme: &Theme,
    close: bool,
    icon_color: Hsla,
    on_hover: Option<HoverHandler>,
    action: impl Fn(&mut gpui::Window) + 'static,
) -> gpui::AnyElement {
    let theme = *theme;
    let hover_bg = if close {
        theme.danger
    } else {
        theme.surface_hover
    };
    let button = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .w(px(46.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation()
        })
        .on_click(move |_event, window, cx| {
            cx.stop_propagation();
            action(window);
        })
        .child(icon(icon_value, 14., icon_color));
    match on_hover {
        Some(on_hover) => button
            .on_hover(move |hovered, window, cx| on_hover(hovered, window, cx))
            .into_any_element(),
        None => button.into_any_element(),
    }
}

/// Custom titlebar shared by Windows, macOS and Linux.
///
/// Layout follows the Dioxus template: brand + title/version on the left,
/// search / notifications / settings / account actions, then window controls.
/// All colors come from the active `Theme`, so light/dark mode and the accent
/// color apply to the titlebar too.
#[allow(clippy::too_many_arguments)]
pub fn render(
    app: Entity<AppView>,
    theme: &Theme,
    lang: Language,
    maximized: bool,
    notification_count: usize,
    page_title: &'static str,
    sidebar_mode: SidebarMode,
    close_hovered: bool,
) -> impl IntoElement {
    let theme = *theme;
    let title = t(lang, "title.app");
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));

    let brand_has_divider = sidebar_mode != SidebarMode::Hidden;
    let mut brand_region = div()
        .flex()
        .flex_none()
        .h_full()
        .items_center()
        .gap(px(10.))
        .when(sidebar_mode == SidebarMode::Expanded, |style| {
            style.w(px(224.)).pl(px(14.)).pr(px(10.))
        })
        .when(sidebar_mode == SidebarMode::Rail, |style| {
            style.w(px(64.)).justify_center().pl(px(0.)).pr(px(0.))
        })
        .when(sidebar_mode == SidebarMode::Hidden, |style| {
            style.pl(px(14.)).pr(px(6.))
        })
        .when(brand_has_divider, |style| {
            style.border_r_1().border_color(theme.border)
        })
        .child(
            div()
                .size(px(24.))
                .rounded(theme.r(6.))
                .bg(theme.accent)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.on_accent)
                .child("TM"),
        )
        .when(sidebar_mode != SidebarMode::Rail, |style| {
            style.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .line_height(px(10.))
                            .text_color(theme.muted.opacity(0.85))
                            .child(version),
                    ),
            )
        })
        .on_mouse_down(MouseButton::Right, {
            let app = app.clone();
            move |event, _window, cx| {
                cx.stop_propagation();
                let position = event.position;
                app.update(cx, |this, cx| this.open_title_menu(position, cx));
            }
        });

    let mut drag_region = div()
        .flex()
        .flex_1()
        .h_full()
        .items_center()
        .pl(px(6.))
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(page_title),
        )
        .on_mouse_down(MouseButton::Right, {
            let app = app.clone();
            move |event, _window, cx| {
                cx.stop_propagation();
                let position = event.position;
                app.update(cx, |this, cx| this.open_title_menu(position, cx));
            }
        });

    #[cfg(target_os = "windows")]
    {
        brand_region = brand_region.window_control_area(WindowControlArea::Drag);
        drag_region = drag_region.window_control_area(WindowControlArea::Drag);
    }
    #[cfg(not(target_os = "windows"))]
    {
        brand_region = brand_region.on_mouse_down(MouseButton::Left, |_event, window, _cx| {
            window.start_window_move();
        });
        drag_region = drag_region.on_mouse_down(MouseButton::Left, |_event, window, _cx| {
            window.start_window_move();
        });
    }
    // macOS keeps native traffic lights on the left.
    #[cfg(target_os = "macos")]
    {
        brand_region = brand_region.pl(px(76.));
    }

    let search_icon = Icon::Search;
    let search_label = t(lang, "search.menu");
    let bell_icon = Icon::Bell;
    let bell_label = t(lang, "title.notifications");
    let settings_icon = Icon::Settings;
    let settings_label = t(lang, "title.settings");
    let account_icon = Icon::CircleUser;
    let account_label = t(lang, "title.account");

    let unread_badge = if notification_count > 0 {
        Some(
            div()
                .absolute()
                .top(px(-3.))
                .right(px(-3.))
                .min_w(px(14.))
                .h(px(14.))
                .px(px(3.))
                .rounded(theme.r(999.))
                .bg(theme.danger)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.))
                .text_color(theme.on_accent)
                .child(format!("{notification_count}")),
        )
    } else {
        None
    };

    // Bell button with unread badge.
    let bell_button = {
        let app = app.clone();
        tooltip::attach(
            div()
                .id("titlebar-notifications-btn")
                .role(gpui::Role::Button)
                .aria_label(bell_label)
                .relative()
                .size(px(32.))
                .rounded(theme.r(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |style| style.bg(theme.surface_hover))
                .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
                    cx.stop_propagation()
                })
                .on_mouse_down(MouseButton::Right, |_event, _window, cx| {
                    cx.stop_propagation()
                })
                .on_click(move |_event, _window, cx| {
                    cx.stop_propagation();
                    app.update(cx, |this, cx| this.open_notifications_slideover(cx));
                })
                .child(icon(bell_icon, 15., theme.muted))
                .children(unread_badge),
            bell_label,
        )
    };

    let search_button = tooltip::attach(
        titlebar_button("titlebar-search-btn", search_icon, search_label, &theme, {
            let app = app.clone();
            move |_event, window, cx| {
                app.update(cx, |this, cx| this.toggle_command_palette(window, cx));
            }
        }),
        search_label,
    );
    let settings_button = tooltip::attach(
        titlebar_button(
            "titlebar-settings-btn",
            settings_icon,
            settings_label,
            &theme,
            {
                let app = app.clone();
                move |_event, _window, cx| {
                    app.update(cx, |this, cx| this.open_settings_slideover(cx));
                }
            },
        ),
        settings_label,
    );
    let account_button = tooltip::attach(
        titlebar_button(
            "titlebar-account-btn",
            account_icon,
            account_label,
            &theme,
            {
                let app = app.clone();
                move |_event, _window, cx| {
                    app.update(cx, |this, cx| this.open_account_popover(cx));
                }
            },
        ),
        account_label,
    );

    let close_icon_color = if close_hovered { white() } else { theme.muted };
    let close_hover: HoverHandler = {
        let app = app.clone();
        Rc::new(move |hovered, _window, cx| {
            let hovered = *hovered;
            app.update(cx, |this, cx| {
                if this.close_hovered != hovered {
                    this.close_hovered = hovered;
                    cx.notify();
                }
            });
        })
    };

    let maximize_icon = if maximized { Icon::Copy } else { Icon::Square };
    let maximize_label = if maximized {
        t(lang, "title.maximize_restore")
    } else {
        t(lang, "title.maximize")
    };

    let toggle_icon = match sidebar_mode {
        SidebarMode::Expanded => Icon::PanelLeftClose,
        SidebarMode::Rail => Icon::PanelLeft,
        SidebarMode::Hidden => Icon::PanelLeftOpen,
    };
    let toggle_label = t(lang, "title.toggle_sidebar");
    let sidebar_toggle = tooltip::attach(
        titlebar_button("titlebar-sidebar-btn", toggle_icon, toggle_label, &theme, {
            let app = app.clone();
            move |_event, _window, cx| {
                app.update(cx, |this, cx| this.cycle_sidebar_mode(cx));
            }
        }),
        toggle_label,
    );

    let bar = div()
        .h(px(HEIGHT))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .bg(theme.surface)
        .border_b_1()
        .border_color(theme.border)
        .text_color(theme.text)
        .child(brand_region)
        .child(div().flex_none().child(sidebar_toggle))
        .child(drag_region)
        .child(
            div()
                .flex()
                .items_center()
                .h_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h_full()
                        .px(px(6.))
                        .child(search_button)
                        .child(bell_button)
                        .child(settings_button)
                        .child(account_button),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h_full()
                        .border_l_1()
                        .border_color(theme.border)
                        .child(window_control_button(
                            "window-minimize",
                            Icon::Minus,
                            t(lang, "title.minimize"),
                            &theme,
                            false,
                            theme.muted,
                            None,
                            |window| window.minimize_window(),
                        ))
                        .child(window_control_button(
                            "window-maximize",
                            maximize_icon,
                            maximize_label,
                            &theme,
                            false,
                            theme.muted,
                            None,
                            toggle_maximize,
                        ))
                        .child(window_control_button(
                            "window-close",
                            Icon::X,
                            t(lang, "title.close"),
                            &theme,
                            true,
                            close_icon_color,
                            Some(close_hover),
                            |window| window.remove_window(),
                        )),
                ),
        );

    bar.into_any_element()
}
