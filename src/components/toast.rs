use std::time::{Duration, Instant};

use gpui::{deferred, div, prelude::*, px, App, SharedString, Window};

use super::icons::Icon;
use super::theme::Theme;
use super::widgets::icon_button;
use crate::i18n::t;
use crate::services::settings::Language;

pub const TOAST_LIFETIME: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Danger,
}

impl ToastKind {
    pub fn label(self, lang: Language) -> &'static str {
        match self {
            ToastKind::Info => t(lang, "toast.kind_info"),
            ToastKind::Success => t(lang, "toast.kind_success"),
            ToastKind::Warning => t(lang, "toast.kind_warning"),
            ToastKind::Danger => t(lang, "toast.kind_error"),
        }
    }

    fn color(self, theme: &Theme) -> gpui::Hsla {
        match self {
            ToastKind::Info => theme.accent,
            ToastKind::Success => theme.success,
            ToastKind::Warning => theme.warning,
            ToastKind::Danger => theme.danger,
        }
    }
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub message: SharedString,
    pub born: Instant,
}

impl Toast {
    pub fn expired(&self, now: Instant) -> bool {
        now.duration_since(self.born) >= TOAST_LIFETIME
    }
}

pub fn stack(
    theme: &Theme,
    lang: Language,
    toasts: &[Toast],
    on_dismiss: impl Fn(u64, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let theme = *theme;
    deferred(
        div()
            .id("toast-stack")
            .absolute()
            .bottom(px(16.))
            .right(px(16.))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(8.))
            .children(toasts.iter().rev().take(4).map(|toast| {
                let color = toast.kind.color(&theme);
                let dismiss = on_dismiss.clone();
                let toast_id = toast.id;
                div()
                    .id(("toast", toast.id as usize))
                    .occlude()
                    .w(px(340.))
                    .p(px(12.))
                    .rounded(theme.r(10.))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(color)
                    .when(theme.shadows_enabled, |s| s.shadow_lg())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(color)
                                    .child(toast.kind.label(lang)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.text)
                                    .child(toast.message.clone()),
                            ),
                    )
                    .child(
                        icon_button(
                            ("toast-dismiss", toast_id as usize),
                            Icon::X,
                            crate::i18n::t(lang, "common.dismiss"),
                            &theme,
                        )
                        .flex_none()
                        .on_click(move |_, window, cx| dismiss(toast_id, window, cx)),
                    )
            })),
    )
    .with_priority(1500)
}
