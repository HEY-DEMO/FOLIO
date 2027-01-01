use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::*, px, rgb, rgba,
};

use crate::app::export::ExportFormat;
use crate::app::history::{DiffHunk, DiffLineKind, HistoryRevision};
use crate::app::journal::mood_label;
use crate::app::links::{BacklinkHit, ResolvedWikiLink};
use crate::app::metadata::{NoteColor, NoteMetadata, NoteMetadataPatch};
use crate::app::sidebar::categories_for_note;
use crate::app::theme::Theme;
use crate::core::markdown::split_folio_meta;
use crate::core::note::Note;
use crate::storage::config_store::{DEFAULT_FAVORITE_CATEGORY, FavoriteCategory};

use super::note_list_pane::note_color_hsla;

pub const PROPERTIES_DRAWER_WIDTH: f32 = 286.0;

pub const ALL_NOTE_COLORS: [NoteColor; 8] = [
    NoteColor::Red,
    NoteColor::Orange,
    NoteColor::Yellow,
    NoteColor::Green,
    NoteColor::Blue,
    NoteColor::Purple,
    NoteColor::Pink,
    NoteColor::Gray,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerField {
    Tag,
    Weather,
    Location,
    Reminder,
}

#[derive(Clone, Debug)]
pub struct PropertiesDrawerState {
    pub is_open: bool,
    pub focus: FocusHandle,
    pub active_field: Option<DrawerField>,
    pub tag_input: String,
    pub weather_input: String,
    pub location_input: String,
    pub reminder_input: String,
    pub revisions: Vec<HistoryRevision>,
    pub selected_revision_id: Option<String>,
    pub diff_hunks: Vec<DiffHunk>,
    pub outbound_links: Vec<ResolvedWikiLink>,
    pub backlinks: Vec<BacklinkHit>,
}

impl PropertiesDrawerState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            is_open: false,
            focus: cx.focus_handle(),
            active_field: None,
            tag_input: String::new(),
            weather_input: String::new(),
            location_input: String::new(),
            reminder_input: String::new(),
            revisions: Vec::new(),
            selected_revision_id: None,
            diff_hunks: Vec::new(),
            outbound_links: Vec::new(),
            backlinks: Vec::new(),
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        let target = match self.active_field {
            Some(DrawerField::Tag) => &mut self.tag_input,
            Some(DrawerField::Weather) => &mut self.weather_input,
            Some(DrawerField::Location) => &mut self.location_input,
            Some(DrawerField::Reminder) => &mut self.reminder_input,
            None => return false,
        };
        if event.keystroke.key == "backspace" {
            target.pop();
            return true;
        }
        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && !ch.chars().any(char::is_control)
        {
            target.push_str(ch);
            return true;
        }
        false
    }
}

pub type DrawerActionCb = Box<dyn Fn(&mut Window, &mut App)>;
pub type DrawerCategoryCb = Arc<dyn Fn(String, &mut Window, &mut App)>;
pub type DrawerMetadataPatchCb = Arc<dyn Fn(NoteMetadataPatch, &mut Window, &mut App)>;
pub type DrawerFieldFocusCb = Arc<dyn Fn(DrawerField, &mut Window, &mut App)>;
pub type DrawerKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;
pub type DrawerStringCb = Arc<dyn Fn(String, &mut Window, &mut App)>;
pub type DrawerExportCb = Arc<dyn Fn(ExportFormat, &mut Window, &mut App)>;

pub struct PropertiesDrawerActions {
    pub on_close: DrawerActionCb,
    pub on_toggle_favorite_category: DrawerCategoryCb,
    pub on_toggle_raw_mode: DrawerActionCb,
    pub on_patch_metadata: DrawerMetadataPatchCb,
    pub on_focus_field: DrawerFieldFocusCb,
    pub on_commit_field: DrawerFieldFocusCb,
    pub on_move_to_trash: DrawerActionCb,
    pub on_select_revision: DrawerStringCb,
    pub on_restore_revision: DrawerStringCb,
    pub on_open_linked_rel_path: DrawerStringCb,
    pub on_export_note: DrawerExportCb,
    pub on_request_lock_note: DrawerActionCb,
    pub on_relock_temp_note: DrawerActionCb,
    pub on_key_down: DrawerKeyCb,
}

