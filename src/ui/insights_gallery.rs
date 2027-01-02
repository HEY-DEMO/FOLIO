use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnimationExt, AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ObjectFit, ParentElement, Point, Pixels, SpringAnimation,
    StatefulInteractiveElement, Styled, Window, div, img, prelude::*, px, rgb, rgba,
};

use crate::app::analytics::MoodInsightsReport;
use crate::app::journal::MOOD_EMOJIS;
use crate::app::theme::Theme;
use crate::storage::assets::MemoryGalleryItem;

use super::icons::{FolioIcon, lucide_icon};
use super::primitives::FolioSprings;

#[derive(Clone, Debug)]
pub struct MoodInsightsModalState {
    pub window_days: Option<u32>,
    pub report: MoodInsightsReport,
    pub focus: FocusHandle,
}

#[derive(Clone, Debug)]
pub struct MemoryGalleryModalState {
    pub filter: String,
    pub items: Vec<MemoryGalleryItem>,
    pub lightbox_index: Option<usize>,
    pub context_menu: Option<(MemoryGalleryItem, Point<Pixels>)>,
    pub focus: FocusHandle,
}

impl MemoryGalleryModalState {
    pub fn filtered_items(&self) -> Vec<MemoryGalleryItem> {
        let needle = self.filter.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.items.clone();
        }
        self.items
            .iter()
            .filter(|it| {
                it.alt.to_ascii_lowercase().contains(&needle)
                    || it
                        .parent_title
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&needle)
                    || it
                        .journal_date
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&needle)
            })
            .cloned()
            .collect()
    }
}

pub type GallerySimpleCb = Box<dyn Fn(&mut Window, &mut App)>;
pub type GallerySharedSimpleCb = Rc<dyn Fn(&mut Window, &mut App)>;
pub type GalleryWindowCb = Rc<dyn Fn(Option<u32>, &mut Window, &mut App)>;
pub type GalleryStringCb = Rc<dyn Fn(String, &mut Window, &mut App)>;
pub type GalleryIndexCb = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub type GalleryStepCb = Rc<dyn Fn(isize, &mut Window, &mut App)>;
pub type GalleryPathCb = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;
pub type GalleryContextCb = Rc<dyn Fn(GalleryContextAction, &mut Window, &mut App)>;
pub type GalleryKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct MoodInsightsActions {
    pub on_close: GallerySharedSimpleCb,
    pub on_select_window: GalleryWindowCb,
    pub on_open_note_rel: GalleryStringCb,
    pub on_key_down: GalleryKeyCb,
}

#[derive(Clone, Debug)]
pub enum GalleryContextAction {
    OpenMenu(MemoryGalleryItem, Point<Pixels>),
    CloseMenu,
    ShareCopyImage(MemoryGalleryItem),
    SaveImageAs(MemoryGalleryItem),
    RevealInExplorer(MemoryGalleryItem),
    OpenNote(PathBuf),
}

pub fn clamp_gallery_menu_origin(
    pos_x: f32,
    pos_y: f32,
    viewport_w: f32,
    viewport_h: f32,
) -> (f32, f32) {
    const MENU_W: f32 = 204.0;
    const MENU_H: f32 = 176.0;
    let max_x = (viewport_w - MENU_W - 12.0).max(12.0);
    let max_y = (viewport_h - MENU_H - 12.0).max(12.0);
    (pos_x.clamp(12.0, max_x), pos_y.clamp(12.0, max_y))
}

pub struct MemoryGalleryActions {
    pub on_close: GallerySimpleCb,
    pub on_open_lightbox: GalleryIndexCb,
    pub on_close_lightbox: GallerySimpleCb,
    pub on_step_lightbox: GalleryStepCb,
    pub on_open_parent: GalleryPathCb,
    pub on_context_action: GalleryContextCb,
    pub on_clear_filter: GallerySimpleCb,
    pub on_key_down: GalleryKeyCb,
}

fn mood_color(score: u8) -> gpui::Hsla {
    match score {
        1 => rgb(0xef4444).into(),
        2 => rgb(0xf97316).into(),
        3 => rgb(0xeab308).into(),
        4 => rgb(0x22c55e).into(),
        _ => rgb(0x3b82f6).into(),
    }
}

