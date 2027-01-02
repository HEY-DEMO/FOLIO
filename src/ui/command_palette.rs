use std::path::PathBuf;
use std::rc::Rc;

use chrono::{Duration, Local};
use gpui::{
    AnimationExt, AnyElement, App, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, SpringAnimation, StatefulInteractiveElement, Styled, Window, div,
    prelude::*, px,
};

use crate::app::theme::Theme;

use super::icons::{FolioIcon, lucide_icon};
use super::primitives::FolioSprings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Command,
    Journal,
    Tag,
    Note,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    NewNote,
    OpenNote,
    SaveNote,
    ToggleZenMode,
    ToggleTheme,
    ToggleSidebar,
    ToggleNoteList,
    ToggleProperties,
    SyncNow,
    OpenSettings,
    OpenJournals,
    OpenInsights,
    OpenMemories,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub kind: CommandKind,
    pub title: String,
    pub subtitle: String,
    pub shortcut: Option<String>,
    pub path: Option<PathBuf>,
    pub tag: Option<String>,
    pub action: Option<PaletteAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKeyOutcome {
    Ignored,
    Updated,
    ExecuteSelected,
    Close,
}

#[derive(Clone, Debug)]
pub struct CommandPaletteState {
    pub focus: FocusHandle,
    pub query: String,
    pub selected_index: usize,
}

impl CommandPaletteState {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            query: String::new(),
            selected_index: 0,
        }
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent, item_count: usize) -> PaletteKeyOutcome {
        let key = event.keystroke.key.as_str();
        match key {
            "escape" => return PaletteKeyOutcome::Close,
            "enter" => return PaletteKeyOutcome::ExecuteSelected,
            "down" => {
                if item_count > 0 {
                    self.selected_index = (self.selected_index + 1) % item_count;
                }
                return PaletteKeyOutcome::Updated;
            }
            "up" => {
                if item_count > 0 {
                    self.selected_index = if self.selected_index == 0 {
                        item_count - 1
                    } else {
                        self.selected_index - 1
                    };
                }
                return PaletteKeyOutcome::Updated;
            }
            "backspace" => {
                if self.query.pop().is_some() {
                    self.selected_index = 0;
                    return PaletteKeyOutcome::Updated;
                }
                return PaletteKeyOutcome::Ignored;
            }
            _ => {}
        }

        if !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.alt
            && let Some(ch) = event.keystroke.key_char.as_deref()
            && !ch.chars().any(char::is_control)
        {
            self.query.push_str(ch);
            self.selected_index = 0;
            return PaletteKeyOutcome::Updated;
        }
        PaletteKeyOutcome::Ignored
    }
}

pub type PaletteExecuteCb = Rc<dyn Fn(&CommandEntry, &mut Window, &mut App)>;
pub type PaletteSimpleCb = Box<dyn Fn(&mut Window, &mut App)>;
pub type PaletteKeyCb = Box<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

pub struct CommandPaletteActions {
    pub on_close: PaletteSimpleCb,
    pub on_execute: PaletteExecuteCb,
    pub on_key_down: PaletteKeyCb,
}

fn builtin_commands() -> Vec<CommandEntry> {
    let cmds = [
        ("cmd-zen", "Toggle Zen Mode", "Distraction-free writing", Some("Ctrl+Shift+Z"), PaletteAction::ToggleZenMode),
        ("cmd-new", "New Note", "Create a new note tab", Some("Ctrl+N"), PaletteAction::NewNote),
        ("cmd-open", "Open Note File", "Browse disk for a Markdown file", Some("Ctrl+O"), PaletteAction::OpenNote),
        ("cmd-save", "Save Current Note", "Write changes to disk", Some("Ctrl+S"), PaletteAction::SaveNote),
        ("cmd-journals", "Open Daily Journals", "Switch to the Today calendar strip", None, PaletteAction::OpenJournals),
        ("cmd-theme", "Toggle Light / Dark Theme", "Switch Obsidian Slate & Warm Paper", None, PaletteAction::ToggleTheme),
        ("cmd-sidebar", "Toggle Left Sidebar", "Show or hide folders & heatmap", Some("Ctrl+\\"), PaletteAction::ToggleSidebar),
        ("cmd-notelist", "Toggle Note List Pane", "Show or hide card list", Some("Ctrl+Shift+L"), PaletteAction::ToggleNoteList),
        ("cmd-props", "Toggle Properties Inspector", "Show metadata, backlinks & history", Some("Ctrl+I"), PaletteAction::ToggleProperties),
        ("cmd-sync", "Sync Now", "Pull & push synced workspace", Some("Ctrl+Shift+G"), PaletteAction::SyncNow),
        ("cmd-settings", "Open Settings", "Appearance, reminders, security & sync", Some("Ctrl+,"), PaletteAction::OpenSettings),
        ("cmd-insights", "Open Mood Insights", "View mood streaks & analytics", None, PaletteAction::OpenInsights),
        ("cmd-memories", "Open Memory Gallery", "Browse photos attached to notes", None, PaletteAction::OpenMemories),
    ];

    cmds.into_iter()
        .map(|(id, title, subtitle, shortcut, action)| CommandEntry {
            id: id.to_owned(),
            kind: CommandKind::Command,
            title: title.to_owned(),
            subtitle: subtitle.to_owned(),
            shortcut: shortcut.map(ToOwned::to_owned),
            path: None,
            tag: None,
            action: Some(action),
        })
        .collect()
}

