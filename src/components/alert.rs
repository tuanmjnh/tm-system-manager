//! Inline alert / callout banners for pages, modals, and forms.

use gpui::{div, prelude::*, px, FontWeight, Hsla, IntoElement, SharedString};

use super::icons::{icon, Icon};
use super::theme::{Spacing, Theme};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Info,
    Success,
    Warning,
    Danger,
}

impl AlertKind {
    fn palette(self, theme: &Theme) -> (Hsla, Hsla, Icon) {
        match self {
            AlertKind::Info => (theme.accent, theme.accent_soft(), Icon::Info),
            AlertKind::Success => (theme.success, theme.success_bg(), Icon::CircleCheck),
            AlertKind::Warning => (theme.warning, theme.warning_bg(), Icon::TriangleAlert),
            AlertKind::Danger => (theme.danger, theme.danger_bg(), Icon::CircleX),
        }
    }
}

/// Inline alert banner with an icon, optional title, and message body.
pub fn banner(
    kind: AlertKind,
    title: Option<SharedString>,
    message: impl Into<SharedString>,
    theme: &Theme,
) -> impl IntoElement {
    let (fg, bg, icon_val) = kind.palette(theme);
    let message: SharedString = message.into();
    div()
        .w_full()
        .px(px(Spacing::MD))
        .py(px(10.))
        .rounded(theme.r(8.))
        .bg(bg)
        .border_1()
        .border_color(fg.opacity(0.35))
        .flex()
        .items_start()
        .gap(px(Spacing::SM))
        .child(div().flex_none().pt(px(1.)).child(icon(icon_val, 15., fg)))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .when_some(title, |this, title| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .child(title),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(17.))
                        .text_color(theme.text)
                        .child(message),
                ),
        )
}
