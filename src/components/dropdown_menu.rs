//! Reusable floating dropdown menu helpers (popover + click-outside backdrop).

use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, ClickEvent, Hsla,
    MouseButton, MouseDownEvent, SharedString,
};

use super::theme::Theme;

/// Full-screen invisible click-away backdrop rendered right below dropdown menus (priority 799).
pub fn click_away_backdrop(
    on_dismiss: impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    deferred(
        div()
            .id("menu-click-away-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(MouseButton::Left, on_dismiss),
    )
    .with_priority(799)
    .into_any_element()
}

/// Returns an anchored element placed either at an explicit right-click cursor coordinate
/// or anchored below a `⋮` trigger button.
///
/// IMPORTANT: When `pos` is `None`, ALWAYS mount this inside a tight wrapper around the
/// trigger button itself (`div().relative().child(trigger_btn).child(deferred(anchored_at(pos).child(panel)).with_priority(800))`).
/// Never mount it on the full-width row/card container or the menu will align to the wrong corner.
pub fn anchored_at(pos: Option<gpui::Point<gpui::Pixels>>) -> gpui::Anchored {
    match pos {
        Some(p) => anchored()
            .position(p)
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(px(8.)),
        None => anchored()
            .anchor(Anchor::TopRight)
            .offset(point(px(0.), px(4.)))
            .snap_to_window_with_margin(px(8.)),
    }
}

/// Floating popover container anchored top-right below its trigger button (priority 800).
pub fn popover_menu(theme: &Theme, items: Vec<AnyElement>) -> AnyElement {
    let mut panel = div()
        .w(px(210.))
        .p(px(4.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .rounded(theme.r(8.))
        .when(theme.shadows_enabled, |s| s.shadow_lg())
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .flex()
        .flex_col()
        .gap(px(2.));
    for item in items {
        panel = panel.child(item);
    }
    deferred(
        anchored()
            .anchor(Anchor::TopRight)
            .offset(point(px(0.), px(4.)))
            .snap_to_window()
            .child(panel),
    )
    .with_priority(800)
    .into_any_element()
}

/// Single clickable item inside `popover_menu`.
pub fn menu_item(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    color: Hsla,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor_pointer()
        .w_full()
        .px(px(10.))
        .py(px(7.))
        .rounded(theme.r(4.))
        .hover(|s| s.bg(theme.bg_alt))
        .text_size(px(12.))
        .text_color(color)
        .on_click(on_click)
        .child(label.into())
        .into_any_element()
}
