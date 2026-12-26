use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gpui::{App, AppContext, Entity};

use crate::core::note::{Note, NoteId};
use crate::storage::file_io::LoadedFile;
use crate::storage::platform::{canonical_path_key, default_line_ending};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Clone, Debug)]
pub struct TabEntry {
    pub id: TabId,
    pub note: Entity<Note>,
}

#[derive(Clone, Debug, Default)]
pub struct TabHistory {
    entries: Vec<TabId>,
    cursor: Option<usize>,
}

impl TabHistory {
    pub fn visit(&mut self, tab_id: TabId) {
        if let Some(pos) = self.cursor {
            if self.entries.get(pos) == Some(&tab_id) {
                return;
            }
            self.entries.truncate(pos + 1);
        }
        self.entries.push(tab_id);
        self.cursor = Some(self.entries.len() - 1);
    }

    pub fn remove(&mut self, tab_id: TabId) {
        let current = self.cursor.and_then(|pos| self.entries.get(pos).copied());
        self.entries.retain(|id| *id != tab_id);
        if self.entries.is_empty() {
            self.cursor = None;
            return;
        }
        self.cursor = current
            .and_then(|id| self.entries.iter().position(|entry| *entry == id))
            .or(Some(self.entries.len() - 1));
    }

    pub fn can_go_back(&self) -> bool {
        self.cursor.is_some_and(|pos| pos > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        self.cursor
            .is_some_and(|pos| pos + 1 < self.entries.len())
    }

    pub fn go_back(&mut self) -> Option<TabId> {
        let pos = self.cursor?;
        if pos == 0 {
            return None;
        }
        let next = pos - 1;
        self.cursor = Some(next);
        self.entries.get(next).copied()
    }

    pub fn go_forward(&mut self) -> Option<TabId> {
        let pos = self.cursor?;
        let next = pos + 1;
        if next >= self.entries.len() {
            return None;
        }
        self.cursor = Some(next);
        self.entries.get(next).copied()
    }
}

/// Manages open `Tab`s and canonical path -> `Entity<Note>` deduplication.
pub struct WorkspaceState {
    next_note_id: u64,
    next_tab_id: u64,
    next_scratch_num: u64,
    tabs: Vec<TabEntry>,
    active_tab: Option<TabId>,
    path_index: HashMap<PathBuf, Entity<Note>>,
    history: TabHistory,
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceState {
    pub fn new() -> Self {
        Self {
            next_note_id: 1,
            next_tab_id: 1,
            next_scratch_num: 1,
            tabs: Vec::new(),
            active_tab: None,
            path_index: HashMap::new(),
            history: TabHistory::default(),
        }
    }

    pub fn tabs(&self) -> &[TabEntry] {
        &self.tabs
    }

    pub fn active_tab_id(&self) -> Option<TabId> {
        self.active_tab
    }

    pub fn active_note(&self) -> Option<&Entity<Note>> {
        let active = self.active_tab?;
        self.tabs
            .iter()
            .find(|t| t.id == active)
            .map(|t| &t.note)
    }

    pub fn note_for_tab(&self, tab_id: TabId) -> Option<&Entity<Note>> {
        self.tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| &t.note)
    }

    pub fn note_for_path(&self, path: &Path) -> Option<Entity<Note>> {
        let key = canonical_path_key(path);
        self.path_index.get(&key).cloned()
    }

