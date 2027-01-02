use std::time::Duration;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    SpringConfig, StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};

use crate::app::theme::Theme;
use crate::ui::icons::{FolioIcon, lucide_icon};

/// Shared GPUI motion presets matching `docs/blueprints/ui-guide.md`.
pub struct FolioSprings;

impl FolioSprings {
    pub const SNAPPY: SpringConfig = SpringConfig::new(520.0, 36.0, 1.0);
    pub const PANE: SpringConfig = SpringConfig::new(340.0, 32.0, 1.0);
    pub const PROPERTIES: SpringConfig = SpringConfig::new(360.0, 34.0, 1.0);
    pub const POP: SpringConfig = SpringConfig::new(520.0, 28.0, 1.0);
    pub const REDUCED_INSTANT: SpringConfig = SpringConfig::new(50_000.0, 500.0, 1.0);
    pub const POPOVER_DURATION: Duration = Duration::from_millis(160);
    pub const SYNC_SPIN_DURATION: Duration = Duration::from_millis(950);

    pub fn prefers_reduced_motion() -> bool {
        std::env::var_os("FOLIO_REDUCE_MOTION")
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    }

    pub fn resolve(preset: SpringConfig, reduce_motion: bool) -> SpringConfig {
        if reduce_motion {
            Self::REDUCED_INSTANT
        } else {
            preset
        }
    }
}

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
        .h(px(28.0))
        .min_w(px(28.0))
        .px(px(8.0))
        .rounded(px(7.0))
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.text_secondary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

pub fn svg_icon_button(
    id: impl Into<ElementId>,
    icon: FolioIcon,
    size_px: f32,
    color: gpui::Hsla,
    active: bool,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover_bg = theme.bg_tab_hover;
    let bg = if active {
        theme.accent_soft
    } else {
        gpui::hsla(0.0, 0.0, 0.0, 0.0)
    };
    let fg = if active { theme.accent_primary } else { color };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(7.0))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(lucide_icon(icon, size_px, fg))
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
        theme.bg_card_selected
    } else {
        gpui::hsla(0.0, 0.0, 0.0, 0.0)
    };
    let hover_bg = if is_active {
        theme.bg_card_selected
    } else {
        theme.bg_tab_hover
    };
    let text_color = if is_active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let icon_color = if is_active {
        theme.accent_primary
    } else {
        theme.text_muted
    };
    let accent = theme.accent_primary;
    let close_hover = theme.bg_tab_hover;
    let muted = theme.text_secondary;

    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(7.0))
        .h(px(30.0))
        .min_w(px(96.0))
        .max_w(px(204.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .bg(bg)
        .when(is_active, |el| {
            el.border_1().border_color(theme.border_subtle)
        })
        .hover(move |s| s.bg(hover_bg))
        .cursor_pointer()
        .on_click(move |_, window, cx| on_select(window, cx))
        .child(lucide_icon(FolioIcon::FileText, 13.0, icon_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.5))
                .font_weight(if is_active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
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
                .size(px(18.0))
                .rounded(px(5.0))
                .hover(move |s| s.bg(close_hover))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_close(window, cx);
                })
                .child(lucide_icon(FolioIcon::X, 11.5, muted)),
        )
        .when(is_active, |el| {
            el.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(10.0))
                    .right(px(10.0))
                    .h(px(2.0))
                    .rounded_full()
                    .bg(accent),
            )
        })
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
        .bg(theme.bg_elevated)
        .border_b_1()
        .border_color(theme.status_error)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(lucide_icon(FolioIcon::AlertTriangle, 14.0, theme.status_error))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.text_primary)
                        .child(message),
                ),
        )
        .child(svg_icon_button(
            "dismiss-toast",
            FolioIcon::X,
            13.0,
            theme.text_secondary,
            false,
            theme,
            on_dismiss,
        ))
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
                .w(px(390.0))
                .p(px(20.0))
                .rounded(px(14.0))
                .bg(theme.bg_elevated)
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
                            theme.accent_on_primary,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_presets_have_valid_positive_canonical_parameters() {
        for cfg in [
            FolioSprings::SNAPPY,
            FolioSprings::PANE,
            FolioSprings::PROPERTIES,
            FolioSprings::POP,
            FolioSprings::REDUCED_INSTANT,
        ] {
            let (omega, zeta) = cfg.canonical();
            assert!(omega.is_finite() && omega > 0.0);
            assert!(zeta.is_finite() && zeta > 0.0);
        }
        assert_eq!(FolioSprings::resolve(FolioSprings::PANE, false), FolioSprings::PANE);
        assert_eq!(
            FolioSprings::resolve(FolioSprings::PANE, true),
            FolioSprings::REDUCED_INSTANT
        );
    }
}
