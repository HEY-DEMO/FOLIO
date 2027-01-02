use gpui::{
    Animation, AnimationExt as _, App, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Transformation, Window, div, percentage, px,
};

use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::core::markdown::split_folio_meta;
use crate::core::note::Note;

use super::icons::{FolioIcon, lucide_icon};
use super::primitives::FolioSprings;

fn sync_badge_style(status: &SyncStatus, theme: &Theme) -> (FolioIcon, String, gpui::Hsla, bool) {
    match status {
        SyncStatus::NotConnected => (
            FolioIcon::CloudOff,
            "Local only".to_owned(),
            theme.text_muted,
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
            "Offline (queued)".to_owned(),
            theme.status_warning,
            false,
        ),
        SyncStatus::Conflict { count } => (
            FolioIcon::AlertTriangle,
            format!("{count} conflict(s)"),
            theme.status_error,
            false,
        ),
        SyncStatus::Error(_) => (
            FolioIcon::AlertTriangle,
            "Sync error".to_owned(),
            theme.status_error,
            false,
        ),
    }
}

pub fn render_status_bar(
    note: Option<&Note>,
    sync_status: &SyncStatus,
    theme: &Theme,
    on_sync_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (path_text, ln, col, words, chars, line_ending) = if let Some(note) = note {
        let buf = note.buffer();
        let (ln, col) = buf.cursor_line_col();
        let full = buf.text();
        let (body, _) = split_folio_meta(&full);
        let path_display = note
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| note.title.clone());
        (
            path_display,
            ln,
            col,
            body.split_whitespace().count(),
            body.chars().count(),
            buf.line_ending().label(),
        )
    } else {
        ("No Note open".to_owned(), 1, 1, 0, 0, "LF")
    };

    let (sync_icon, sync_label, sync_color, spinning) = sync_badge_style(sync_status, theme);
    let hover_bg = theme.bg_tab_hover;
    let glyph: gpui::AnyElement = if spinning {
        lucide_icon(sync_icon, 12.0, sync_color)
            .with_animation(
                "status-sync-spin",
                Animation::new(FolioSprings::SYNC_SPIN_DURATION).repeat(),
                |el, delta| el.with_transformation(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
    } else {
        lucide_icon(sync_icon, 12.0, sync_color).into_any_element()
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(26.0))
        .px(px(14.0))
        .bg(theme.bg_chrome)
        .border_t_1()
        .border_color(theme.border_hairline)
        .text_size(px(11.5))
        .text_color(theme.text_muted)
        .child(div().truncate().child(path_text))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(format!("Ln {ln}, Col {col}"))
                .child(format!("{words} w · {chars} ch"))
                .child(line_ending)
                .child(
                    div()
                        .id("status-sync-pill")
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .px(px(7.0))
                        .py(px(1.5))
                        .rounded(px(5.0))
                        .text_color(sync_color)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(move |_, window, cx| on_sync_click(window, cx))
                        .child(glyph)
                        .child(sync_label),
                ),
        )
}