pub fn build_palette_entries(notes: &[(PathBuf, String)], tags: &[String]) -> Vec<CommandEntry> {
    let mut out = Vec::with_capacity(notes.len() + tags.len() + 16);
    let today = Local::now().date_naive();
    let yesterday = today - Duration::days(1);

    out.push(CommandEntry {
        id: format!("journal-{}", today.format("%Y-%m-%d")),
        kind: CommandKind::Journal,
        title: format!("Today's Journal ({})", today.format("%b %d, %Y")),
        subtitle: "today · Daily Journal".to_owned(),
        shortcut: None,
        path: None,
        tag: None,
        action: Some(PaletteAction::OpenJournals),
    });
    out.push(CommandEntry {
        id: format!("journal-{}", yesterday.format("%Y-%m-%d")),
        kind: CommandKind::Journal,
        title: format!("Yesterday's Journal ({})", yesterday.format("%b %d, %Y")),
        subtitle: yesterday.format("%Y-%m-%d").to_string(),
        shortcut: None,
        path: None,
        tag: None,
        action: Some(PaletteAction::OpenJournals),
    });

    out.extend(builtin_commands());

    for tag in tags {
        out.push(CommandEntry {
            id: format!("tag-{tag}"),
            kind: CommandKind::Tag,
            title: format!("#{tag}"),
            subtitle: "Filter notes by tag".to_owned(),
            shortcut: None,
            path: None,
            tag: Some(tag.clone()),
            action: None,
        });
    }

    for (path, title) in notes {
        out.push(CommandEntry {
            id: format!("note-{}", path.display()),
            kind: CommandKind::Note,
            title: title.clone(),
            subtitle: path
                .parent()
                .map(|p| p.display().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Workspace Root".to_owned()),
            shortcut: None,
            path: Some(path.clone()),
            tag: None,
            action: None,
        });
    }

    out
}

fn subsequence_score(q: &str, haystack: &str, base: i32) -> Option<i32> {
    let mut q_chars = q.chars().peekable();
    let mut score = base;
    let mut prev_matched = false;
    let mut prev_ch = ' ';
    for ch in haystack.chars() {
        if let Some(&want) = q_chars.peek()
            && ch == want
        {
            q_chars.next();
            let is_word_start = !prev_ch.is_alphanumeric();
            score += if is_word_start {
                26
            } else if prev_matched {
                16
            } else {
                4
            };
            prev_matched = true;
        } else {
            prev_matched = false;
        }
        prev_ch = ch;
    }
    q_chars.peek().is_none().then_some(score)
}

fn fuzzy_score(needle: &str, title: &str, subtitle: &str) -> Option<i32> {
    let q = needle.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(100);
    }
    let title_l = title.to_ascii_lowercase();
    let sub_l = subtitle.to_ascii_lowercase();
    if title_l == q {
        return Some(1000);
    }
    if title_l.starts_with(&q) {
        return Some(750);
    }
    if let Some(pos) = title_l.find(&q) {
        return Some(520 - pos as i32);
    }
    if sub_l.contains(&q) {
        return Some(350);
    }

    let q_clean = q.trim_start_matches('#');
    if q_clean.is_empty() {
        return Some(200);
    }
    subsequence_score(q_clean, &title_l, 160)
        .or_else(|| subsequence_score(q_clean, &format!("{title_l} {sub_l}"), 80))
}

pub fn filter_palette_entries(entries: &[CommandEntry], query: &str) -> Vec<CommandEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return entries.iter().take(12).cloned().collect();
    }

    let mut scored: Vec<(i32, usize, &CommandEntry)> = entries
        .iter()
        .enumerate()
        .filter_map(|(idx, entry)| {
            let mut s = fuzzy_score(trimmed, &entry.title, &entry.subtitle)?;
            if trimmed.starts_with('#') && entry.kind == CommandKind::Tag {
                s += 300;
            }
            Some((s, idx, entry))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().take(12).map(|(_, _, e)| e.clone()).collect()
}

fn kind_icon(kind: CommandKind) -> FolioIcon {
    match kind {
        CommandKind::Command => FolioIcon::Sliders,
        CommandKind::Journal => FolioIcon::CalendarDays,
        CommandKind::Tag => FolioIcon::Hash,
        CommandKind::Note => FolioIcon::FileText,
    }
}

fn kind_label(kind: CommandKind) -> &'static str {
    match kind {
        CommandKind::Command => "Command",
        CommandKind::Journal => "Journal",
        CommandKind::Tag => "Tag",
        CommandKind::Note => "Note",
    }
}

