use std::sync::{Arc, OnceLock};

use gpui::{
    App, Image, ImageFormat, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div, img, prelude::*, px,
};

use crate::app::actions::{
    OpenJournals, OpenNote, OpenSyncSettings, SaveNote, ToggleNoteList, ToggleProperties,
    ToggleTheme,
};
use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::app::workspace::{TabId, WorkspaceState};

use super::journal_view::calendar_glyph;
use super::primitives::{icon_button, tab_pill};
use super::sidebar::sidebar_toggle_icon;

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
    let (label, color) = match sync_status {
        SyncStatus::NotConnected => ("GitHub Login".to_owned(), theme.accent_primary),
        SyncStatus::Syncing => ("Syncing…".to_owned(), theme.accent_primary),
        SyncStatus::Synced => ("Sync".to_owned(), theme.text_primary),
        SyncStatus::PendingLocal => ("Sync •".to_owned(), theme.accent_primary),
        SyncStatus::OfflinePending => ("Offline".to_owned(), theme.text_secondary),
        SyncStatus::Conflict { count } => (format!("Conflict ({count})"), theme.status_error),
        SyncStatus::Error(_) => ("Sync Error".to_owned(), theme.status_error),
    };
    let hover = theme.bg_tab_hover;
    div()
        .id("github-sync-btn")
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.0))
        .px(px(9.0))
        .rounded(px(5.0))
        .bg(theme.bg_tab_active)
        .border_1()
        .border_color(theme.border_hairline)
        .text_size(px(12.0))
        .text_color(color)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(|_, window, cx| {
            window.dispatch_action(Box::new(OpenSyncSettings), cx);
        })
        .child(label)
}

#[allow(clippy::too_many_arguments)]
pub fn render_tab_bar(
    workspace: &WorkspaceState,
    journals_active: bool,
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
        theme.bg_tab_active
    } else {
        theme.bg_chrome
    };
    let journal_icon_color = if journals_active {
        theme.accent_primary
    } else {
        theme.text_secondary
    };

    let mut strip = div().flex().items_end().gap(px(4.0)).h_full().child(
        div()
            .id("journals-tab-pill")
            .relative()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(32.0))
            .px(px(12.0))
            .rounded_t(px(6.0))
            .bg(journal_bg)
            .hover(move |s| s.bg(hover_tab))
            .cursor_pointer()
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(OpenJournals), cx);
            })
            .when(journals_active, |el| {
                el.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(2.0))
                        .rounded_t(px(6.0))
                        .bg(theme.accent_primary),
                )
            })
            .child(calendar_glyph(journal_icon_color)),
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

    let theme_icon = if theme.is_dark { "☀" } else { "☾" };

    let hover_bg = theme.bg_tab_hover;
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(40.0))
        .px(px(8.0))
        .bg(theme.bg_chrome)
        .border_b_1()
        .border_color(theme.border_hairline)
        .when(cfg!(target_os = "macos"), |el| el.pl(px(74.0)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h_full()
                .child(
                    div()
                        .id("top-sidebar-toggle-btn")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.0))
                        .rounded(px(5.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(move |_, window, cx| {
                            on_toggle_sidebar(window, cx);
                        })
                        .child(sidebar_toggle_icon(theme.text_secondary)),
                )
                .child(
                    img(app_logo_image())
                        .size(px(24.0))
                        .rounded(px(5.0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(strip)
                .child(icon_button("new-note-btn", "+", theme, move |window, cx| {
                    on_new_note(window, cx);
                })),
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
                .child(icon_button("open-btn", "Open", theme, |window, cx| {
                    window.dispatch_action(Box::new(OpenNote), cx);
                }))
                .child(icon_button("save-btn", "Save", theme, |window, cx| {
                    window.dispatch_action(Box::new(SaveNote), cx);
                }))
                .child(icon_button("note-list-toggle-btn", "List", theme, |window, cx| {
                    window.dispatch_action(Box::new(ToggleNoteList), cx);
                }))
                .child(icon_button("props-toggle-btn", "Props", theme, |window, cx| {
                    window.dispatch_action(Box::new(ToggleProperties), cx);
                }))
                .child(top_bar_sync_button(sync_status, theme))
                .child(icon_button("theme-btn", theme_icon, theme, |window, cx| {
                    window.dispatch_action(Box::new(ToggleTheme), cx);
                }))
                .when(!cfg!(target_os = "macos"), |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .pl(px(6.0))
                            .child(
                                window_control_btn("win-min", "─", theme, WindowControlArea::Min, |window, _| {
                                    window.minimize_window();
                                }),
                            )
                            .child(
                                window_control_btn("win-max", "□", theme, WindowControlArea::Max, |window, _| {
                                    window.zoom_window();
                                }),
                            )
                            .child(
                                window_control_btn("win-close", "×", theme, WindowControlArea::Close, on_request_window_close),
                            ),
                    )
                }),
        )
}

fn window_control_btn(
    id: &'static str,
    label: &'static str,
    theme: &Theme,
    area: WindowControlArea,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(5.0))
        .text_size(px(12.0))
        .text_color(theme.text_secondary)
        .window_control_area(area)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label)
}
