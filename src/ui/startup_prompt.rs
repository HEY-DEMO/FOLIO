use gpui::{
    AnyElement, App, IntoElement, MouseButton, ParentElement, Styled, Window, div, prelude::*, px,
};

use crate::app::theme::Theme;

use super::icons::{FolioIcon, lucide_icon};

pub type StartupPromptCallback = Box<dyn Fn(&mut Window, &mut App)>;

pub struct StartupLaunchPromptActions {
    pub on_enable: StartupPromptCallback,
    pub on_disable: StartupPromptCallback,
}

pub fn render_startup_launch_prompt(
    theme: &Theme,
    actions: StartupLaunchPromptActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let on_enable = actions.on_enable;
    let on_disable = actions.on_disable;
    let card = div()
        .id("startup-launch-prompt-card")
        .w(px(460.0))
        .rounded(px(12.0))
        .bg(theme.bg_chrome)
        .border_1()
        .border_color(theme.border_hairline)
        .shadow_lg()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(18.0))
                .py(px(14.0))
                .border_b_1()
                .border_color(theme.border_hairline)
                .child(lucide_icon(FolioIcon::RefreshCw, 16.0, theme.accent_primary))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Launch FOLIO on Windows startup?"),
                ),
        )
        .child(
            div()
                .px(px(18.0))
                .py(px(16.0))
                .text_size(px(12.5))
                .text_color(theme.text_secondary)
                .child(
                    "Start FOLIO automatically when you sign in to Windows. You can change this later in Settings.",
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.0))
                .px(px(18.0))
                .pb(px(16.0))
                .child(
                    div()
                        .id("startup-launch-prompt-no")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_hairline)
                        .text_size(px(12.0))
                        .text_color(theme.text_primary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_disable(w, cx))
                        .child("Not now"),
                )
                .child(
                    div()
                        .id("startup-launch-prompt-yes")
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .bg(theme.accent_primary)
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.accent_on_primary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_enable(w, cx))
                        .child("Enable"),
                ),
        );

    div()
        .id("startup-launch-prompt-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_modal_backdrop)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(card)
        .into_any_element()
}
