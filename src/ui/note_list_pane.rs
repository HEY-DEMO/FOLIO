use std::path::PathBuf;
use std::rc::Rc;

use chrono::{Datelike, Local, NaiveDate};
use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgb, rgba,
};

use crate::app::index::{
    HeatmapDay, NoteCardSummary, NoteListFilter, NoteListScope, NoteSortOrder, WorkspaceIndex,
};
use crate::app::journal::MOOD_EMOJIS;
use crate::app::metadata::NoteColor;
use crate::app::theme::Theme;
use crate::app::trash::{TrashItem, TrashKind};
use crate::storage::platform::canonical_path_key;

pub const NOTE_LIST_WIDTH: f32 = 278.0;

#[derive(Clone, Debug)]
pub struct NoteListUiState {
    pub is_open: bool,
    pub trash_mode: bool,
    pub filter: NoteListFilter,
    pub search_active: bool,
    pub heatmap_year: i32,
    pub heatmap_month: u32,
}

impl Default for NoteListUiState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            is_open: true,
            trash_mode: false,
            filter: NoteListFilter {
                scope: NoteListScope::Journals,
                search_query: String::new(),
                sort: NoteSortOrder::UpdatedDesc,
            },
            search_active: false,
            heatmap_year: today.year(),
            heatmap_month: today.month(),
        }
    }
}

pub type NoteListPathCb = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;
pub type NoteListStringCb = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type NoteListScopeCb = Rc<dyn Fn(NoteListScope, &mut Window, &mut App)>;
pub type NoteListDateCb = Rc<dyn Fn(NaiveDate, &mut Window, &mut App)>;
pub type NoteListActionCb = Box<dyn Fn(&mut Window, &mut App)>;
pub type NoteListKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct NoteListActions {
    pub on_close: NoteListActionCb,
    pub on_new_note: NoteListActionCb,
    pub on_set_scope: NoteListScopeCb,
    pub on_cycle_sort: NoteListActionCb,
    pub on_focus_search: NoteListActionCb,
    pub on_clear_search: NoteListActionCb,
    pub on_prev_month: NoteListActionCb,
    pub on_next_month: NoteListActionCb,
    pub on_select_heatmap_date: NoteListDateCb,
    pub on_open_card: NoteListPathCb,
    pub on_restore_trash: NoteListStringCb,
    pub on_delete_trash_forever: NoteListStringCb,
    pub on_empty_trash: NoteListActionCb,
    pub on_open_insights: NoteListActionCb,
    pub on_key_down: NoteListKeyCb,
}

pub fn note_color_hsla(color: NoteColor) -> gpui::Hsla {
    match color {
        NoteColor::Red => rgb(0xef4444).into(),
        NoteColor::Orange => rgb(0xf97316).into(),
        NoteColor::Yellow => rgb(0xeab308).into(),
        NoteColor::Green => rgb(0x22c55e).into(),
        NoteColor::Blue => rgb(0x3b82f6).into(),
        NoteColor::Purple => rgb(0xa855f7).into(),
        NoteColor::Pink => rgb(0xec4899).into(),
        NoteColor::Gray => rgb(0x94a3b8).into(),
    }
}

fn scope_heading(scope: &NoteListScope) -> String {
    match scope {
        NoteListScope::AllNotes => "All Notes".to_owned(),
        NoteListScope::Journals => "Journals".to_owned(),
        NoteListScope::Favorites => "Favorites".to_owned(),
        NoteListScope::Archive => "Archive".to_owned(),
        NoteListScope::Tag(t) => format!("#{t}"),
        NoteListScope::Color(c) => format!("Color: {}", c.as_str()),
        NoteListScope::Folder(rel) => rel.clone(),
    }
}

fn sort_label(sort: NoteSortOrder) -> &'static str {
    match sort {
        NoteSortOrder::UpdatedDesc => "Recent",
        NoteSortOrder::CreatedDesc => "Created",
        NoteSortOrder::TitleAsc => "A–Z",
    }
}

