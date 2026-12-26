use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};

use crate::app::theme::Theme;

pub fn hairline_horizontal(theme: &Theme) -> Div {
    div().w_full().h(px(1.0)).bg(theme.border_hairline)
}

pub fn icon_button(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = theme.bg_tab_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.0))
        .min_w(px(26.0))
        .px(px(6.0))
        .rounded(px(5.0))
        .text_size(px(12.0))
        .text_color(theme.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

pub fn tab_pill(
    id: impl Into<ElementId>,
    title: String,
    is_active: bool,
    is_dirty: bool,
    theme: &Theme,
    on_select: impl Fn(&mut Window, &mut App) + 'static,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if is_active {
        theme.bg_tab_active
    } else {
        theme.bg_chrome
    };
    let hover_bg = if is_active {
        theme.bg_tab_active
    } else {
        theme.bg_tab_hover
    };
    let text_color = if is_active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let accent = theme.accent_primary;
    let close_hover = theme.bg_tab_hover;
    let muted = theme.text_secondary;

    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(32.0))
        .max_w(px(200.0))
        .px(px(12.0))
        .rounded_t(px(6.0))
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .cursor_pointer()
        .on_click(move |_, window, cx| on_select(window, cx))
        .when(is_active, |el| {
            el.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(2.0))
                    .rounded_t(px(6.0))
                    .bg(accent),
            )
        })
        .child(
            div()
                .text_size(px(12.5))
                .text_color(text_color)
                .truncate()
                .child(title),
        )
        .when(is_dirty, |el| {
            el.child(div().size(px(6.0)).rounded_full().bg(accent))
        })
        .child(
            div()
                .id("close-btn")
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.0))
                .rounded(px(4.0))
                .text_size(px(12.0))
                .text_color(muted)
                .hover(move |s| s.bg(close_hover))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_close(window, cx);
                })
                .child("×"),
        )
}

pub fn toast_banner(
    message: String,
    theme: &Theme,
    on_dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .px(px(14.0))
        .py(px(8.0))
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.status_error)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().size(px(7.0)).rounded_full().bg(theme.status_error))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.text_primary)
                        .child(message),
                ),
        )
        .child(icon_button("dismiss-toast", "×", theme, on_dismiss))
}

#[allow(clippy::too_many_arguments)]
pub fn confirm_modal(
    title: String,
    body: String,
    primary_label: &'static str,
    secondary_label: &'static str,
    theme: &Theme,
    on_primary: impl Fn(&mut Window, &mut App) + 'static,
    on_secondary: impl Fn(&mut Window, &mut App) + 'static,
    on_cancel: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.bg_modal_backdrop)
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w(px(380.0))
                .p(px(20.0))
                .rounded(px(10.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .text_color(theme.text_primary)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(theme.text_secondary)
                        .child(body),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(modal_button(
                            "modal-cancel",
                            "Cancel",
                            false,
                            theme.bg_tab_active,
                            hover,
                            theme.text_secondary,
                            theme.border_hairline,
                            on_cancel,
                        ))
                        .child(modal_button(
                            "modal-secondary",
                            secondary_label,
                            false,
                            theme.bg_tab_active,
                            hover,
                            theme.status_error,
                            theme.border_hairline,
                            on_secondary,
                        ))
                        .child(modal_button(
                            "modal-primary",
                            primary_label,
                            true,
                            theme.accent_primary,
                            theme.accent_primary,
                            gpui::rgb(0x111115).into(),
                            theme.accent_primary,
                            on_primary,
                        )),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn modal_button(
    id: impl Into<ElementId>,
    label: &'static str,
    solid: bool,
    bg: gpui::Hsla,
    hover_bg: gpui::Hsla,
    text: gpui::Hsla,
    border: gpui::Hsla,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(12.5))
        .text_color(text)
        .cursor_pointer()
        .hover(move |s| {
            if solid {
                s.opacity(0.9)
            } else {
                s.bg(hover_bg)
            }
        })
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label)
}
