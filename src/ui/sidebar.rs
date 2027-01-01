use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, Window, div, prelude::*, px,
};

use crate::app::actions::{NewNote, OpenJournals, OpenSyncSettings, ToggleSidebar, ToggleTheme};
use crate::app::index::NoteListScope;
use crate::app::metadata::NoteColor;
use crate::app::sidebar::{
    SidebarNoteEntry, SidebarScan, is_favorited_anywhere, search_notes,
};
use crate::app::sync::SyncStatus;
use crate::app::theme::Theme;
use crate::storage::config_store::{FavoriteCategory, SyncConfig};
use crate::storage::platform::canonical_path_key;

use super::note_list_pane::note_color_hsla;

pub const SIDEBAR_OPEN_WIDTH: f32 = 248.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SidebarInlineInput {
    NewCategory,
    NewFolder,
    NewNoteInFolder(Option<String>),
}

#[derive(Clone, Debug)]
pub struct SidebarUiState {
    pub is_open: bool,
    pub anim_progress: f32,
    pub anim_start: Option<std::time::Instant>,
    pub search_focus: FocusHandle,
    pub search_query: String,
    pub search_active: bool,
    pub inline_input_mode: Option<SidebarInlineInput>,
    pub inline_input_text: String,
    pub show_all_notes: bool,
    pub favorites_expanded: bool,
    pub folders_expanded: bool,
}