fn month_label(year: i32, month: u32) -> String {
    NaiveDate::from_ymd_opt(year, month, 1)
        .map(|d| d.format("%B %Y").to_string())
        .unwrap_or_else(|| format!("{year}-{month:02}"))
}

fn mood_emoji_for(score: Option<u8>) -> Option<&'static str> {
    let s = score?;
    MOOD_EMOJIS.iter().find(|(n, _)| *n == s).map(|(_, e)| *e)
}

fn heatmap_cell_bg(day: &HeatmapDay, theme: &Theme) -> gpui::Hsla {
    match day.mood {
        Some(1) => rgba(0xef444455).into(),
        Some(2) => rgba(0xf9731655).into(),
        Some(3) => rgba(0xeab30855).into(),
        Some(4) => rgba(0x22c55e66).into(),
        Some(5) => rgba(0x3b82f688).into(),
        _ => match day.activity_level {
            0 => theme.bg_chrome,
            1 => rgba(0x60a5fa30).into(),
            2 => rgba(0x60a5fa55).into(),
            3 => rgba(0x60a5fa80).into(),
            _ => rgb(0x3b82f6).into(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_note_list_pane(
    state: &NoteListUiState,
    index: &WorkspaceIndex,
    trash_items: &[TrashItem],
    active_path: Option<&PathBuf>,
    selected_journal_iso: &str,
    theme: &Theme,
    actions: NoteListActions,
) -> AnyElement {
    if !state.is_open {
        return div().w(px(0.0)).overflow_hidden().into_any_element();
    }

    let hover = theme.bg_tab_hover;
    if state.trash_mode {
        return render_trash_pane(trash_items, theme, actions);
    }

    let cards = index.query(&state.filter);
    let active_canon = active_path.map(|p| canonical_path_key(p));
    let is_journals = state.filter.scope == NoteListScope::Journals;
    let mut header_chips = div().flex().items_center().flex_wrap().gap(px(4.0));
    for (id, label, target_scope) in [
        ("nlp-scope-all", "All", NoteListScope::AllNotes),
        ("nlp-scope-journals", "Journals", NoteListScope::Journals),
        ("nlp-scope-favs", "Favs", NoteListScope::Favorites),
        ("nlp-scope-archive", "Archive", NoteListScope::Archive),
    ] {
        let selected = state.filter.scope == target_scope;
        let cb = actions.on_set_scope.clone();
        header_chips = header_chips.child(
            div()
                .id(id)
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .text_size(px(11.0))
                .cursor_pointer()
                .bg(if selected {
                    theme.bg_card_selected
                } else {
                    theme.bg_list_pane
                })
                .border_1()
                .border_color(if selected {
                    theme.accent_primary
                } else {
                    theme.border_hairline
                })
                .text_color(if selected {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| cb(target_scope.clone(), w, cx))
                .child(label),
        );
    }

    let search_label = if state.filter.search_query.is_empty() {
        "Search notes…".to_owned()
    } else {
        state.filter.search_query.clone()
    };

    let mut pane = div()
        .id("note-list-pane")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(NOTE_LIST_WIDTH))
        .h_full()
        .bg(theme.bg_list_pane)
        .border_r_1()
        .border_color(theme.border_hairline)
        .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .p(px(10.0))
                .border_b_1()
                .border_color(theme.border_hairline)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(scope_heading(&state.filter.scope)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .when(is_journals, |el| {
                                    el.child(
                                        div()
                                            .id("nlp-insights-btn")
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(theme.bg_chrome)
                                            .border_1()
                                            .border_color(theme.border_hairline)
                                            .text_size(px(11.0))
                                            .text_color(theme.accent_primary)
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .on_click(move |_, w, cx| (actions.on_open_insights)(w, cx))
                                            .child("Insights"),
                                    )
                                })
                                .child(
                                    div()
                                        .id("nlp-sort-btn")
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        .rounded(px(5.0))
                                        .bg(theme.bg_chrome)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(11.0))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| (actions.on_cycle_sort)(w, cx))
                                        .child(sort_label(state.filter.sort)),
                                )
                                .child(
                                    div()
                                        .id("nlp-new-btn")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(24.0))
                                        .rounded(px(5.0))
                                        .bg(theme.bg_chrome)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(13.0))
                                        .text_color(theme.text_primary)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| (actions.on_new_note)(w, cx))
                                        .child("+"),
                                )
                                .child(
                                    div()
                                        .id("nlp-close-btn")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(24.0))
                                        .rounded(px(5.0))
                                        .text_size(px(12.0))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| (actions.on_close)(w, cx))
                                        .child("×"),
                                ),
                        ),
                )
                .child(header_chips)
                .child(
                    div()
                        .id("nlp-search-box")
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(6.0))
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(if state.search_active {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .cursor_text()
                        .on_click(move |_, w, cx| (actions.on_focus_search)(w, cx))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(if state.filter.search_query.is_empty() {
                                    theme.text_muted
                                } else {
                                    theme.text_primary
                                })
                                .truncate()
                                .child(search_label),
                        )
                        .when(!state.filter.search_query.is_empty(), |el| {
                            el.child(
                                div()
                                    .id("nlp-search-clear")
                                    .px(px(4.0))
                                    .text_size(px(12.0))
                                    .text_color(theme.text_secondary)
                                    .cursor_pointer()
                                    .on_click(move |_, w, cx| {
                                        cx.stop_propagation();
                                        (actions.on_clear_search)(w, cx);
                                    })
                                    .child("×"),
                            )
                        }),
                ),
        );

    if is_journals {
        let hm = index.monthly_heatmap(state.heatmap_year, state.heatmap_month);
        let mut grid = div().flex().flex_col().gap(px(4.0));
        let mut wd_row = div().flex().items_center().justify_between();
        for wd in ["S", "M", "T", "W", "T", "F", "S"] {
            wd_row = wd_row.child(
                div()
                    .w(px(30.0))
                    .text_center()
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(wd),
            );
        }
        grid = grid.child(wd_row);

        let mut cells: Vec<AnyElement> = (0..hm.first_weekday_sun0)
            .map(|_| div().size(px(30.0)).into_any_element())
            .collect();
        for day in &hm.days {
            let is_sel = day.date == selected_journal_iso;
            let bg = heatmap_cell_bg(day, theme);
            let sel_date = NaiveDate::parse_from_str(&day.date, "%Y-%m-%d").ok();
            let cb = actions.on_select_heatmap_date.clone();
            cells.push(
                div()
                    .id(("hm-day", day.day_of_month as usize))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.0))
                    .rounded(px(6.0))
                    .bg(bg)
                    .border_1()
                    .border_color(if is_sel {
                        theme.accent_primary
                    } else if day.has_journal {
                        theme.border_hairline
                    } else {
                        rgba(0x00000000).into()
                    })
                    .text_size(px(11.0))
                    .text_color(if day.has_journal || is_sel {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    })
                    .cursor_pointer()
                    .hover(move |s| s.border_color(theme.accent_primary))
                    .on_click(move |_, w, cx| {
                        if let Some(d) = sel_date {
                            cb(d, w, cx);
                        }
                    })
                    .child(format!("{}", day.day_of_month))
                    .into_any_element(),
            );
        }
        while !cells.len().is_multiple_of(7) {
            cells.push(div().size(px(30.0)).into_any_element());
        }
        for row_chunk in cells.chunks_mut(7) {
            let mut row = div().flex().items_center().justify_between();
            for cell in row_chunk.iter_mut() {
                let placeholder = div().into_any_element();
                row = row.child(std::mem::replace(cell, placeholder));
            }
            grid = grid.child(row);
        }

        pane = pane.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .p(px(10.0))
                .border_b_1()
                .border_color(theme.border_hairline)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .id("hm-prev-month")
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| (actions.on_prev_month)(w, cx))
                                .child("‹"),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(month_label(hm.year, hm.month)),
                        )
                        .child(
                            div()
                                .id("hm-next-month")
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .text_size(px(12.0))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| (actions.on_next_month)(w, cx))
                                .child("›"),
                        ),
                )
                .child(grid),
        );
    }

    let mut list = div()
        .id("nlp-card-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(8.0));

    if cards.is_empty() {
        list = list.child(
            div()
                .py(px(24.0))
                .px(px(12.0))
                .text_center()
                .text_size(px(12.0))
                .text_color(theme.text_muted)
                .child("No matching notes yet."),
        );
    } else {
        for (idx, card) in cards.into_iter().enumerate() {
            list = list.child(render_note_card(
                idx,
                card,
                active_canon.as_ref(),
                theme,
                actions.on_open_card.clone(),
            ));
        }
    }

    pane.child(list).into_any_element()
}