fn emoji_for_score(score: u8) -> &'static str {
    MOOD_EMOJIS
        .iter()
        .find(|(s, _)| *s == score)
        .map_or("😐", |(_, e)| *e)
}

pub fn render_mood_insights_modal(
    state: &MoodInsightsModalState,
    theme: &Theme,
    actions: MoodInsightsActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let avg_text = if state.report.total_rated_entries == 0 {
        "—".to_owned()
    } else {
        format!(
            "{}.{:02}",
            state.report.average_mood_x100 / 100,
            state.report.average_mood_x100 % 100
        )
    };

    let max_bucket = state
        .report
        .distribution
        .iter()
        .map(|d| d.count)
        .max()
        .unwrap_or(1)
        .max(1);

    let mut dist_col = div().flex().flex_col().gap(px(6.0));
    for bucket in &state.report.distribution {
        let pct = (bucket.count as f32 / max_bucket as f32).clamp(0.0, 1.0);
        let fill_w = (220.0 * pct).max(if bucket.count > 0 { 12.0 } else { 0.0 });
        dist_col = dist_col.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().w(px(26.0)).text_size(px(14.0)).child(emoji_for_score(bucket.score)))
                .child(
                    div()
                        .w(px(220.0))
                        .h(px(10.0))
                        .rounded(px(5.0))
                        .bg(theme.bg_canvas)
                        .overflow_hidden()
                        .child(
                            div()
                                .w(px(fill_w))
                                .h_full()
                                .rounded(px(5.0))
                                .bg(mood_color(bucket.score)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child(format!("{}", bucket.count)),
                ),
        );
    }

    let mut trend_rows = div().flex().flex_col().gap(px(5.0));
    for (idx, pt) in state.report.trend.iter().rev().take(8).enumerate() {
        let open_cb = actions.on_open_note_rel.clone();
        let rel = pt.note_rel_path.clone();
        trend_rows = trend_rows.child(
            div()
                .id(("ins-trend", idx))
                .flex()
                .items_center()
                .justify_between()
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(6.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| open_cb(rel.clone(), w, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().text_size(px(13.0)).child(emoji_for_score(pt.mood)))
                        .child(div().text_size(px(12.0)).text_color(theme.text_primary).child(pt.date.clone())),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .child(pt.weather.clone().unwrap_or_default()),
                ),
        );
    }

    let mut weather_row = div().flex().flex_wrap().gap(px(6.0));
    for w in &state.report.weather_breakdown {
        weather_row = weather_row.child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .text_size(px(11.5))
                .text_color(theme.text_secondary)
                .child(format!(
                    "{} · {}d · ★ {}.{:02}",
                    w.weather,
                    w.entry_count,
                    w.average_mood_x100 / 100,
                    w.average_mood_x100 % 100
                )),
        );
    }

    let mut window_chips = div().flex().items_center().gap(px(6.0));
    for (i, (label, win)) in [
        ("7 Days", Some(7)),
        ("30 Days", Some(30)),
        ("All Time", None),
    ]
    .into_iter()
    .enumerate()
    {
        let selected = state.window_days == win;
        let cb = actions.on_select_window.clone();
        window_chips = window_chips.child(
            div()
                .id(("ins-win", i))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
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
                .text_size(px(11.5))
                .text_color(if selected {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .on_click(move |_, w, cx| cb(win, w, cx))
                .child(label),
        );
    }

    let close_backdrop = actions.on_close.clone();
    let close_btn = actions.on_close;

    div()
        .id("mood-insights-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(move |_, w, cx| close_backdrop(w, cx))
        .child(
            div()
                .id("mood-insights-dialog")
                .track_focus(&state.focus)
                .w(px(560.0))
                .max_h(px(640.0))
                .overflow_y_scroll()
                .rounded(px(12.0))
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.border_subtle)
                .shadow_lg()
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
                .with_spring(
                    "ins-dialog-pop",
                    SpringAnimation::new(FolioSprings::POP).to(1.0).from(0.84),
                    |el, v| el.opacity(v),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child("Mood Insights & Streaks"),
                        )
                        .child(
                            div()
                                .id("ins-close")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(26.0))
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| close_btn(w, cx))
                                .child(lucide_icon(FolioIcon::X, 15.0, theme.text_secondary)),
                        ),
                )
                .child(window_chips)
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(stat_tile("Entries", format!("{}", state.report.total_rated_entries), theme))
                        .child(stat_tile("Avg Mood", avg_text, theme))
                        .child(stat_tile("Streak", format!("{}d", state.report.current_streak_days), theme))
                        .child(stat_tile("Best", format!("{}d", state.report.longest_streak_days), theme)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(div().text_size(px(12.0)).font_weight(gpui::FontWeight::MEDIUM).text_color(theme.text_secondary).child("Mood Distribution"))
                        .child(dist_col),
                )
                .when(!state.report.weather_breakdown.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_size(px(12.0)).font_weight(gpui::FontWeight::MEDIUM).text_color(theme.text_secondary).child("Weather Context"))
                            .child(weather_row),
                    )
                })
                .when(!state.report.trend.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(div().text_size(px(12.0)).font_weight(gpui::FontWeight::MEDIUM).text_color(theme.text_secondary).child("Recent Check-ins"))
                            .child(trend_rows),
                    )
                }),
        )
        .into_any_element()
}

