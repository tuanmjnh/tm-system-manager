//! Application sidebar shell wrapping the reusable `components::sidebar_menu`
//! and a single-row footer with Terms and Security links in both Expanded and Rail modes.

use std::rc::Rc;

use gpui::{div, prelude::*, px, App, ClickEvent, IntoElement, Role, Window};

use crate::components::icons::{icon, Icon};
use crate::components::sidebar_menu::{self, SidebarMenuProps};
use crate::components::theme::Theme;
use crate::components::tooltip;
use crate::i18n::t;
use crate::services::settings::Language;

pub const EXPANDED_WIDTH: f32 = 224.;
pub const RAIL_WIDTH: f32 = 64.;

pub type SidebarFooterClickCallback = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub struct SidebarShellProps {
    pub menu: SidebarMenuProps,
    pub lang: Language,
    pub footer_height: f32,
    pub on_open_terms: SidebarFooterClickCallback,
    pub on_open_security: SidebarFooterClickCallback,
}

pub fn render(props: SidebarShellProps, theme: &Theme) -> impl IntoElement {
    let theme = *theme;
    let rail = props.menu.rail;
    let lang = props.lang;
    let on_terms = props.on_open_terms;
    let on_security = props.on_open_security;

    div()
        .w(px(if rail { RAIL_WIDTH } else { EXPANDED_WIDTH }))
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .bg(theme.panel)
        .border_r_1()
        .border_color(theme.border)
        .child(sidebar_menu::render(props.menu, &theme))
        .child(
            // Always keep Terms & Security on 1 horizontal row in both Expanded and Rail modes.
            div()
                .flex_none()
                .h(px(props.footer_height))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .p(px(4.))
                .gap(px(4.))
                .border_t_1()
                .border_color(theme.border)
                .child({
                    let full = t(lang, "terms.title");
                    let short = t(lang, "terms");
                    tooltip::attach(
                        div()
                            .id("sidebar-terms")
                            .role(Role::Button)
                            .aria_label(full)
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(24.))
                            .px(px(4.))
                            .rounded(theme.r(6.))
                            .cursor_pointer()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .hover(move |style| {
                                style.bg(theme.surface_hover).text_color(theme.text)
                            })
                            .child(icon(Icon::Book, 12., theme.muted))
                            .when(!rail, |style| style.child(short))
                            .on_click(move |ev, window, cx| on_terms(ev, window, cx)),
                        full,
                    )
                })
                .child({
                    let full = t(lang, "security.title");
                    let short = t(lang, "security");
                    tooltip::attach(
                        div()
                            .id("sidebar-security")
                            .role(Role::Button)
                            .aria_label(full)
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.))
                            .flex_1()
                            .min_w(px(0.))
                            .h(px(24.))
                            .px(px(4.))
                            .rounded(theme.r(6.))
                            .cursor_pointer()
                            .text_size(px(10.))
                            .text_color(theme.muted)
                            .hover(move |style| {
                                style.bg(theme.surface_hover).text_color(theme.text)
                            })
                            .child(icon(Icon::Shield, 12., theme.muted))
                            .when(!rail, |style| style.child(short))
                            .on_click(move |ev, window, cx| on_security(ev, window, cx)),
                        full,
                    )
                }),
        )
}
