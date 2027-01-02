use std::sync::{Arc, OnceLock};

use gpui::{
    Animation, AnimationExt as _, App, Image, ImageFormat, InteractiveElement, IntoElement,
    ObjectFit, ParentElement, StatefulInteractiveElement, Styled, Transformation, Window,
    WindowControlArea, div, img, percentage, prelude::*, px,
};

use crate::app::actions::{
    OpenCommandPalette, OpenJournals, OpenNote, OpenSettings, OpenSyncSettings, SaveNote,
    ToggleNoteList, ToggleProperties, ToggleZenMode,
};
use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::app::workspace::{TabId, WorkspaceState};

use super::icons::{FolioIcon, lucide_icon};
use super::primitives::{FolioSprings, icon_button, svg_icon_button, tab_pill};

fn app_logo_image() -> Arc<Image> {
    static LOGO: OnceLock<Arc<Image>> = OnceLock::new();
    LOGO.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../assets/icon.png").to_vec(),
        ))
    })
    .clone()
}

fn top_bar_sync_button(sync_status: &SyncStatus, theme: &Theme) -> impl IntoElement {
    let (icon_kind, label, color, spinning) = match sync_status {
        SyncStatus::NotConnected => (
            FolioIcon::CloudOff,
            "GitHub Login".to_owned(),
            theme.accent_primary,
            false,
        ),
        SyncStatus::Syncing => (
            FolioIcon::RefreshCw,
            "Syncing…".to_owned(),
            theme.accent_primary,
            true,
        ),
        SyncStatus::Synced => (
            FolioIcon::CloudCheck,
            "Synced".to_owned(),
            theme.status_success,
            false,
        ),
        SyncStatus::PendingLocal => (
            FolioIcon::RefreshCw,
            "Pending".to_owned(),
            theme.status_warning,
            false,
        ),
        SyncStatus::OfflinePending => (
            FolioIcon::CloudOff,
            "Offline".to_owned(),
            theme.status_warning,
            false,
        ),
        SyncStatus::Conflict { count } => (
            FolioIcon::AlertTriangle,
            format!("Conflict ({count})"),
            theme.status_error,
            false,
        ),
        SyncStatus::Error(_) => (
            FolioIcon::AlertTriangle,
            "Sync Error".to_owned(),
            theme.status_error,
            false,
        ),
    };
    let hover = theme.bg_tab_hover;
    let glyph: gpui::AnyElement = if spinning {
        lucide_icon(icon_kind, 13.5, color)
            .with_animation(
                "top-sync-spin",
                Animation::new(FolioSprings::SYNC_SPIN_DURATION).repeat(),
                |el, delta| el.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    } else {
        lucide_icon(icon_kind, 13.5, color).into_any_element()
    };

    div()
        .id("github-sync-btn")
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(7.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.border_subtle)
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(color)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(|_, window, cx| {
            window.dispatch_action(Box::new(OpenSyncSettings), cx);
        })
        .child(glyph)
        .child(label)
}

#[allow(clippy::too_many_arguments)]
pub fn render_tab_bar(
    workspace: &WorkspaceState,
    journals_active: bool,
    properties_open: bool,
    sync_status: &SyncStatus,
    theme: &Theme,
    cx: &App,
    on_toggle_sidebar: impl Fn(&mut Window, &mut App) + 'static,
    on_new_note: impl Fn(&mut Window, &mut App) + 'static,
    on_select_tab: impl Fn(TabId, &mut Window, &mut App) + Clone + 'static,
    on_close_tab: impl Fn(TabId, &mut Window, &mut App) + Clone + 'static,
    on_request_window_close: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let active_tab = workspace.active_tab_id();
    let hover_tab = theme.bg_tab_hover;
    let journal_bg = if journals_active {
        theme.bg_card_selected
    } else {
        gpui::hsla(0.0, 0.0, 0.0, 0.0)
    };
    let journal_icon_color = if journals_active {
        theme.accent_primary
    } else {
        theme.text_secondary
    };

    let mut strip = div().flex().items_center().gap(px(4.0)).h_full().child(
        div()
            .id("journals-tab-pill")
            .relative()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(30.0))
            .px(px(11.0))
            .rounded(px(8.0))
            .bg(journal_bg)
            .when(journals_active, |el| {
                el.border_1().border_color(theme.border_subtle)
            })
            .hover(move |s| s.bg(hover_tab))
            .cursor_pointer()
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(OpenJournals), cx);
            })
            .child(lucide_icon(
                FolioIcon::CalendarDays,
                14.0,
                journal_icon_color,
            ))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(if journals_active {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    })
                    .child("Journals"),
            )
            .when(journals_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(10.0))
                        .right(px(10.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(theme.accent_primary),
                )
            }),
    );

    for entry in workspace.tabs() {
        let tab_id = entry.id;
        let note = entry.note.read(cx);
        let title = note.title.clone();
        let is_dirty = note.is_dirty();
        let is_active = !journals_active && active_tab == Some(tab_id);
        let select_cb = on_select_tab.clone();
        let close_cb = on_close_tab.clone();

        strip = strip.child(tab_pill(
            ("tab", tab_id.0),
            title,
            is_active,
            is_dirty,
            theme,
            move |window, cx| select_cb(tab_id, window, cx),
            move |window, cx| close_cb(tab_id, window, cx),
        ));
    }

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(40.0))
        .px(px(10.0))
        .gap(px(8.0))
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.border_hairline)
        .when(cfg!(target_os = "macos"), |el| el.pl(px(74.0)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .h_full()
                .child(svg_icon_button(
                    "top-sidebar-toggle-btn",
                    FolioIcon::PanelLeft,
                    15.0,
                    theme.text_secondary,
                    false,
                    theme,
                    on_toggle_sidebar,
                ))
                .child(
                    img(app_logo_image())
                        .size(px(22.0))
                        .rounded(px(6.0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(strip)
                .child(svg_icon_button(
                    "new-note-btn",
                    FolioIcon::Plus,
                    14.5,
                    theme.text_secondary,
                    false,
                    theme,
                    on_new_note,
                )),
        )
        .child(
            div()
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .id("cmd-palette-trigger")
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .h(px(28.0))
                        .w(px(164.0))
                        .px(px(9.0))
                        .rounded(px(7.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(theme.border_subtle)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_tab_hover))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(OpenCommandPalette), cx);
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(lucide_icon(FolioIcon::Search, 13.0, theme.text_secondary))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.text_muted)
                                        .child("Search or run…"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(theme.bg_card)
                                .text_size(px(10.0))
                                .text_color(theme.text_secondary)
                                .child("Ctrl+K"),
                        ),
                )
                .child(icon_button("open-btn", "Open", theme, |window, cx| {
                    window.dispatch_action(Box::new(OpenNote), cx);
                }))
                .child(icon_button("save-btn", "Save", theme, |window, cx| {
                    window.dispatch_action(Box::new(SaveNote), cx);
                }))
                .child(svg_icon_button(
                    "note-list-toggle-btn",
                    FolioIcon::LayoutList,
                    15.0,
                    theme.text_secondary,
                    false,
                    theme,
                    |window, cx| {
                        window.dispatch_action(Box::new(ToggleNoteList), cx);
                    },
                ))
                .child(
                    div()
                        .id("props-toggle-btn")
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .h(px(28.0))
                        .px(px(8.0))
                        .rounded(px(7.0))
                        .bg(if properties_open {
                            theme.accent_soft
                        } else {
                            theme.bg_card
                        })
                        .border_1()
                        .border_color(if properties_open {
                            theme.accent_primary
                        } else {
                            theme.border_subtle
                        })
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if properties_open {
                            theme.accent_primary
                        } else {
                            theme.text_secondary
                        })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.bg_tab_hover))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(ToggleProperties), cx);
                        })
                        .child(lucide_icon(
                            FolioIcon::PanelRight,
                            14.0,
                            if properties_open {
                                theme.accent_primary
                            } else {
                                theme.text_secondary
                            },
                        ))
                        .child("Properties"),
                )
                .child(svg_icon_button(
                    "zen-mode-btn",
                    FolioIcon::Maximize2,
                    14.5,
                    theme.text_secondary,
                    false,
                    theme,
                    |window, cx| {
                        window.dispatch_action(Box::new(ToggleZenMode), cx);
                    },
                ))
                .child(top_bar_sync_button(sync_status, theme))
                .child(svg_icon_button(
                    "settings-btn",
                    FolioIcon::Settings,
                    15.5,
                    theme.text_secondary,
                    false,
                    theme,
                    |window, cx| {
                        window.dispatch_action(Box::new(OpenSettings), cx);
                    },
                ))
                .when(!cfg!(target_os = "macos"), |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .pl(px(6.0))
                            .child(window_control_btn(
                                "win-min",
                                FolioIcon::Minus,
                                false,
                                theme,
                                WindowControlArea::Min,
                                |window, _| {
                                    window.minimize_window();
                                },
                            ))
                            .child(window_control_btn(
                                "win-max",
                                FolioIcon::Square,
                                false,
                                theme,
                                WindowControlArea::Max,
                                |window, _| {
                                    window.zoom_window();
                                },
                            ))
                            .child(window_control_btn(
                                "win-close",
                                FolioIcon::X,
                                true,
                                theme,
                                WindowControlArea::Close,
                                on_request_window_close,
                            )),
                    )
                }),
        )
}

fn window_control_btn(
    id: &'static str,
    icon: FolioIcon,
    is_close: bool,
    theme: &Theme,
    area: WindowControlArea,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = if is_close {
        theme.status_error
    } else {
        theme.bg_tab_hover
    };
    let fg = theme.text_secondary;
    let icon_hover = if is_close {
        gpui::rgb(0xFFFFFF).into()
    } else {
        fg
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(30.0))
        .h(px(28.0))
        .rounded(px(6.0))
        .window_control_area(area)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).text_color(icon_hover))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(lucide_icon(icon, 12.5, fg))
}