impl SidebarUiState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            is_open: false,
            anim_progress: 0.0,
            anim_start: None,
            search_focus: cx.focus_handle(),
            search_query: String::new(),
            search_active: false,
            inline_input_mode: None,
            inline_input_text: String::new(),
            show_all_notes: true,
            favorites_expanded: true,
            folders_expanded: true,
        }
    }

    pub fn current_width(&self) -> f32 {
        SIDEBAR_OPEN_WIDTH * self.anim_progress.clamp(0.0, 1.0)
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent) -> bool {
        let target = if self.inline_input_mode.is_some() {
            &mut self.inline_input_text
        } else if self.search_active {
            &mut self.search_query
        } else {
            return false;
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

pub type PathCallback = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;
pub type CategoryPathCallback = Rc<dyn Fn(String, PathBuf, &mut Window, &mut App)>;
pub type FolderOptionCallback = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;
pub type SidebarScopeCallback = Rc<dyn Fn(NoteListScope, &mut Window, &mut App)>;
pub type SimpleCallback = Box<dyn Fn(&mut Window, &mut App)>;
pub type SharedSimpleCallback = Rc<dyn Fn(&mut Window, &mut App)>;
pub type SidebarKeyCallback = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct SidebarActions {
    pub on_back: SimpleCallback,
    pub on_forward: SimpleCallback,
    pub on_focus_search: SimpleCallback,
    pub on_clear_search: SimpleCallback,
    pub on_toggle_all_notes: SimpleCallback,
    pub on_toggle_favorites_section: SimpleCallback,
    pub on_toggle_folders_section: SimpleCallback,
    pub on_open_note_path: PathCallback,
    pub on_toggle_favorite_default: PathCallback,
    pub on_remove_favorite_from_category: CategoryPathCallback,
    pub on_start_new_category: SimpleCallback,
    pub on_start_new_folder: SimpleCallback,
    pub on_start_new_note_in_folder: FolderOptionCallback,
    pub on_commit_inline_input: SharedSimpleCallback,
    pub on_cancel_inline_input: SharedSimpleCallback,
    pub on_search_key_down: SidebarKeyCallback,
    pub on_select_scope: SidebarScopeCallback,
    pub on_select_trash: SimpleCallback,
    pub on_open_insights: SimpleCallback,
    pub on_open_memories: SimpleCallback,
    pub on_export_workspace_zip: SimpleCallback,
    pub on_open_app_lock: SimpleCallback,
}

/// Crisp geometric `[| ]` sidebar toggle glyph rendered directly with GPUI divs.
pub fn sidebar_toggle_icon(color: gpui::Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .w(px(14.0))
        .h(px(11.0))
        .rounded(px(2.5))
        .border_1()
        .border_color(color)
        .child(div().w(px(4.5)).h_full().border_r_1().border_color(color))
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    ui_state: &SidebarUiState,
    scan: &SidebarScan,
    open_notes: &[(PathBuf, String, String)],
    active_note_path: Option<&Path>,
    journals_active: bool,
    favorite_categories: &[FavoriteCategory],
    tags: &[(String, usize)],
    colors: &[(NoteColor, usize)],
    active_scope: &NoteListScope,
    trash_active: bool,
    trash_count: usize,
    app_lock_enabled: bool,
    sync_config: &SyncConfig,
    sync_status: &SyncStatus,
    can_go_back: bool,
    can_go_forward: bool,
    theme: &Theme,
    actions: SidebarActions,
) -> AnyElement {
    let entries = &scan.notes;
    let width = ui_state.current_width();
    if width <= 0.5 {
        return div().w(px(0.0)).h_full().into_any_element();
    }

    let hover = theme.bg_tab_hover;
    let active_bg = theme.bg_tab_active;
    let workspace_label = sync_config
        .sync_folder
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| "Local Notes".to_owned());
    let account_badge = sync_config
        .github_username
        .as_deref()
        .and_then(|u| u.chars().next())
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());

    let visible_entries = if ui_state.search_query.trim().is_empty() {
        entries.to_vec()
    } else {
        search_notes(entries, open_notes, &ui_state.search_query)
    };

    let mut inner = div()
        .id("sidebar-panel")
        .track_focus(&ui_state.search_focus)
        .w(px(SIDEBAR_OPEN_WIDTH))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .px(px(10.0))
        .py(px(8.0))
        .bg(theme.bg_chrome)
        .border_r_1()
        .border_color(theme.border_hairline)
        .on_key_down(move |ev, w, cx| (actions.on_search_key_down)(ev, w, cx));

    // Row 1: Collapse toggle + < > navigation arrows
    inner = inner.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .h(px(26.0))
            .child(
                div()
                    .id("sidebar-collapse-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.0))
                    .rounded(px(5.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ToggleSidebar), cx);
                    })
                    .child(sidebar_toggle_icon(theme.text_secondary)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(nav_arrow_btn(
                        "nav-back-btn",
                        "<",
                        can_go_back,
                        theme,
                        actions.on_back,
                    ))
                    .child(nav_arrow_btn(
                        "nav-forward-btn",
                        ">",
                        can_go_forward,
                        theme,
                        actions.on_forward,
                    )),
            ),
    );

    // Row 2: Workspace / SyncFolder header + Account pill
    let dot_color = match sync_status {
        SyncStatus::Synced => theme.accent_primary,
        SyncStatus::OfflinePending | SyncStatus::PendingLocal => theme.text_primary,
        SyncStatus::Conflict { .. } | SyncStatus::Error(_) => theme.status_error,
        _ => theme.text_muted,
    };
    inner = inner.child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id("sidebar-workspace-pill")
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(active_bg)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(OpenSyncSettings), cx);
                    })
                    .child(div().size(px(14.0)).rounded(px(3.0)).bg(dot_color))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_primary)
                            .truncate()
                            .child(workspace_label),
                    ),
            )
            .child(
                div()
                    .id("sidebar-account-avatar")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.0))
                    .rounded_full()
                    .bg(active_bg)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(11.5))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(OpenSyncSettings), cx);
                    })
                    .child(account_badge),
            ),
    );

    // Row 3: Search input + "+" New Note button
    let search_border = if ui_state.search_active {
        theme.accent_primary
    } else {
        theme.border_hairline
    };
    let search_label = if ui_state.search_query.is_empty() {
        "Search".to_owned()
    } else {
        ui_state.search_query.clone()
    };
    let search_text_color = if ui_state.search_query.is_empty() {
        theme.text_secondary
    } else {
        theme.text_primary
    };
    inner = inner.child(
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id("sidebar-search-box")
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(search_border)
                    .bg(theme.bg_canvas)
                    .cursor_text()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        (actions.on_focus_search)(window, cx);
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .truncate()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.text_muted)
                                    .child("⌕"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(search_text_color)
                                    .truncate()
                                    .child(search_label),
                            ),
                    )
                    .when(!ui_state.search_query.is_empty(), |el| {
                        el.child(
                            div()
                                .id("sidebar-search-clear")
                                .px(px(4.0))
                                .text_size(px(11.5))
                                .text_color(theme.text_secondary)
                                .cursor_pointer()
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    (actions.on_clear_search)(window, cx);
                                })
                                .child("×"),
                        )
                    }),
            )
            .child(
                div()
                    .id("sidebar-new-note-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .rounded(px(6.0))
                    .bg(active_bg)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(14.0))
                    .text_color(theme.text_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(NewNote), cx);
                    })
                    .child("+"),
            ),
    );

    // Primary nav items: All Notes, Journals, Archive, Settings, Theme
    let select_archive = actions.on_select_scope.clone();
    inner = inner
        .child(nav_item_row(
            "nav-all-notes",
            "▤",
            format!("All Notes ({})", entries.len()),
            !trash_active
                && !journals_active
                && ui_state.show_all_notes
                && *active_scope == NoteListScope::AllNotes,
            theme,
            move |w, cx| (actions.on_toggle_all_notes)(w, cx),
        ))
        .child(nav_item_row(
            "nav-journals",
            "◫",
            "Journals".to_owned(),
            !trash_active && journals_active && *active_scope == NoteListScope::Journals,
            theme,
            |window, cx| {
                window.dispatch_action(Box::new(OpenJournals), cx);
            },
        ))
        .child(nav_item_row(
            "nav-archive",
            "⌸",
            "Archive".to_owned(),
            !trash_active && *active_scope == NoteListScope::Archive,
            theme,
            move |w, cx| select_archive(NoteListScope::Archive, w, cx),
        ))
        .child(nav_item_row(
            "nav-trash",
            "⌫",
            if trash_count == 0 {
                "Trash".to_owned()
            } else {
                format!("Trash ({trash_count})")
            },
            trash_active,
            theme,
            move |w, cx| (actions.on_select_trash)(w, cx),
        ))
        .child(nav_item_row(
            "nav-insights",
            "◔",
            "Mood Insights".to_owned(),
            false,
            theme,
            move |w, cx| (actions.on_open_insights)(w, cx),
        ))
        .child(nav_item_row(
            "nav-memories",
            "◧",
            "Memory Gallery".to_owned(),
            false,
            theme,
            move |w, cx| (actions.on_open_memories)(w, cx),
        ))
        .child(nav_item_row(
            "nav-export-zip",
            "⇩",
            "Backup Workspace (.zip)".to_owned(),
            false,
            theme,
            move |w, cx| (actions.on_export_workspace_zip)(w, cx),
        ))
        .child(nav_item_row(
            "nav-settings-sync",
            "⚙",
            "Settings & GitHub Sync".to_owned(),
            false,
            theme,
            |window, cx| {
                window.dispatch_action(Box::new(OpenSyncSettings), cx);
            },
        ))
        .child(nav_item_row(
            "nav-app-lock",
            "🔒",
            if app_lock_enabled {
                "App Lock (ON)".to_owned()
            } else {
                "App Lock".to_owned()
            },
            false,
            theme,
            move |w, cx| (actions.on_open_app_lock)(w, cx),
        ))
        .child(nav_item_row(
            "nav-theme-row",
            if theme.is_dark { "☀" } else { "☾" },
            if theme.is_dark {
                "Switch to Light Theme".to_owned()
            } else {
                "Switch to Dark Theme".to_owned()
            },
            false,
            theme,
            |window, cx| {
                window.dispatch_action(Box::new(ToggleTheme), cx);
            },
        ));

    // Scrollable lower sections: Tags, Colors, Favorites + Folders / Notes
    let mut scroll_body = div()
        .id("sidebar-scroll-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .pt(px(4.0));

    if !colors.is_empty() {
        let mut c_row = div().flex().items_center().flex_wrap().gap(px(6.0)).px(px(6.0));
        for (i, &(c, count)) in colors.iter().enumerate() {
            let active_c = *active_scope == NoteListScope::Color(c);
            let cb = actions.on_select_scope.clone();
            c_row = c_row.child(
                div()
                    .id(("sb-color", i))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(if active_c { active_bg } else { theme.bg_canvas })
                    .border_1()
                    .border_color(if active_c {
                        theme.accent_primary
                    } else {
                        theme.border_hairline
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| cb(NoteListScope::Color(c), w, cx))
                    .child(div().size(px(8.0)).rounded_full().bg(note_color_hsla(c)))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(theme.text_secondary)
                            .child(format!("{count}")),
                    ),
            );
        }
        scroll_body = scroll_body
            .child(
                div()
                    .px(px(6.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary)
                    .child("Colors"),
            )
            .child(c_row);
    }

    if !tags.is_empty() {
        let mut t_row = div().flex().flex_wrap().gap(px(4.0)).px(px(6.0));
        for (i, (tag, count)) in tags.iter().enumerate() {
            let active_t = matches!(active_scope, NoteListScope::Tag(t) if t == tag);
            let cb = actions.on_select_scope.clone();
            let t_clone = tag.clone();
            t_row = t_row.child(
                div()
                    .id(("sb-tag", i))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(if active_t { active_bg } else { theme.bg_canvas })
                    .border_1()
                    .border_color(if active_t {
                        theme.accent_primary
                    } else {
                        theme.border_hairline
                    })
                    .text_size(px(11.0))
                    .text_color(if active_t {
                        theme.accent_primary
                    } else {
                        theme.text_secondary
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| cb(NoteListScope::Tag(t_clone.clone()), w, cx))
                    .child(format!("#{tag} ({count})")),
            );
        }
        scroll_body = scroll_body
            .child(
                div()
                    .px(px(6.0))
                    .text_size(px(11.0))
                    .text_color(theme.text_secondary)
                    .child("Tags"),
            )
            .child(t_row);
    }

    // Favorites section (+ Category)
    scroll_body = scroll_body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pr(px(4.0))
            .child(section_header(
                "sec-favorites",
                "Favorites",
                ui_state.favorites_expanded,
                theme,
                move |w, cx| (actions.on_toggle_favorites_section)(w, cx),
            ))
            .child(
                div()
                    .id("sidebar-add-category-btn")
                    .px(px(5.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .text_size(px(11.0))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(move |_, w, cx| (actions.on_start_new_category)(w, cx))
                    .child("+ Cat"),
            ),
    );
    if matches!(ui_state.inline_input_mode, Some(SidebarInlineInput::NewCategory)) {
        scroll_body = scroll_body.child(inline_creation_row(
            "New category name…",
            &ui_state.inline_input_text,
            theme,
            actions.on_commit_inline_input.clone(),
            actions.on_cancel_inline_input.clone(),
        ));
    }

    if ui_state.favorites_expanded {
        if favorite_categories.is_empty() {
            scroll_body = scroll_body.child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .text_size(px(11.5))
                    .text_color(theme.text_muted)
                    .child("☆ No favorites"),
            );
        } else {
            let mut fav_row_idx = 0usize;
            for cat in favorite_categories {
                scroll_body = scroll_body.child(
                    div()
                        .px(px(8.0))
                        .pt(px(2.0))
                        .text_size(px(11.0))
                        .text_color(theme.text_secondary)
                        .truncate()
                        .child(format!("▸ {} ({})", cat.name, cat.notes.len())),
                );
                for fav_path in &cat.notes {
                    let key = canonical_path_key(fav_path);
                    let entry = entries
                        .iter()
                        .find(|e| canonical_path_key(&e.path) == key)
                        .cloned()
                        .unwrap_or_else(|| SidebarNoteEntry {
                            title: key
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Untitled.md")
                                .to_owned(),
                            path: key,
                            folder: None,
                        });
                    let cat_name = cat.name.clone();
                    let rm_cb = actions.on_remove_favorite_from_category.clone();
                    scroll_body = scroll_body.child(note_row(
                        ("fav-note", fav_row_idx),
                        &entry,
                        active_note_path,
                        true,
                        theme,
                        actions.on_open_note_path.clone(),
                        Rc::new(move |p, w, cx| rm_cb(cat_name.clone(), p, w, cx)),
                    ));
                    fav_row_idx += 1;
                }
            }
        }
    }

    // Folders / Regular Notes section (+ Folder, + Note)
    let on_root_note = actions.on_start_new_note_in_folder.clone();
    scroll_body = scroll_body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .pr(px(4.0))
            .child(section_header(
                "sec-folders",
                "Folders",
                ui_state.folders_expanded,
                theme,
                move |w, cx| (actions.on_toggle_folders_section)(w, cx),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("sidebar-add-folder-btn")
                            .px(px(5.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .text_size(px(11.0))
                            .text_color(theme.accent_primary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, w, cx| (actions.on_start_new_folder)(w, cx))
                            .child("+ Folder"),
                    )
                    .child(
                        div()
                            .id("sidebar-add-root-note-btn")
                            .px(px(5.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .text_size(px(11.0))
                            .text_color(theme.text_secondary)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, w, cx| on_root_note(None, w, cx))
                            .child("+ Note"),
                    ),
            ),
    );
    match &ui_state.inline_input_mode {
        Some(SidebarInlineInput::NewFolder) => {
            scroll_body = scroll_body.child(inline_creation_row(
                "Folder name (e.g. work)…",
                &ui_state.inline_input_text,
                theme,
                actions.on_commit_inline_input.clone(),
                actions.on_cancel_inline_input.clone(),
            ));
        }
        Some(SidebarInlineInput::NewNoteInFolder(folder_opt)) => {
            let ph = match folder_opt {
                Some(f) => format!("New note in {f}…"),
                None => "New regular note name…".to_owned(),
            };
            scroll_body = scroll_body.child(inline_creation_row(
                &ph,
                &ui_state.inline_input_text,
                theme,
                actions.on_commit_inline_input.clone(),
                actions.on_cancel_inline_input.clone(),
            ));
        }
        _ => {}
    }

    if ui_state.folders_expanded {
        if sync_config.sync_folder.is_none() && entries.is_empty() && scan.folders.is_empty() {
            scroll_body = scroll_body.child(
                div()
                    .id("sidebar-connect-cta")
                    .mx(px(4.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(active_bg)
                    .border_1()
                    .border_color(theme.border_hairline)
                    .text_size(px(12.0))
                    .text_color(theme.accent_primary)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(OpenSyncSettings), cx);
                    })
                    .child("Connect GitHub / Choose SyncFolder"),
            );
        } else {
            let mut grouped: BTreeMap<Option<String>, Vec<SidebarNoteEntry>> = BTreeMap::new();
            if ui_state.search_query.trim().is_empty() {
                for folder in &scan.folders {
                    grouped.entry(Some(folder.clone())).or_default();
                }
            }
            for entry in &visible_entries {
                grouped
                    .entry(entry.folder.clone())
                    .or_default()
                    .push(entry.clone());
            }

            if grouped.is_empty() {
                scroll_body = scroll_body.child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .text_size(px(11.5))
                        .text_color(theme.text_muted)
                        .child(if ui_state.search_query.is_empty() {
                            "No notes yet"
                        } else {
                            "No matching notes"
                        }),
                );
            } else {
                let mut row_idx = 0usize;
                for (folder_idx, (folder_opt, group)) in grouped.into_iter().enumerate() {
                    if let Some(folder_name) = folder_opt {
                        let on_add_in_folder = actions.on_start_new_note_in_folder.clone();
                        let fname_cb = folder_name.clone();
                        scroll_body = scroll_body.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(8.0))
                                .pt(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.text_secondary)
                                        .truncate()
                                        .child(format!("▸ {folder_name}")),
                                )
                                .child(
                                    div()
                                        .id(("folder-add-note", folder_idx))
                                        .px(px(5.0))
                                        .rounded(px(4.0))
                                        .text_size(px(11.5))
                                        .text_color(theme.text_muted)
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover))
                                        .on_click(move |_, w, cx| {
                                            on_add_in_folder(Some(fname_cb.clone()), w, cx);
                                        })
                                        .child("+"),
                                ),
                        );
                    }
                    for entry in group {
                        let starred = is_favorited_anywhere(favorite_categories, &entry.path);
                        scroll_body = scroll_body.child(note_row(
                            ("folder-note", row_idx),
                            &entry,
                            active_note_path,
                            starred,
                            theme,
                            actions.on_open_note_path.clone(),
                            actions.on_toggle_favorite_default.clone(),
                        ));
                        row_idx += 1;
                    }
                }
            }
        }
    }

    inner = inner.child(scroll_body);

    div()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .child(inner)
        .into_any_element()
}

