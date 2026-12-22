//! Application bottom status bar showing live download/task/update status and storage path.

use gpui::{div, prelude::*, px, IntoElement, SharedString};

use crate::components::theme::Theme;
use crate::components::widgets;

pub fn render(
    height: f32,
    status_line: impl Into<SharedString>,
    storage_hint: &str,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .h(px(height))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .bg(theme.panel)
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(10.))
        .text_color(theme.muted)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .child(status_line.into()),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(420.))
                .truncate()
                .child(widgets::truncate(storage_hint, 72)),
        )
}
