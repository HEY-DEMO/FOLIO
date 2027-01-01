use gpui::{App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window, div, px};

use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::core::markdown::split_folio_meta;
use crate::core::note::Note;

fn sync_badge_style(status: &SyncStatus, theme: &Theme) -> (String, gpui::Hsla) {
    match status {
        SyncStatus::NotConnected => ("GitHub: Off".to_owned(), theme.text_secondary),
        SyncStatus::Syncing => ("Syncing…".to_owned(), theme.accent_primary),
        SyncStatus::Synced => ("Synced".to_owned(), theme.accent_primary),
        SyncStatus::PendingLocal => ("Sync: Pending".to_owned(), theme.text_primary),
        SyncStatus::OfflinePending => ("Offline (queued)".to_owned(), theme.text_secondary),
        SyncStatus::Conflict { count } => (format!("Sync: {count} conflict(s)"), theme.status_error),
        SyncStatus::Error(_) => ("Sync: Error".to_owned(), theme.status_error),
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

    let (sync_label, sync_color) = sync_badge_style(sync_status, theme);
    let hover_bg = theme.bg_tab_hover;

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .w_full()
        .h(px(26.0))
        .px(px(12.0))
        .bg(theme.bg_chrome)
        .border_t_1()
        .border_color(theme.border_hairline)
        .text_size(px(11.5))
        .text_color(theme.text_secondary)
        .child(div().truncate().child(path_text))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(format!("Ln {ln}, Col {col}"))
                .child(format!("{words} words · {chars} chars"))
                .child("UTF-8")
                .child(line_ending)
                .child("Markdown")
                .child(
                    div()
                        .id("status-sync-pill")
                        .px(px(7.0))
                        .py(px(1.5))
                        .rounded(px(4.0))
                        .text_color(sync_color)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(move |_, window, cx| on_sync_click(window, cx))
                        .child(sync_label),
                ),
        )
}