#[allow(clippy::too_many_arguments)]
pub fn render_properties_drawer(
    state: &PropertiesDrawerState,
    note: Option<&Note>,
    metadata: &NoteMetadata,
    favorite_categories: &[FavoriteCategory],
    raw_mode: bool,
    is_locked_on_disk: bool,
    is_temp_unlocked: bool,
    theme: &Theme,
    actions: PropertiesDrawerActions,
) -> AnyElement {
    if !state.is_open {
        return div().w(px(0.0)).overflow_hidden().into_any_element();
    }

    let hover = theme.bg_tab_hover;
    let title = note
        .map(|n| n.title.clone())
        .unwrap_or_else(|| "No Active Note".to_owned());
    let path_label = note
        .and_then(|n| {
            n.path
                .as_ref()
                .map(|p| p.display().to_string().trim_start_matches("\\\\?\\").to_owned())
        })
        .unwrap_or_else(|| "Unsaved / Empty".to_owned());

    let (words, chars, lines) = if let Some(n) = note {
        let full = n.buffer().text();
        let (_, clean_body) = crate::app::metadata::split_note_metadata(&full);
        let (body, _) = split_folio_meta(clean_body);
        (
            body.split_whitespace().count(),
            body.chars().count(),
            body.lines().count().max(1),
        )
    } else {
        (0, 0, 0)
    };

    let note_path: Option<PathBuf> = note.and_then(|n| n.path.clone());
    let active_cats = note_path
        .as_deref()
        .map(|p| categories_for_note(favorite_categories, p))
        .unwrap_or_default();

    let mut cat_names = vec![DEFAULT_FAVORITE_CATEGORY.to_owned()];
    for cat in favorite_categories {
        if !cat_names.iter().any(|n| n.eq_ignore_ascii_case(&cat.name)) {
            cat_names.push(cat.name.clone());
        }
    }

    let mut fav_list = div().flex().flex_wrap().gap(px(6.0));
    for (i, cat_name) in cat_names.into_iter().enumerate() {
        let checked = active_cats.iter().any(|c| c.eq_ignore_ascii_case(&cat_name));
        let cb = actions.on_toggle_favorite_category.clone();
        let cat_clone = cat_name.clone();
        fav_list = fav_list.child(
            div()
                .id(("prop-fav-cat", i))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(if checked {
                    theme.bg_card_selected
                } else {
                    theme.bg_canvas
                })
                .border_1()
                .border_color(if checked {
                    theme.accent_primary
                } else {
                    theme.border_hairline
                })
                .text_size(px(11.5))
                .text_color(if checked {
                    theme.accent_primary
                } else {
                    theme.text_secondary
                })
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| cb(cat_clone.clone(), w, cx))
                .child(format!("{} {}", if checked { "★" } else { "☆" }, cat_name)),
        );
    }

    // Color swatches
    let mut color_row = div().flex().items_center().flex_wrap().gap(px(6.0));
    for (i, &c) in ALL_NOTE_COLORS.iter().enumerate() {
        let selected = metadata.color == Some(c);
        let cb = actions.on_patch_metadata.clone();
        color_row = color_row.child(
            div()
                .id(("prop-color", i))
                .size(px(20.0))
                .rounded_full()
                .bg(note_color_hsla(c))
                .border_2()
                .border_color(if selected {
                    theme.text_primary
                } else {
                    gpui::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .cursor_pointer()
                .on_click(move |_, w, cx| {
                    cb(
                        NoteMetadataPatch {
                            color: Some(if selected { None } else { Some(c) }),
                            ..Default::default()
                        },
                        w,
                        cx,
                    );
                }),
        );
    }

    // Tags list
    let mut tag_list = div().flex().flex_wrap().gap(px(5.0));
    for (i, tag) in metadata.tags.iter().enumerate() {
        let cb = actions.on_patch_metadata.clone();
        let t_rem = tag.clone();
        tag_list = tag_list.child(
            div()
                .id(("prop-tag", i))
                .flex()
                .items_center()
                .gap(px(4.0))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .text_size(px(11.0))
                .text_color(theme.text_primary)
                .child(format!("#{tag}"))
                .child(
                    div()
                        .id(("prop-tag-rm", i))
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .cursor_pointer()
                        .on_click(move |_, w, cx| {
                            cb(
                                NoteMetadataPatch {
                                    remove_tag: Some(t_rem.clone()),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                        })
                        .child("×"),
                ),
        );
    }

    let links_section = render_links_section(state, theme, &actions);
    let history_section = render_history_section(state, theme, &actions);

    let pin_cb = actions.on_patch_metadata.clone();
    let next_pin = !metadata.pinned;
    let arch_cb = actions.on_patch_metadata.clone();
    let next_arch = !metadata.archived;

    let focus_tag = actions.on_focus_field.clone();
    let commit_tag = actions.on_commit_field.clone();
    let focus_weather = actions.on_focus_field.clone();
    let commit_weather = actions.on_commit_field.clone();
    let focus_loc = actions.on_focus_field.clone();
    let commit_loc = actions.on_commit_field.clone();
    let focus_rem = actions.on_focus_field;
    let commit_rem = actions.on_commit_field;
    let rem_clear_cb = actions.on_patch_metadata.clone();
    let rem_tomorrow_cb = actions.on_patch_metadata;

    let weather_display = if state.active_field == Some(DrawerField::Weather) {
        state.weather_input.clone()
    } else {
        metadata.weather.clone().unwrap_or_default()
    };
    let loc_display = if state.active_field == Some(DrawerField::Location) {
        state.location_input.clone()
    } else {
        metadata.location.clone().unwrap_or_default()
    };
    let rem_display = if state.active_field == Some(DrawerField::Reminder) {
        state.reminder_input.clone()
    } else {
        metadata.reminder.clone().unwrap_or_default()
    };

    let move_trash_cb = actions.on_move_to_trash;
    let lock_cb = actions.on_request_lock_note;
    let relock_cb = actions.on_relock_temp_note;
    let export_md_cb = actions.on_export_note.clone();
    let export_html_cb = actions.on_export_note.clone();
    let export_zip_cb = actions.on_export_note;
    let drawer_key_cb = actions.on_key_down;

    div()
        .id("properties-drawer")
        .track_focus(&state.focus)
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(PROPERTIES_DRAWER_WIDTH))
        .h_full()
        .overflow_y_scroll()
        .bg(theme.bg_chrome)
        .border_l_1()
        .border_color(theme.border_hairline)
        .p(px(12.0))
        .gap(px(12.0))
        .on_key_down(move |ev, w, cx| (drawer_key_cb)(ev, w, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_primary)
                        .child("Properties"),
                )
                .child(
                    div()
                        .id("prop-close-btn")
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
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(10.0))
                .rounded(px(8.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_primary)
                        .truncate()
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(path_label),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .text_size(px(11.5))
                        .text_color(theme.text_secondary)
                        .child(format!("{words} words · {chars} chars · {lines} lines")),
                )
                .when_some(metadata.mood, |el, score| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(theme.accent_primary)
                            .child(format!("Mood: {score}/5 ({})", mood_label(score))),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .id("prop-pin-btn")
                        .flex_1()
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .text_center()
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .bg(if metadata.pinned {
                            theme.bg_card_selected
                        } else {
                            theme.bg_canvas
                        })
                        .border_1()
                        .border_color(if metadata.pinned {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_color(if metadata.pinned {
                            theme.accent_primary
                        } else {
                            theme.text_primary
                        })
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| {
                            pin_cb(
                                NoteMetadataPatch {
                                    pinned: Some(next_pin),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                        })
                        .child(if metadata.pinned { "Pinned" } else { "Pin to Top" }),
                )
                .child(
                    div()
                        .id("prop-archive-btn")
                        .flex_1()
                        .py(px(6.0))
                        .rounded(px(7.0))
                        .text_center()
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .bg(if metadata.archived {
                            theme.bg_card_selected
                        } else {
                            theme.bg_canvas
                        })
                        .border_1()
                        .border_color(if metadata.archived {
                            theme.accent_primary
                        } else {
                            theme.border_hairline
                        })
                        .text_color(if metadata.archived {
                            theme.accent_primary
                        } else {
                            theme.text_primary
                        })
                        .hover(move |s| s.bg(hover))
                        .on_click(move |_, w, cx| {
                            arch_cb(
                                NoteMetadataPatch {
                                    archived: Some(next_arch),
                                    ..Default::default()
                                },
                                w,
                                cx,
                            );
                        })
                        .child(if metadata.archived { "Archived" } else { "Archive" }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Color Label"),
                )
                .child(color_row),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Tags"),
                )
                .child(drawer_input_row(
                    "prop-tag-input",
                    "Add #tag + Enter",
                    &state.tag_input,
                    state.active_field == Some(DrawerField::Tag),
                    "Add",
                    theme,
                    move |w, cx| focus_tag(DrawerField::Tag, w, cx),
                    move |w, cx| commit_tag(DrawerField::Tag, w, cx),
                ))
                .when(!metadata.tags.is_empty(), |el| el.child(tag_list)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Weather & Location"),
                )
                .child(drawer_input_row(
                    "prop-weather-input",
                    "Weather (e.g. Sunny 24°C)",
                    &weather_display,
                    state.active_field == Some(DrawerField::Weather),
                    "Set",
                    theme,
                    move |w, cx| focus_weather(DrawerField::Weather, w, cx),
                    move |w, cx| commit_weather(DrawerField::Weather, w, cx),
                ))
                .child(drawer_input_row(
                    "prop-location-input",
                    "Location (e.g. Cafe)",
                    &loc_display,
                    state.active_field == Some(DrawerField::Location),
                    "Set",
                    theme,
                    move |w, cx| focus_loc(DrawerField::Location, w, cx),
                    move |w, cx| commit_loc(DrawerField::Location, w, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_secondary)
                                .child("Reminder"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("prop-rem-tomorrow")
                                        .text_size(px(10.5))
                                        .text_color(theme.accent_primary)
                                        .cursor_pointer()
                                        .on_click(move |_, w, cx| {
                                            let tomorrow = (chrono::Local::now().date_naive() + chrono::Duration::days(1))
                                                .format("%Y-%m-%d 09:00")
                                                .to_string();
                                            rem_tomorrow_cb(
                                                NoteMetadataPatch {
                                                    reminder: Some(Some(tomorrow)),
                                                    ..Default::default()
                                                },
                                                w,
                                                cx,
                                            );
                                        })
                                        .child("Tomorrow 09:00"),
                                )
                                .when(metadata.reminder.is_some(), |el| {
                                    el.child(
                                        div()
                                            .id("prop-rem-clear")
                                            .text_size(px(10.5))
                                            .text_color(rgb(0xef4444))
                                            .cursor_pointer()
                                            .on_click(move |_, w, cx| {
                                                rem_clear_cb(
                                                    NoteMetadataPatch {
                                                        reminder: Some(None),
                                                        ..Default::default()
                                                    },
                                                    w,
                                                    cx,
                                                );
                                            })
                                            .child("Clear"),
                                    )
                                }),
                        ),
                )
                .child(drawer_input_row(
                    "prop-reminder-input",
                    "YYYY-MM-DD HH:MM",
                    &rem_display,
                    state.active_field == Some(DrawerField::Reminder),
                    "Set",
                    theme,
                    move |w, cx| focus_rem(DrawerField::Reminder, w, cx),
                    move |w, cx| commit_rem(DrawerField::Reminder, w, cx),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Favorite Categories"),
                )
                .child(fav_list),
        )
        .child(
            div()
                .id("prop-raw-mode-btn")
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.border_hairline)
                .text_size(px(12.0))
                .text_color(theme.text_primary)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| (actions.on_toggle_raw_mode)(w, cx))
                .child("Markdown Source Mode")
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(if raw_mode {
                            theme.accent_primary
                        } else {
                            theme.text_muted
                        })
                        .child(if raw_mode { "ON" } else { "OFF" }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child("Export Note"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("prop-export-md")
                                .flex_1()
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_center()
                                .text_size(px(11.0))
                                .text_color(theme.text_primary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| export_md_cb(ExportFormat::Markdown, w, cx))
                                .child(".md"),
                        )
                        .child(
                            div()
                                .id("prop-export-html")
                                .flex_1()
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_center()
                                .text_size(px(11.0))
                                .text_color(theme.text_primary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| export_html_cb(ExportFormat::Html, w, cx))
                                .child(".html"),
                        )
                        .child(
                            div()
                                .id("prop-export-zip")
                                .flex_1()
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(theme.bg_canvas)
                                .border_1()
                                .border_color(theme.border_hairline)
                                .text_center()
                                .text_size(px(11.0))
                                .text_color(theme.accent_primary)
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover))
                                .on_click(move |_, w, cx| export_zip_cb(ExportFormat::Zip, w, cx))
                                .child(".zip"),
                        ),
                ),
        )
        .when(note_path.is_some() && !is_locked_on_disk, |el| {
            el.child(
                div()
                    .id("prop-lock-note-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(12.0))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| (lock_cb)(w, cx))
                    .child("🔒 Encrypt & Lock Note"),
            )
        })
        .when(note_path.is_some() && is_locked_on_disk && is_temp_unlocked, |el| {
            el.child(
                div()
                    .id("prop-relock-note-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.accent_primary)
                    .text_size(px(12.0))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| (relock_cb)(w, cx))
                    .child("🔒 Lock Note View Again"),
            )
        })
        .when(note_path.is_some(), |el| {
            el.child(
                div()
                    .id("prop-trash-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(12.0))
                    .text_color(rgb(0xef4444))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| (move_trash_cb)(w, cx))
                    .child("Move Note to Trash"),
            )
        })
        .child(links_section)
        .child(history_section)
        .into_any_element()
}

fn render_links_section(
    state: &PropertiesDrawerState,
    theme: &Theme,
    actions: &PropertiesDrawerActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let mut section = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .pt(px(4.0))
        .border_t_1()
        .border_color(theme.border_hairline)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.text_secondary)
                        .child(format!(
                            "Backlinks ({}) · Links ({})",
                            state.backlinks.len(),
                            state.outbound_links.len()
                        )),
                ),
        );

    if state.backlinks.is_empty() && state.outbound_links.is_empty() {
        return section
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child("Use [[Note Title]] to link notes together."),
            )
            .into_any_element();
    }

    for (i, hit) in state.backlinks.iter().enumerate() {
        let open_cb = actions.on_open_linked_rel_path.clone();
        let rel = hit.source_rel_path.clone();
        section = section.child(
            div()
                .id(("prop-backlink", i))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .p(px(7.0))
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
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.accent_primary)
                                .truncate()
                                .child(format!("← {}", hit.source_title)),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted)
                                .child(format!("L{}", hit.line_number)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary)
                        .truncate()
                        .child(hit.snippet.clone()),
                ),
        );
    }

    for (i, out) in state.outbound_links.iter().enumerate() {
        let label = out
            .link
            .alias
            .clone()
            .unwrap_or_else(|| out.link.target.clone());
        if let Some(rel) = out.resolved_rel_path.clone() {
            let open_cb = actions.on_open_linked_rel_path.clone();
            section = section.child(
                div()
                    .id(("prop-outlink", i))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(7.0))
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
                            .text_size(px(11.5))
                            .text_color(theme.text_primary)
                            .truncate()
                            .child(format!("→ {label}")),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(theme.text_muted)
                            .child("Open"),
                    ),
            );
        } else {
            section = section.child(
                div()
                    .id(("prop-outlink-missing", i))
                    .px(px(7.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .bg(theme.bg_canvas)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .truncate()
                    .child(format!("→ {label} (missing)")),
            );
        }
    }

    section.into_any_element()
}