fn render_trash_pane(
    trash_items: &[TrashItem],
    theme: &Theme,
    actions: NoteListActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let mut list = div()
        .id("nlp-trash-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(8.0));

    if trash_items.is_empty() {
        list = list.child(
            div()
                .py(px(28.0))
                .px(px(12.0))
                .text_center()
                .text_size(px(12.0))
                .text_color(theme.text_muted)
                .child("Trash is empty."),
        );
    } else {
        for (idx, item) in trash_items.iter().enumerate() {
            let restore_cb = actions.on_restore_trash.clone();
            let delete_cb = actions.on_delete_trash_forever.clone();
            let id_restore = item.id.clone();
            let id_delete = item.id.clone();
            let kind_badge = match item.kind {
                TrashKind::Note => "Note",
                TrashKind::Folder => "Folder",
            };
            let date_label = chrono::DateTime::from_timestamp(item.deleted_at_epoch_secs as i64, 0)
                .map(|dt| dt.with_timezone(&chrono::Local).format("%b %d, %H:%M").to_string())
                .unwrap_or_else(|| "Recently".to_owned());

            list = list.child(
                div()
                    .id(("nlp-trash-item", idx))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .p(px(9.0))
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.text_primary)
                                    .truncate()
                                    .child(item.title.clone()),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(theme.bg_chrome)
                                    .text_size(px(10.0))
                                    .text_color(theme.text_secondary)
                                    .child(kind_badge),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_muted)
                            .truncate()
                            .child(format!("{} · {}", item.original_rel_path, date_label)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id(("nlp-trash-restore", idx))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(theme.bg_card_selected)
                                    .border_1()
                                    .border_color(theme.accent_primary)
                                    .text_size(px(11.0))
                                    .text_color(theme.accent_primary)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(move |_, w, cx| restore_cb(id_restore.clone(), w, cx))
                                    .child("Restore"),
                            )
                            .child(
                                div()
                                    .id(("nlp-trash-delete", idx))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(theme.bg_chrome)
                                    .border_1()
                                    .border_color(theme.border_hairline)
                                    .text_size(px(11.0))
                                    .text_color(rgb(0xef4444))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(move |_, w, cx| delete_cb(id_delete.clone(), w, cx))
                                    .child("Delete Forever"),
                            ),
                    ),
            );
        }
    }

    div()
        .id("note-list-pane")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(NOTE_LIST_WIDTH))
        .h_full()
        .bg(theme.bg_list_pane)
        .border_r_1()
        .border_color(theme.border_hairline)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .p(px(10.0))
                .border_b_1()
                .border_color(theme.border_hairline)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(format!("Trash ({})", trash_items.len())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when(!trash_items.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .id("nlp-empty-trash-btn")
                                            .px(px(7.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(theme.bg_chrome)
                                            .border_1()
                                            .border_color(theme.border_hairline)
                                            .text_size(px(11.0))
                                            .text_color(rgb(0xef4444))
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover))
                                            .on_click(move |_, w, cx| {
                                                (actions.on_empty_trash)(w, cx);
                                            })
                                            .child("Empty"),
                                    )
                                })
                                .child(
                                    div()
                                        .id("nlp-trash-close-btn")
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(24.0))
                                        .rounded(px(5.0))
                                        .text_size(px(12.5))
                                        .text_color(theme.text_secondary)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| (actions.on_close)(w, cx))
                                        .child("×"),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child("Items remain for 30 days before auto-purge."),
                ),
        )
        .child(list)
        .into_any_element()
}