    pub fn set_active_tab(&mut self, tab_id: TabId) {
        if self.tabs.iter().any(|t| t.id == tab_id) {
            self.active_tab = Some(tab_id);
            self.history.visit(tab_id);
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    pub fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }

    pub fn go_back(&mut self) -> Option<TabId> {
        let tab_id = self.history.go_back()?;
        if self.tabs.iter().any(|t| t.id == tab_id) {
            self.active_tab = Some(tab_id);
            Some(tab_id)
        } else {
            None
        }
    }

    pub fn go_forward(&mut self) -> Option<TabId> {
        let tab_id = self.history.go_forward()?;
        if self.tabs.iter().any(|t| t.id == tab_id) {
            self.active_tab = Some(tab_id);
            Some(tab_id)
        } else {
            None
        }
    }

    pub fn new_scratch(&mut self, cx: &mut App) -> TabId {
        let note_id = NoteId(self.next_note_id);
        self.next_note_id += 1;
        let title = format!("Untitled-{}.md", self.next_scratch_num);
        self.next_scratch_num += 1;

        let note = cx.new(|_| Note::new_scratch(note_id, title, default_line_ending()));
        self.push_tab(note)
    }

    /// Focuses an existing `Tab` if `path` is already open, returning `Some(tab_id)`.
    pub fn focus_existing_path(&mut self, path: &Path) -> Option<TabId> {
        let key = canonical_path_key(path);
        let existing_note = self.path_index.get(&key)?.clone();
        let tab = self
            .tabs
            .iter()
            .find(|t| t.note == existing_note)?;
        self.active_tab = Some(tab.id);
        self.history.visit(tab.id);
        Some(tab.id)
    }

    /// Opens a loaded file, deduplicating against already-open canonical paths.
    pub fn open_loaded(&mut self, loaded: LoadedFile, cx: &mut App) -> TabId {
        let key = canonical_path_key(&loaded.path);
        if let Some(tab_id) = self.focus_existing_path(&key) {
            return tab_id;
        }

        let note_id = NoteId(self.next_note_id);
        self.next_note_id += 1;
        let note = cx.new(|_| {
            Note::from_loaded(
                note_id,
                key.clone(),
                &loaded.raw_text,
                default_line_ending(),
                loaded.mtime,
            )
        });
        self.path_index.insert(key, note.clone());
        self.push_tab(note)
    }

    /// Updates path deduplication map when a scratch or renamed `Note` is saved.
    pub fn record_saved_path(&mut self, note: &Entity<Note>, old_path: Option<PathBuf>, new_path: &Path) {
        if let Some(old) = old_path {
            let old_key = canonical_path_key(&old);
            self.path_index.remove(&old_key);
        }
        let new_key = canonical_path_key(new_path);
        self.path_index.insert(new_key, note.clone());
    }

    pub fn close_tab(&mut self, tab_id: TabId, cx: &App) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let removed = self.tabs.remove(pos);
        self.history.remove(tab_id);

        let still_referenced = self.tabs.iter().any(|t| t.note == removed.note);
        if !still_referenced
            && let Some(path) = removed.note.read(cx).path.as_ref()
        {
            let key = canonical_path_key(path);
            self.path_index.remove(&key);
        }

        if self.active_tab == Some(tab_id) {
            self.active_tab = if self.tabs.is_empty() {
                None
            } else {
                let next_idx = pos.min(self.tabs.len() - 1);
                Some(self.tabs[next_idx].id)
            };
        }
    }

    pub fn cycle_tab(&mut self, delta: isize) {
        if self.tabs.is_empty() {
            return;
        }
        let current = self
            .active_tab
            .and_then(|id| self.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0) as isize;
        let len = self.tabs.len() as isize;
        let next = (current + delta).rem_euclid(len) as usize;
        let next_id = self.tabs[next].id;
        self.active_tab = Some(next_id);
        self.history.visit(next_id);
    }

    pub fn first_dirty_tab(&self, cx: &App) -> Option<(TabId, String)> {
        self.tabs.iter().find_map(|t| {
            let note = t.note.read(cx);
            note.is_dirty().then(|| (t.id, note.title.clone()))
        })
    }

    fn push_tab(&mut self, note: Entity<Note>) -> TabId {
        let id = TabId(self.next_tab_id);
        self.next_tab_id += 1;
        self.tabs.push(TabEntry { id, note });
        self.active_tab = Some(id);
        self.history.visit(id);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_history_tracks_back_forward_truncates_and_prunes_closed_tabs() {
        let mut h = TabHistory::default();
        assert!(!h.can_go_back());
        assert!(!h.can_go_forward());

        h.visit(TabId(1));
        h.visit(TabId(1)); // duplicate suppressed
        h.visit(TabId(2));
        h.visit(TabId(3));
        assert!(h.can_go_back());
        assert!(!h.can_go_forward());

        assert_eq!(h.go_back(), Some(TabId(2)));
        assert!(h.can_go_forward());
        assert_eq!(h.go_back(), Some(TabId(1)));
        assert!(!h.can_go_back());

        assert_eq!(h.go_forward(), Some(TabId(2)));
        // Visiting new tab while mid-history drops forward branch
        h.visit(TabId(4));
        assert!(!h.can_go_forward());
        assert_eq!(h.go_back(), Some(TabId(2)));

        // Removing a tab prunes it safely
        h.remove(TabId(1));
        assert!(!h.can_go_back());
    }
}