fn render_history_section(
    state: &PropertiesDrawerState,
    theme: &Theme,
    actions: &PropertiesDrawerActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let mut section = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .pt(px(4.0))
        .border_t_1()
        .border_color(theme.border_hairline)
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.text_secondary)
                .child(format!("Note History ({})", state.revisions.len())),
        );

    if state.revisions.is_empty() {
        return section
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(theme.text_muted)
                    .child("Save edits to build version snapshots."),
            )
            .into_any_element();
    }

    for (i, rev) in state.revisions.iter().take(8).enumerate() {
        let selected = state.selected_revision_id.as_deref() == Some(rev.rev_id.as_str());
        let select_cb = actions.on_select_revision.clone();
        let rev_id = rev.rev_id.clone();
        let ts_label = chrono::DateTime::from_timestamp(rev.created_at_epoch_secs as i64, 0)
            .map(|dt| dt.with_timezone(&chrono::Local).format("%b %d, %H:%M:%S").to_string())
            .unwrap_or_else(|| rev.rev_id.clone());

        section = section.child(
            div()
                .id(("prop-hist-rev", i))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(8.0))
                .py(px(6.0))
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
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| select_cb(rev_id.clone(), w, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.text_primary)
                                .child(ts_label),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(theme.text_muted)
                                .child(format!("{} B", rev.byte_len)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(theme.text_secondary)
                        .truncate()
                        .child(rev.summary.clone()),
                ),
        );
    }

    if let Some(selected_rev_id) = state.selected_revision_id.clone() {
        let restore_cb = actions.on_restore_revision.clone();
        let mut diff_box = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(8.0))
            .rounded(px(6.0))
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.text_primary)
                            .child("Diff vs Current"),
                    )
                    .child(
                        div()
                            .id("prop-hist-restore-btn")
                            .px(px(7.0))
                            .py(px(2.5))
                            .rounded(px(5.0))
                            .bg(theme.bg_card_selected)
                            .border_1()
                            .border_color(theme.accent_primary)
                            .text_size(px(10.5))
                            .text_color(theme.accent_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, w, cx| restore_cb(selected_rev_id.clone(), w, cx))
                            .child("Restore"),
                    ),
            );

        if state.diff_hunks.is_empty() {
            diff_box = diff_box.child(
                div()
                    .text_size(px(10.5))
                    .text_color(theme.text_muted)
                    .child("Snapshot matches current content."),
            );
        } else {
            for hunk in state.diff_hunks.iter().take(4) {
                for line in hunk.lines.iter().take(16) {
                    let (prefix, bg, fg) = match line.kind {
                        DiffLineKind::Added => (
                            "+",
                            rgba(0x22c55e22),
                            rgb(0x22c55e),
                        ),
                        DiffLineKind::Removed => (
                            "-",
                            rgba(0xef444422),
                            rgb(0xef4444),
                        ),
                        DiffLineKind::Context => (
                            " ",
                            gpui::rgba(0x00000000),
                            theme.text_secondary.into(),
                        ),
                    };
                    diff_box = diff_box.child(
                        div()
                            .px(px(4.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(bg)
                            .text_size(px(10.5))
                            .text_color(fg)
                            .truncate()
                            .child(format!("{prefix} {}", line.text)),
                    );
                }
            }
        }
        section = section.child(diff_box);
    }

    section.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn drawer_input_row(
    id: &'static str,
    placeholder: &str,
    value: &str,
    focused: bool,
    btn_label: &'static str,
    theme: &Theme,
    on_focus: impl Fn(&mut Window, &mut App) + 'static,
    on_commit: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(5.0))
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(6.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(if focused {
            theme.accent_primary
        } else {
            theme.border_hairline
        })
        .cursor_text()
        .on_click(move |_, w, cx| {
            cx.stop_propagation();
            on_focus(w, cx);
        })
        .child(
            div()
                .flex_1()
                .text_size(px(11.5))
                .text_color(if value.is_empty() {
                    theme.text_muted
                } else {
                    theme.text_primary
                })
                .truncate()
                .child(if value.is_empty() {
                    placeholder.to_owned()
                } else {
                    value.to_owned()
                }),
        )
        .child(
            div()
                .id((id, 1usize))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(theme.bg_tab_active)
                .border_1()
                .border_color(theme.border_hairline)
                .text_size(px(10.5))
                .text_color(theme.accent_primary)
                .cursor_pointer()
                .on_click(move |_, w, cx| {
                    cx.stop_propagation();
                    on_commit(w, cx);
                })
                .child(btn_label),
        )
}