fn nav_arrow_btn(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    theme: &Theme,
    on_click: SimpleCallback,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    let color = if enabled {
        theme.text_secondary
    } else {
        theme.text_muted
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(22.0))
        .rounded(px(4.0))
        .text_size(px(13.0))
        .text_color(color)
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| on_click(w, cx))
        })
        .child(label)
}

fn nav_item_row(
    id: &'static str,
    icon: &'static str,
    label: String,
    active: bool,
    theme: &Theme,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let hover = theme.bg_tab_hover;
    let bg = if active {
        theme.bg_tab_active
    } else {
        gpui::hsla(0.0, 0.0, 0.0, 0.0)
    };
    let text = if active {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .py(px(5.5))
        .rounded(px(6.0))
        .bg(bg)
        .text_size(px(12.5))
        .text_color(text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child(div().w(px(14.0)).child(icon))
        .child(div().truncate().child(label))
}

fn section_header(
    id: &'static str,
    title: &'static str,
    expanded: bool,
    theme: &Theme,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let arrow = if expanded { "▾" } else { "▸" };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(6.0))
        .py(px(2.0))
        .text_size(px(11.0))
        .text_color(theme.text_muted)
        .cursor_pointer()
        .on_click(move |_, w, cx| on_toggle(w, cx))
        .child(format!("{title} {arrow}"))
}

fn note_row(
    id: impl Into<ElementId>,
    entry: &SidebarNoteEntry,
    active_note_path: Option<&Path>,
    starred: bool,
    theme: &Theme,
    on_open: PathCallback,
    on_toggle_fav: PathCallback,
) -> impl IntoElement {
    let is_active = active_note_path
        .is_some_and(|p| canonical_path_key(p) == canonical_path_key(&entry.path));
    let hover = theme.bg_tab_hover;
    let bg = if is_active {
        theme.bg_tab_active
    } else {
        gpui::hsla(0.0, 0.0, 0.0, 0.0)
    };
    let path_open = entry.path.clone();
    let path_fav = entry.path.clone();
    let star_color = if starred {
        theme.accent_primary
    } else {
        theme.text_muted
    };

    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .px(px(8.0))
        .py(px(4.5))
        .rounded(px(5.0))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, w, cx| on_open(path_open.clone(), w, cx))
        .child(
            div()
                .flex_1()
                .text_size(px(12.0))
                .text_color(if is_active {
                    theme.text_primary
                } else {
                    theme.text_secondary
                })
                .truncate()
                .child(entry.title.clone()),
        )
        .child(
            div()
                .id("star-btn")
                .px(px(3.0))
                .text_size(px(11.5))
                .text_color(star_color)
                .cursor_pointer()
                .on_click(move |_, w, cx| {
                    cx.stop_propagation();
                    on_toggle_fav(path_fav.clone(), w, cx);
                })
                .child(if starred { "★" } else { "☆" }),
        )
}

