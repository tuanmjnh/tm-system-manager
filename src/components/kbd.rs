//! Compact keycap badge for keyboard shortcuts (e.g. `Ctrl+K`, `Ctrl+1`, `Esc`).

use gpui::{div, prelude::*, px, FontWeight, IntoElement, SharedString};

use super::theme::Theme;

/// Render a keyboard shortcut badge styled with the active theme.
pub fn badge(label: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(5.))
        .py(px(1.))
        .rounded(theme.r(4.))
        .bg(theme.bg_alt)
        .border_1()
        .border_color(theme.border_strong)
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.muted)
        .child(label.into())
}