fn stat_tile(label: &str, value: String, theme: &Theme) -> impl IntoElement {
    div()
        .flex_1()
        .p(px(10.0))
        .rounded(px(8.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.border_hairline)
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(div().text_size(px(11.0)).text_color(theme.text_muted).child(label.to_owned()))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_primary)
                .child(value),
        )
}

pub fn render_memory_gallery_modal(
    state: &MemoryGalleryModalState,
    theme: &Theme,
    actions: MemoryGalleryActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let filtered = state.filtered_items();
    let lightbox = state.lightbox_index.and_then(|idx| filtered.get(idx).cloned());

    let mut grid = div().flex().flex_wrap().gap(px(10.0));
    for (idx, item) in filtered.iter().enumerate() {
        let open_lb = actions.on_open_lightbox.clone();
        let ctx_menu_cb = actions.on_context_action.clone();
        let item_for_ctx = item.clone();
        let subtitle = item
            .journal_date
            .clone()
            .or_else(|| item.parent_title.clone())
            .unwrap_or_else(|| "Unlinked asset".to_owned());
        grid = grid.child(
            div()
                .id(("mem-tile", idx))
                .w(px(156.0))
                .rounded(px(8.0))
                .overflow_hidden()
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .cursor_pointer()
                .hover(move |s| s.border_color(theme.accent_primary))
                .on_mouse_down(MouseButton::Right, move |ev, w, cx| {
                    cx.stop_propagation();
                    ctx_menu_cb(
                        GalleryContextAction::OpenMenu(item_for_ctx.clone(), ev.position),
                        w,
                        cx,
                    );
                })
                .on_click(move |_, w, cx| open_lb(idx, w, cx))
                .child(
                    img(item.image_path.clone())
                        .w_full()
                        .h(px(116.0))
                        .object_fit(ObjectFit::Cover),
                )
                .child(
                    div()
                        .p(px(7.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .truncate()
                                .child(item.alt.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(theme.text_muted)
                                .truncate()
                                .child(subtitle),
                        ),
                ),
        );
    }

    let close_cb = actions.on_close;
    let close_lb_cb = actions.on_close_lightbox;
    let step_prev = actions.on_step_lightbox.clone();
    let step_next = actions.on_step_lightbox;
    let open_parent_cb = actions.on_open_parent;
    let ctx_cb = actions.on_context_action.clone();
    let dismiss_ctx_cb = actions.on_context_action;

    let mut backdrop = div()
        .id("memory-gallery-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(move |_, w, cx| (close_cb)(w, cx))
        .child(
            div()
                .id("memory-gallery-dialog")
                .track_focus(&state.focus)
                .w(px(720.0))
                .max_h(px(660.0))
                .overflow_y_scroll()
                .rounded(px(12.0))
                .bg(theme.bg_elevated)
                .border_1()
                .border_color(theme.border_subtle)
                .shadow_lg()
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click({
                    let close_ctx = dismiss_ctx_cb.clone();
                    move |_, w, cx| {
                        cx.stop_propagation();
                        close_ctx(GalleryContextAction::CloseMenu, w, cx);
                    }
                })
                .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
                .with_spring(
                    "mem-dialog-pop",
                    SpringAnimation::new(FolioSprings::POP).to(1.0).from(0.84),
                    |el, v| el.opacity(v),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_primary)
                                .child(format!("Memory Gallery ({})", filtered.len())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(11.5))
                                        .text_color(if state.filter.is_empty() {
                                            theme.text_muted
                                        } else {
                                            theme.text_primary
                                        })
                                        .child(if state.filter.is_empty() {
                                            "Type to filter by note/date…".to_owned()
                                        } else {
                                            state.filter.clone()
                                        }),
                                )
                                .when(!state.filter.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .id("mem-clear-filter")
                                            .px(px(6.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .text_size(px(11.0))
                                            .text_color(theme.text_secondary)
                                            .cursor_pointer()
                                            .on_click(move |_, w, cx| (actions.on_clear_filter)(w, cx))
                                            .child("Clear"),
                                    )
                                }),
                        ),
                )
                .when_some(lightbox, |el, lb| {
                    let parent = lb.parent_path.clone();
                    let open_parent_label = if lb.is_journal {
                        "Open Journal"
                    } else {
                        "Open Note"
                    };
                    let lb_for_share = lb.clone();
                    let lb_for_save = lb.clone();
                    let lb_for_ctx = lb.clone();
                    let share_cb = ctx_cb.clone();
                    let save_cb = ctx_cb.clone();
                    let lb_ctx_cb = ctx_cb.clone();
                    let label = lb
                        .journal_date
                        .clone()
                        .or(lb.parent_title.clone())
                        .unwrap_or_else(|| "Unlinked asset".to_owned());
                    el.child(
                        div()
                            .p(px(12.0))
                            .rounded(px(10.0))
                            .bg(theme.bg_canvas)
                            .border_1()
                            .border_color(theme.accent_primary)
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .on_mouse_down(MouseButton::Right, move |ev, w, cx| {
                                cx.stop_propagation();
                                lb_ctx_cb(
                                    GalleryContextAction::OpenMenu(lb_for_ctx.clone(), ev.position),
                                    w,
                                    cx,
                                );
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .child(format!("{} · {label}", lb.alt)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .when_some(parent, |row, p| {
                                                let open_p = open_parent_cb.clone();
                                                row.child(
                                                    div()
                                                        .id("mem-lb-open-note")
                                                        .px(px(8.0))
                                                        .py(px(4.0))
                                                        .rounded(px(6.0))
                                                        .bg(theme.bg_card_selected)
                                                        .border_1()
                                                        .border_color(theme.accent_primary)
                                                        .text_size(px(11.5))
                                                        .text_color(theme.accent_primary)
                                                        .cursor_pointer()
                                                        .on_click(move |_, w, cx| open_p(p.clone(), w, cx))
                                                        .child(open_parent_label),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id("mem-lb-share")
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(26.0))
                                                    .rounded(px(6.0))
                                                    .bg(theme.bg_card)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .on_click(move |_, w, cx| {
                                                        cx.stop_propagation();
                                                        share_cb(
                                                            GalleryContextAction::ShareCopyImage(
                                                                lb_for_share.clone(),
                                                            ),
                                                            w,
                                                            cx,
                                                        );
                                                    })
                                                    .child(lucide_icon(
                                                        FolioIcon::Share,
                                                        13.5,
                                                        theme.text_primary,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("mem-lb-save")
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(26.0))
                                                    .rounded(px(6.0))
                                                    .bg(theme.bg_card)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .on_click(move |_, w, cx| {
                                                        cx.stop_propagation();
                                                        save_cb(
                                                            GalleryContextAction::SaveImageAs(
                                                                lb_for_save.clone(),
                                                            ),
                                                            w,
                                                            cx,
                                                        );
                                                    })
                                                    .child(lucide_icon(
                                                        FolioIcon::Download,
                                                        13.5,
                                                        theme.text_primary,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("mem-lb-prev")
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(26.0))
                                                    .rounded(px(6.0))
                                                    .bg(theme.bg_card)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .on_click(move |_, w, cx| step_prev(-1, w, cx))
                                                    .child(lucide_icon(FolioIcon::ChevronLeft, 14.0, theme.text_primary)),
                                            )
                                            .child(
                                                div()
                                                    .id("mem-lb-next")
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(26.0))
                                                    .rounded(px(6.0))
                                                    .bg(theme.bg_card)
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .on_click(move |_, w, cx| step_next(1, w, cx))
                                                    .child(lucide_icon(FolioIcon::ChevronRight, 14.0, theme.text_primary)),
                                            )
                                            .child(
                                                div()
                                                    .id("mem-lb-close")
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(26.0))
                                                    .rounded(px(6.0))
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover))
                                                    .on_click(move |_, w, cx| (close_lb_cb)(w, cx))
                                                    .child(lucide_icon(FolioIcon::X, 14.0, theme.text_secondary)),
                                            ),
                                    ),
                            )
                            .child(
                                img(lb.image_path)
                                    .w_full()
                                    .h(px(340.0))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                })
                .child(if filtered.is_empty() {
                    div()
                        .py(px(40.0))
                        .text_center()
                        .text_size(px(12.5))
                        .text_color(theme.text_muted)
                        .child("No memory photos found yet.")
                        .into_any_element()
                } else {
                    grid.into_any_element()
                }),
        );

    if let Some((ctx_item, pos)) = &state.context_menu {
        let (x, y) = clamp_gallery_menu_origin(f32::from(pos.x), f32::from(pos.y), 960.0, 680.0);
        let dismiss = dismiss_ctx_cb.clone();
        let share_item = ctx_item.clone();
        let save_item = ctx_item.clone();
        let reveal_item = ctx_item.clone();
        let share_cb = dismiss_ctx_cb.clone();
        let save_cb = dismiss_ctx_cb.clone();
        let reveal_cb = dismiss_ctx_cb.clone();
        let open_cb = dismiss_ctx_cb;
        let open_label = if ctx_item.is_journal {
            "Open Journal"
        } else {
            "Open Note"
        };
        let header_title = ctx_item
            .journal_date
            .clone()
            .or_else(|| ctx_item.parent_title.clone())
            .unwrap_or_else(|| ctx_item.alt.clone());

        let mut menu = div()
            .id("mem-context-menu")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(204.0))
            .p(px(6.0))
            .rounded(px(9.0))
            .bg(theme.bg_elevated)
            .border_1()
            .border_color(theme.border_subtle)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.text_muted)
                    .truncate()
                    .child(header_title),
            );

        if let Some(parent_path) = ctx_item.parent_path.clone() {
            menu = menu.child(gallery_context_menu_row(
                "mem-ctx-open",
                if ctx_item.is_journal {
                    FolioIcon::CalendarDays
                } else {
                    FolioIcon::FileText
                },
                open_label,
                theme,
                move |w, cx| open_cb(GalleryContextAction::OpenNote(parent_path.clone()), w, cx),
            ));
        }

        menu = menu
            .child(gallery_context_menu_row(
                "mem-ctx-share",
                FolioIcon::Share,
                "Share / Copy Image",
                theme,
                move |w, cx| {
                    share_cb(GalleryContextAction::ShareCopyImage(share_item.clone()), w, cx)
                },
            ))
            .child(gallery_context_menu_row(
                "mem-ctx-save",
                FolioIcon::Download,
                "Save Image As…",
                theme,
                move |w, cx| save_cb(GalleryContextAction::SaveImageAs(save_item.clone()), w, cx),
            ))
            .child(gallery_context_menu_row(
                "mem-ctx-reveal",
                FolioIcon::FolderOpen,
                "Reveal in Explorer",
                theme,
                move |w, cx| {
                    reveal_cb(
                        GalleryContextAction::RevealInExplorer(reveal_item.clone()),
                        w,
                        cx,
                    )
                },
            ));

        backdrop = backdrop.child(
            div()
                .id("mem-context-dismiss")
                .absolute()
                .inset_0()
                .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                    cx.stop_propagation();
                    dismiss(GalleryContextAction::CloseMenu, w, cx);
                })
                .child(menu),
        );
    }

    backdrop.into_any_element()
}

fn gallery_context_menu_row(
    id: &'static str,
    icon: FolioIcon,
    label: &'static str,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .text_size(px(12.0))
        .text_color(theme.text_primary)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            on_click(w, cx);
        })
        .child(lucide_icon(icon, 13.5, theme.text_secondary))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_context_menu_clamps_near_window_edges() {
        assert_eq!(clamp_gallery_menu_origin(4.0, 2.0, 960.0, 680.0), (12.0, 12.0));
        assert_eq!(clamp_gallery_menu_origin(940.0, 660.0, 960.0, 680.0), (744.0, 492.0));
    }
}
