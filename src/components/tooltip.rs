use gpui::{
    div, hsla, prelude::*, px, App, Div, FontWeight, IntoElement, Render, SharedString, Stateful,
};

/// Tooltip content view created lazily by GPUI when a hover tooltip opens.
pub struct TooltipView {
    pub text: SharedString,
}

impl Render for TooltipView {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(0.))
            .bg(hsla(222. / 360., 0.18, 0.12, 1.))
            .border_1()
            .border_color(hsla(222. / 360., 0.12, 0.30, 1.))
            .text_color(hsla(220. / 360., 0.20, 0.94, 1.))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .child(self.text.clone())
    }
}

/// Attach a hover/focus tooltip to a stateful element.
pub fn attach(element: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text: SharedString = text.into();
    element
        .tooltip(move |_window, cx: &mut App| cx.new(|_| TooltipView { text: text.clone() }).into())
}