fn inline_creation_row(
    placeholder: &str,
    value: &str,
    theme: &Theme,
    on_commit: SharedSimpleCallback,
    on_cancel: SharedSimpleCallback,
) -> impl IntoElement {
    let display = if value.is_empty() {
        placeholder.to_owned()
    } else {
        value.to_owned()
    };
    let text_color = if value.is_empty() {
        theme.text_muted
    } else {
        theme.text_primary
    };
    let hover = theme.bg_tab_hover;
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .mx(px(4.0))
        .px(px(6.0))
        .py(px(4.0))
        .rounded(px(5.0))
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(theme.accent_primary)
        .child(
            div()
                .flex_1()
                .text_size(px(11.5))
                .text_color(text_color)
                .truncate()
                .child(display),
        )
        .child(
            div()
                .id("sidebar-inline-ok")
                .px(px(5.0))
                .py(px(1.5))
                .rounded(px(4.0))
                .bg(theme.accent_primary)
                .text_size(px(10.5))
                .text_color(gpui::rgb(0xFFFFFF))
                .cursor_pointer()
                .on_click(move |_, w, cx| on_commit(w, cx))
                .child("Add"),
        )
        .child(
            div()
                .id("sidebar-inline-cancel")
                .px(px(4.0))
                .py(px(1.5))
                .rounded(px(4.0))
                .text_size(px(11.0))
                .text_color(theme.text_secondary)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, w, cx| on_cancel(w, cx))
                .child("×"),
        )
}
