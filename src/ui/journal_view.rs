use std::path::Path;
use std::sync::Arc;

use chrono::{Duration, Local, NaiveDate};
use gpui::{
    AnimationExt, AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement,
    SpringAnimation, StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};

use crate::app::journal::{MOOD_EMOJIS, format_journal_heading, mood_label, week_days_for};
use crate::app::sidebar::{categories_for_note, is_favorited_anywhere};
use crate::app::theme::Theme;
use crate::storage::config_store::{DEFAULT_FAVORITE_CATEGORY, FavoriteCategory};

use super::editor_view::EditorView;
use super::icons::{FolioIcon, lucide_icon};
use super::primitives::FolioSprings;

pub const EDITORIAL_MAX_WIDTH: f32 = 740.0;

pub fn mood_pill_surface(score: u8, selected: bool, theme: &Theme) -> (gpui::Hsla, gpui::Hsla) {
    if selected {
        (theme.mood_tint(score), theme.accent_primary)
    } else {
        (gpui::hsla(0.0, 0.0, 0.0, 0.0), gpui::hsla(0.0, 0.0, 0.0, 0.0))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct JournalUiState {
    pub selected_date: NaiveDate,
    pub week_anchor: NaiveDate,
    pub fav_picker_open: bool,
}

impl Default for JournalUiState {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            selected_date: today,
            week_anchor: today,
            fav_picker_open: false,
        }
    }
}

pub type DateCallback = Arc<dyn Fn(NaiveDate, &mut Window, &mut App)>;
pub type MoodCallback = Arc<dyn Fn(u8, &mut Window, &mut App)>;
pub type CategoryCallback = Arc<dyn Fn(String, &mut Window, &mut App)>;
pub type JournalActionCallback = Box<dyn Fn(&mut Window, &mut App)>;

pub struct JournalViewActions {
    pub on_prev_week: JournalActionCallback,
    pub on_next_week: JournalActionCallback,
    pub on_select_date: DateCallback,
    pub on_jump_today: JournalActionCallback,
    pub on_create_journal: JournalActionCallback,
    pub on_select_mood: MoodCallback,
    pub on_toggle_favorite_default: JournalActionCallback,
    pub on_toggle_favorite_picker: JournalActionCallback,
    pub on_toggle_favorite_category: CategoryCallback,
}

