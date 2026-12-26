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
    render_with_activity(height, status_line, None, storage_hint, theme)
}

pub fn render_with_activity(
    height: f32,
    status_line: impl Into<SharedString>,
    active_task: Option<SharedString>,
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
                .flex()
                .items_center()
                .gap(px(10.))
                .child(div().min_w(px(0.)).truncate().child(status_line.into()))
                .when_some(active_task, |d, label| {
                    d.child(widgets::activity_pill(label, theme))
                }),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(420.))
                .truncate()
                .child(widgets::truncate(storage_hint, 72)),
        )
}
