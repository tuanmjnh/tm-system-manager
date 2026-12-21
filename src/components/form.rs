//! Reusable form row helpers (switch row, segmented option button, slider row).

use gpui::{
    div, prelude::*, px, App, ElementId, FontWeight, IntoElement, Role, SharedString, Stateful,
    Window,
};

use super::theme::{Spacing, Theme};
use super::widgets;

/// Two-column row pairing a title + description with a switch control.
pub fn setting_switch_row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(Spacing::MD))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .min_w(px(0.))
                .flex_1()
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted)
                        .child(description.into()),
                ),
        )
        .child(control)
}

/// Compact selectable button for segmented controls.
pub fn segment_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: &Theme,
) -> Stateful<gpui::Div> {
    let theme = *theme;
    div()
        .id(id)
        .role(Role::Button)
        .aria_selected(active)
        .flex()
        .items_center()
        .justify_center()
        .h(px(30.))
        .px(px(12.))
        .rounded(theme.r(8.))
        .border_1()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when(active, |style| {
            style
                .bg(theme.accent)
                .border_color(theme.accent)
                .text_color(theme.on_accent)
                .hover(move |style| {
                    style
                        .bg(theme.accent_hover)
                        .border_color(theme.accent_hover)
                })
        })
        .when(!active, |style| {
            style
                .bg(theme.surface)
                .border_color(theme.border_strong)
                .text_color(theme.text)
                .hover(move |style| style.bg(theme.surface_hover))
        })
        .child(label.into())
}

/// Label + live value readout above a full-width draggable `widgets::slider`.
#[allow(clippy::too_many_arguments)]
pub fn setting_slider_row(
    id: &'static str,
    label: impl Into<SharedString>,
    value_label: impl Into<SharedString>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    theme: &Theme,
    on_change: impl Fn(f64, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(value_label.into()),
                ),
        )
        .child(widgets::slider(id, value, min, max, step, theme, on_change))
}