#[allow(clippy::too_many_arguments)]
pub fn render_journal_view(
    state: &JournalUiState,
    base_folder: &Path,
    journal_path: &Path,
    current_mood: Option<u8>,
    favorite_categories: &[FavoriteCategory],
    editor: Option<Entity<EditorView>>,
    theme: &Theme,
    actions: JournalViewActions,
) -> AnyElement {
    let today = Local::now().date_naive();
    let days = week_days_for(state.week_anchor, today, base_folder);
    let heading = format_journal_heading(state.selected_date);
    let is_today_selected = state.selected_date == today;
    let hover = theme.bg_tab_hover;

    // 1. Week strip (< Sun 20 .. Sat 26 >)
    let mut strip = div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .w_full()
        .min_w_0()
        .py(px(12.0))
        .child(
            div()
                .id("journal-prev-week")
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.0))
                .rounded(px(7.0))
                .bg(theme.bg_card)
                .border_1()
                .border_color(theme.border_hairline)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| (actions.on_prev_week)(w, cx))
                .child(lucide_icon(FolioIcon::ChevronLeft, 14.0, theme.text_secondary)),
        );

    for (idx, day) in days.into_iter().enumerate() {
        let is_selected = day.date == state.selected_date;
        let on_select = actions.on_select_date.clone();
        let date = day.date;
        let bg = if is_selected {
            theme.accent_primary
        } else {
            gpui::hsla(0.0, 0.0, 0.0, 0.0)
        };
        let label_color = if is_selected {
            theme.accent_on_primary
        } else {
            theme.text_secondary
        };
        let num_color = if is_selected {
            theme.accent_on_primary
        } else if day.is_today {
            theme.accent_primary
        } else {
            theme.text_primary
        };
        let dot_color = if is_selected {
            theme.accent_on_primary
        } else {
            theme.accent_primary
        };

        strip = strip.child(
            div()
                .id(("week-day", idx))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .flex_1()
                .min_w(px(38.0))
                .max_w(px(66.0))
                .py(px(6.0))
                .rounded(px(9.0))
                .bg(bg)
                .when(!is_selected, |el| {
                    el.border_1().border_color(if day.is_today {
                        theme.accent_soft
                    } else {
                        gpui::hsla(0.0, 0.0, 0.0, 0.0)
                    })
                })
                .cursor_pointer()
                .when(!is_selected, |el| el.hover(move |s| s.bg(hover)))
                .on_click(move |_, w, cx| on_select(date, w, cx))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(label_color)
                        .child(day.weekday_short),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(num_color)
                        .child(day.day_num.to_string()),
                )
                .child(
                    div()
                        .mt(px(3.0))
                        .size(px(4.5))
                        .rounded_full()
                        .when(day.has_journal, |el| el.bg(dot_color)),
                ),
        );
    }

    strip = strip.child(
        div()
            .id("journal-next-week")
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(7.0))
            .bg(theme.bg_card)
            .border_1()
            .border_color(theme.border_hairline)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(move |_, w, cx| (actions.on_next_week)(w, cx))
            .child(lucide_icon(FolioIcon::ChevronRight, 14.0, theme.text_secondary)),
    );

    // 2. Date header + dedicated top Mood section
    let mut mood_strip = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(10.0))
        .bg(theme.bg_card)
        .border_1()
        .border_color(theme.border_subtle)
        .child(
            div()
                .pr(px(4.0))
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(match current_mood {
                    Some(score) => format!("Mood · {}", mood_label(score)),
                    None => "Mood".to_owned(),
                }),
        );

    for (score, emoji) in MOOD_EMOJIS {
        let is_selected = current_mood == Some(score);
        let on_mood = actions.on_select_mood.clone();
        let (bg, border) = mood_pill_surface(score, is_selected, theme);
        let pill = div()
            .id(("journal-mood", score as usize))
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(7.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(16.0))
            .when(!is_selected, |el| {
                el.opacity(0.6).hover(move |s| s.opacity(1.0).bg(hover))
            })
            .cursor_pointer()
            .on_click(move |_, w, cx| on_mood(score, w, cx))
            .child(emoji);
        if is_selected {
            mood_strip = mood_strip.child(pill.with_spring(
                ("journal-mood-pop", score as usize),
                SpringAnimation::new(FolioSprings::POP).to(1.0).from(0.84),
                |el, scale| el.size(px(28.0 * scale)),
            ));
        } else {
            mood_strip = mood_strip.child(pill);
        }
    }

    let has_custom_categories = favorite_categories
        .iter()
        .any(|c| !c.name.eq_ignore_ascii_case(DEFAULT_FAVORITE_CATEGORY));
    let is_fav = is_favorited_anywhere(favorite_categories, journal_path);
    let fav_categories_for_this = categories_for_note(favorite_categories, journal_path);

    let fav_button = div()
        .relative()
        .child(
            div()
                .id("journal-fav-btn")
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(if is_fav {
                    theme.accent_soft
                } else {
                    theme.bg_card
                })
                .border_1()
                .border_color(if is_fav {
                    theme.accent_primary
                } else {
                    theme.border_subtle
                })
                .text_size(px(12.0))
                .text_color(if is_fav {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| {
                    if has_custom_categories {
                        (actions.on_toggle_favorite_picker)(w, cx);
                    } else {
                        (actions.on_toggle_favorite_default)(w, cx);
                    }
                })
                .child(lucide_icon(
                    FolioIcon::Star,
                    13.5,
                    if is_fav {
                        theme.accent_primary
                    } else {
                        theme.text_secondary
                    },
                ))
                .child(if is_fav { "Favorited" } else { "Favorite" }),
        )
        .when(state.fav_picker_open && has_custom_categories, |el| {
            let mut cat_names: Vec<String> = Vec::new();
            if !favorite_categories
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(DEFAULT_FAVORITE_CATEGORY))
            {
                cat_names.push(DEFAULT_FAVORITE_CATEGORY.to_owned());
            }
            for c in favorite_categories {
                cat_names.push(c.name.clone());
            }

            let mut menu = div()
                .id("journal-fav-picker")
                .absolute()
                .top(px(34.0))
                .right_0()
                .w(px(190.0))
                .p(px(6.0))
                .rounded(px(8.0))
                .bg(theme.bg_chrome)
                .border_1()
                .border_color(theme.border_hairline)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .on_click(|_, _, cx| cx.stop_propagation());

            for (idx, cat_name) in cat_names.into_iter().enumerate() {
                let checked = fav_categories_for_this
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(&cat_name));
                let on_cat = actions.on_toggle_favorite_category.clone();
                let name_cb = cat_name.clone();
                menu = menu.child(
                    div()
                        .id(("fav-cat-opt", idx))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .text_size(px(12.0))
                        .text_color(if checked {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        })
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| on_cat(name_cb.clone(), w, cx))
                        .child(lucide_icon(
                            if checked {
                                FolioIcon::CheckSquare
                            } else {
                                FolioIcon::Square
                            },
                            13.0,
                            if checked {
                                theme.accent_primary
                            } else {
                                theme.text_secondary
                            },
                        ))
                        .child(cat_name),
                );
            }
            el.child(menu)
        });

    let header_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .pb(px(14.0))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(28.0))
                        .text_color(theme.text_primary)
                        .child(heading),
                )
                .child(
                    div()
                        .id("journal-today-btn")
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(theme.accent_soft)
                        .text_size(px(12.5))
                        .text_color(theme.accent_primary)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| (actions.on_jump_today)(w, cx))
                        .child(if is_today_selected {
                            "Today"
                        } else {
                            "Jump to Today"
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(mood_strip)
                .child(fav_button),
        );

    // 3. Journal body: either embedded EditorView or editorial empty-state card
    let body: AnyElement = if let Some(ed) = editor {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .w_full()
            .min_w_0()
            .min_h_0()
            .rounded(px(12.0))
            .border_1()
            .border_color(theme.border_subtle)
            .overflow_hidden()
            .child(ed)
            .into_any_element()
    } else {
        div()
            .id("journal-empty-card")
            .w_full()
            .h(px(230.0))
            .rounded(px(12.0))
            .bg(theme.bg_card)
            .border_1()
            .border_dashed()
            .border_color(theme.border_subtle)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(40.0))
                    .rounded_full()
                    .bg(theme.accent_soft)
                    .child(lucide_icon(FolioIcon::CalendarDays, 18.0, theme.accent_primary)),
            )
            .child(
                div()
                    .text_size(px(13.5))
                    .text_color(theme.text_secondary)
                    .child("No Journal for this day"),
            )
            .child(
                div()
                    .id("create-daily-journal-btn")
                    .px(px(16.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(theme.accent_primary)
                    .text_size(px(12.5))
                    .text_color(theme.accent_on_primary)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.9))
                    .on_click(move |_, w, cx| (actions.on_create_journal)(w, cx))
                    .child("Create Daily Journal"),
            )
            .into_any_element()
    };

    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .min_h_0()
        .bg(theme.bg_canvas)
        .flex()
        .flex_col()
        .items_center()
        .px(px(32.0))
        .pb(px(20.0))
        .child(strip)
        .child(
            div()
                .flex_1()
                .w_full()
                .max_w(px(EDITORIAL_MAX_WIDTH))
                .min_w_0()
                .min_h_0()
                .pt(px(14.0))
                .flex()
                .flex_col()
                .child(header_row)
                .child(body),
        )
        .into_any_element()
}

pub fn shift_week(anchor: NaiveDate, weeks: i64) -> NaiveDate {
    anchor + Duration::weeks(weeks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_view_exposes_editorial_measure_and_semantic_mood_pill_surface() {
        assert!((EDITORIAL_MAX_WIDTH - 740.0).abs() < f32::EPSILON);
        let dark = Theme::dark();
        let (sel_bg, sel_border) = mood_pill_surface(5, true, &dark);
        assert_eq!(sel_bg, dark.mood_tint(5));
        assert_eq!(sel_border, dark.accent_primary);

        let (idle_bg, idle_border) = mood_pill_surface(5, false, &dark);
        assert_eq!(idle_bg.a, 0.0);
        assert_eq!(idle_border.a, 0.0);
    }
}