fn render_note_card(
    idx: usize,
    card: NoteCardSummary,
    active_canon: Option<&PathBuf>,
    theme: &Theme,
    on_open: NoteListPathCb,
) -> AnyElement {
    let selected = active_canon.is_some_and(|p| p == &card.path);
    let hover = theme.bg_tab_hover;
    let path = card.path.clone();
    let mood_str = mood_emoji_for(card.mood);
    let stripe_color = card.color.map(note_color_hsla);

    let mut card_div = div()
        .id(("nlp-card", idx))
        .flex()
        .overflow_hidden()
        .rounded(px(8.0))
        .bg(if selected {
            theme.bg_card_selected
        } else {
            theme.bg_canvas
        })
        .border_1()
        .border_color(if selected {
            theme.accent_primary
        } else {
            theme.border_hairline
        })
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, w, cx| on_open(path.clone(), w, cx));

    if let Some(accent) = stripe_color {
        card_div = card_div.child(div().w(px(3.5)).flex_shrink_0().bg(accent));
    }

    let mut inner = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .p(px(9.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(card.title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .when(card.locked, |el| {
                            el.child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.accent_primary)
                                    .child("🔒"),
                            )
                        })
                        .when(card.pinned, |el| {
                            el.child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(theme.accent_primary)
                                    .child("PIN"),
                            )
                        })
                        .when_some(mood_str, |el, em| {
                            el.child(div().text_size(px(12.0)).child(em))
                        })
                        .when(card.is_favorited, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme.accent_primary)
                                    .child("★"),
                            )
                        })
                        .when(card.has_memory_images, |el| {
                            el.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(theme.text_secondary)
                                    .child("IMG"),
                            )
                        }),
                ),
        )
        .when(!card.snippet.is_empty(), |el| {
            el.child(
                div()
                    .text_size(px(11.5))
                    .text_color(theme.text_secondary)
                    .truncate()
                    .child(card.snippet),
            )
        });

    if !card.tags.is_empty() || card.weather.is_some() || card.location.is_some() {
        let mut pill_row = div().flex().items_center().flex_wrap().gap(px(4.0));
        for t in card.tags.iter().take(3) {
            pill_row = pill_row.child(
                div()
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_chrome)
                    .text_size(px(10.0))
                    .text_color(theme.text_secondary)
                    .child(format!("#{t}")),
            );
        }
        if let Some(w) = &card.weather {
            pill_row = pill_row.child(
                div()
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_chrome)
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(w.clone()),
            );
        }
        if let Some(loc) = &card.location {
            pill_row = pill_row.child(
                div()
                    .px(px(5.0))
                    .py(px(1.0))
                    .rounded(px(4.0))
                    .bg(theme.bg_chrome)
                    .text_size(px(10.0))
                    .text_color(theme.text_muted)
                    .child(loc.clone()),
            );
        }
        inner = inner.child(pill_row);
    }

    inner = inner.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(10.5))
            .text_color(theme.text_muted)
            .child(card.journal_date.unwrap_or(card.relative_path))
            .child(format!("{} w", card.word_count)),
    );

    card_div.child(inner).into_any_element()
}