pub fn render_command_palette(
    state: &CommandPaletteState,
    filtered: &[CommandEntry],
    theme: &Theme,
    actions: CommandPaletteActions,
) -> AnyElement {
    let hover = theme.bg_tab_hover;
    let selected_idx = if filtered.is_empty() {
        0
    } else {
        state.selected_index.min(filtered.len() - 1)
    };
    let on_exec = actions.on_execute;

    let mut list = div()
        .id("cmd-palette-list")
        .flex()
        .flex_col()
        .gap(px(3.0))
        .max_h(px(320.0))
        .overflow_y_scroll();

    if filtered.is_empty() {
        list = list.child(
            div()
                .py(px(28.0))
                .text_center()
                .text_size(px(12.5))
                .text_color(theme.text_muted)
                .child("No matching notes, tags, or commands."),
        );
    } else {
        for (idx, entry) in filtered.iter().enumerate() {
            let is_sel = idx == selected_idx;
            let exec_cb = on_exec.clone();
            let entry_clone = entry.clone();
            let icon_color = if is_sel {
                theme.accent_primary
            } else {
                theme.text_secondary
            };

            list = list.child(
                div()
                    .id(("cmd-pal-row", idx))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(if is_sel {
                        theme.accent_soft
                    } else {
                        gpui::hsla(0.0, 0.0, 0.0, 0.0)
                    })
                    .border_1()
                    .border_color(if is_sel {
                        theme.accent_primary
                    } else {
                        gpui::hsla(0.0, 0.0, 0.0, 0.0)
                    })
                    .cursor_pointer()
                    .when(!is_sel, |el| el.hover(move |s| s.bg(hover)))
                    .on_click(move |_, w, cx| exec_cb(&entry_clone, w, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(26.0))
                                    .rounded(px(6.0))
                                    .bg(theme.bg_card)
                                    .child(lucide_icon(kind_icon(entry.kind), 14.0, icon_color)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(theme.text_primary)
                                            .truncate()
                                            .child(entry.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme.text_muted)
                                            .truncate()
                                            .child(entry.subtitle.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .when_some(entry.shortcut.clone(), |el, sc| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(theme.bg_canvas)
                                        .border_1()
                                        .border_color(theme.border_hairline)
                                        .text_size(px(10.5))
                                        .text_color(theme.text_secondary)
                                        .child(sc),
                                )
                            })
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(theme.bg_card)
                                    .text_size(px(10.0))
                                    .text_color(theme.text_muted)
                                    .child(kind_label(entry.kind)),
                            ),
                    ),
            );
        }
    }

    let card = div()
        .id("command-palette-dialog")
        .track_focus(&state.focus)
        .w(px(580.0))
        .max_h(px(440.0))
        .mt(px(88.0))
        .rounded(px(12.0))
        .bg(theme.bg_elevated)
        .border_1()
        .border_color(theme.border_subtle)
        .shadow_lg()
        .p(px(12.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_key_down(move |ev, w, cx| (actions.on_key_down)(ev, w, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .bg(theme.bg_canvas)
                .border_1()
                .border_color(theme.accent_primary)
                .child(lucide_icon(FolioIcon::Search, 15.0, theme.accent_primary))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.5))
                        .text_color(if state.query.is_empty() {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        })
                        .truncate()
                        .child(if state.query.is_empty() {
                            "Jump to note, #tag, journal, or command…".to_owned()
                        } else {
                            state.query.clone()
                        }),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(theme.bg_card)
                        .text_size(px(10.5))
                        .text_color(theme.text_muted)
                        .child("Esc"),
                ),
        )
        .child(list)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt(px(6.0))
                .border_t_1()
                .border_color(theme.border_hairline)
                .text_size(px(10.5))
                .text_color(theme.text_muted)
                .child("↑ ↓ Navigate · Enter Run/Open · #tag Filter tags")
                .child("Today · Yesterday"),
        )
        .with_spring(
            "cmd-palette-pop",
            SpringAnimation::new(FolioSprings::POP).to(1.0).from(0.82),
            |el, v| el.opacity(v),
        );

    div()
        .id("command-palette-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_start()
        .justify_center()
        .bg(theme.bg_modal_backdrop)
        .on_click(move |_, w, cx| (actions.on_close)(w, cx))
        .child(card)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_ranks_fuzzy_notes_tags_journals_and_commands() {
        let notes = vec![
            (PathBuf::from("Work/Project Plan.md"), "Project Plan".to_owned()),
            (PathBuf::from("Personal/Grocery.md"), "Grocery List".to_owned()),
        ];
        let tags = vec!["work".to_owned(), "ideas".to_owned()];
        let all = build_palette_entries(&notes, &tags);

        let zen_hits = filter_palette_entries(&all, "zen");
        assert_eq!(
            zen_hits.first().and_then(|e| e.action),
            Some(PaletteAction::ToggleZenMode)
        );

        let today_hits = filter_palette_entries(&all, "today");
        assert_eq!(today_hits.first().map(|e| e.kind), Some(CommandKind::Journal));

        let tag_hits = filter_palette_entries(&all, "#wrk");
        assert_eq!(tag_hits.first().and_then(|e| e.tag.as_deref()), Some("work"));

        let note_hits = filter_palette_entries(&all, "ppl");
        assert_eq!(note_hits.first().map(|e| e.title.as_str()), Some("Project Plan"));
    }
}
