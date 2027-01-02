pub mod history;
pub mod selection;

use std::ops::Range;

use ropey::Rope;

use history::History;
use selection::{Selection, next_grapheme, prev_grapheme};

/// Original or target line-ending convention for a `Note` on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
}

impl LineEnding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }
}

/// Editable UTF-8 text model backed by `ropey::Rope` with normalized `\n` line endings.
#[derive(Clone, Debug)]
pub struct TextBuffer {
    rope: Rope,
    selection: Selection,
    history: History,
    line_ending: LineEnding,
    revision: usize,
    saved_revision: usize,
    goal_col: Option<usize>,
}

impl TextBuffer {
    pub fn new(line_ending: LineEnding) -> Self {
        Self {
            rope: Rope::new(),
            selection: Selection::collapsed(0),
            history: History::new(),
            line_ending,
            revision: 0,
            saved_revision: 0,
            goal_col: None,
        }
    }

    /// Creates a buffer from raw file text, normalizing CRLF/CR to LF internally.
    pub fn from_raw(raw_text: &str, default_line_ending: LineEnding) -> Self {
        let detected = if raw_text.contains("\r\n") {
            LineEnding::Crlf
        } else if raw_text.contains('\n') {
            LineEnding::Lf
        } else {
            default_line_ending
        };
        let normalized = normalize_newlines(raw_text);
        Self {
            rope: Rope::from_str(&normalized),
            selection: Selection::collapsed(0),
            history: History::new(),
            line_ending: detected,
            revision: 0,
            saved_revision: 0,
            goal_col: None,
        }
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    pub fn set_line_ending(&mut self, line_ending: LineEnding) {
        self.line_ending = line_ending;
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn revision(&self) -> usize {
        self.revision
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    pub fn len_utf16(&self) -> usize {
        self.rope.len_utf16_cu()
    }

    pub fn is_empty(&self) -> bool {
        self.rope.len_bytes() == 0
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// Exports text converted back to the buffer's configured `LineEnding`.
    pub fn export_text(&self) -> String {
        let normalized = self.rope.to_string();
        match self.line_ending {
            LineEnding::Lf => normalized,
            LineEnding::Crlf => normalized.replace('\n', "\r\n"),
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn cursor_offset(&self) -> usize {
        self.selection.head
    }

    pub fn set_selection(&mut self, selection: Selection) {
        let anchor = self.clamp_byte_to_char_boundary(selection.anchor);
        let head = self.clamp_byte_to_char_boundary(selection.head);
        self.selection = Selection::new(anchor, head);
        self.goal_col = None;
    }

    pub fn move_to(&mut self, offset: usize) {
        let clamped = self.clamp_byte_to_char_boundary(offset);
        self.selection = Selection::collapsed(clamped);
        self.goal_col = None;
    }

    pub fn select_to(&mut self, offset: usize) {
        let clamped = self.clamp_byte_to_char_boundary(offset);
        self.selection.head = clamped;
        self.goal_col = None;
    }

    pub fn select_all(&mut self) {
        self.selection = Selection::new(0, self.rope.len_bytes());
        self.goal_col = None;
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines().max(1)
    }

    pub fn line_text(&self, row: usize) -> String {
        if row >= self.line_count() {
            return String::new();
        }
        let slice = self.rope.line(row);
        let mut s = slice.to_string();
        if s.ends_with('\n') {
            s.pop();
        }
        if s.ends_with('\r') {
            s.pop();
        }
        s
    }

    /// Returns the byte range of `row` excluding any trailing newline.
    pub fn line_byte_range(&self, row: usize) -> Range<usize> {
        let count = self.line_count();
        let row = row.min(count - 1);
        let start_char = self.rope.line_to_char(row);
        let start_byte = self.rope.char_to_byte(start_char);
        let line = self.rope.line(row);
        let mut len_bytes = line.len_bytes();
        if len_bytes > 0 && line.byte(len_bytes - 1) == b'\n' {
            len_bytes -= 1;
        }
        start_byte..(start_byte + len_bytes)
    }

    /// Returns 1-based `(line, column)` in Unicode scalar values.
    pub fn cursor_line_col(&self) -> (usize, usize) {
        let byte_idx = self.clamp_byte_to_char_boundary(self.selection.head);
        let char_idx = self.rope.byte_to_char(byte_idx);
        let row = self.rope.char_to_line(char_idx);
        let line_start_char = self.rope.line_to_char(row);
        (row + 1, char_idx.saturating_sub(line_start_char) + 1)
    }

    pub fn word_count(&self) -> usize {
        self.rope
            .to_string()
            .split_whitespace()
            .count()
    }

    pub fn char_count(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn slice_to_string(&self, range: Range<usize>) -> String {
        let start = self.clamp_byte_to_char_boundary(range.start);
        let end = self.clamp_byte_to_char_boundary(range.end.max(start));
        let start_char = self.rope.byte_to_char(start);
        let end_char = self.rope.byte_to_char(end);
        self.rope.slice(start_char..end_char).to_string()
    }

    pub fn byte_to_utf16(&self, byte_offset: usize) -> usize {
        let clamped = self.clamp_byte_to_char_boundary(byte_offset);
        let char_idx = self.rope.byte_to_char(clamped);
        self.rope.char_to_utf16_cu(char_idx)
    }

    pub fn utf16_to_byte(&self, utf16_offset: usize) -> usize {
        let clamped = utf16_offset.min(self.rope.len_utf16_cu());
        let char_idx = self.rope.utf16_cu_to_char(clamped);
        self.rope.char_to_byte(char_idx)
    }

    /// Replaces `range` (or the active selection if `None`) with normalized `new_text`.
    pub fn replace_range(&mut self, range: Option<Range<usize>>, new_text: &str) {
        let raw_range = range.unwrap_or_else(|| self.selection.range());
        let start = self.clamp_byte_to_char_boundary(raw_range.start);
        let end = self.clamp_byte_to_char_boundary(raw_range.end.max(start));

        let normalized = normalize_newlines(new_text);
        if start == end && normalized.is_empty() {
            return;
        }

        let start_char = self.rope.byte_to_char(start);
        let end_char = self.rope.byte_to_char(end);
        let deleted = self.rope.slice(start_char..end_char).to_string();
        let before = self.selection;

        if start_char < end_char {
            self.rope.remove(start_char..end_char);
        }
        if !normalized.is_empty() {
            self.rope.insert(start_char, &normalized);
        }

        let new_cursor = start + normalized.len();
        let after = Selection::collapsed(new_cursor);
        self.selection = after;
        self.goal_col = None;
        self.revision = self.history.record(
            start,
            deleted,
            normalized,
            before,
            after,
            self.revision,
        );
    }

    pub fn backspace(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.replace_range(None, "");
            return true;
        }
        let cursor = self.selection.head;
        if cursor == 0 {
            return false;
        }
        let prev = self.prev_grapheme_offset(cursor);
        self.replace_range(Some(prev..cursor), "");
        true
    }

    pub fn delete(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.replace_range(None, "");
            return true;
        }
        let cursor = self.selection.head;
        if cursor >= self.rope.len_bytes() {
            return false;
        }
        let next = self.next_grapheme_offset(cursor);
        self.replace_range(Some(cursor..next), "");
        true
    }

    pub fn delete_word_left(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.replace_range(None, "");
            return true;
        }
        let cursor = self.selection.head;
        if cursor == 0 {
            return false;
        }
        let target = self.prev_word_offset(cursor);
        if target >= cursor {
            return false;
        }
        self.replace_range(Some(target..cursor), "");
        true
    }

    pub fn delete_word_right(&mut self) -> bool {
        if !self.selection.is_empty() {
            self.replace_range(None, "");
            return true;
        }
        let cursor = self.selection.head;
        if cursor >= self.rope.len_bytes() {
            return false;
        }
        let target = self.next_word_offset(cursor);
        if target <= cursor {
            return false;
        }
        self.replace_range(Some(cursor..target), "");
        true
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend && !self.selection.is_empty() {
            self.move_to(self.selection.range().start);
            return;
        }
        let target = self.prev_grapheme_offset(self.selection.head);
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend && !self.selection.is_empty() {
            self.move_to(self.selection.range().end);
            return;
        }
        let target = self.next_grapheme_offset(self.selection.head);
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_word_left(&mut self, extend: bool) {
        let target = self.prev_word_offset(self.selection.head);
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_word_right(&mut self, extend: bool) {
        let target = self.next_word_offset(self.selection.head);
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_line_home(&mut self, extend: bool) {
        let row = self.cursor_row();
        let target = self.line_byte_range(row).start;
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_line_end(&mut self, extend: bool) {
        let row = self.cursor_row();
        let target = self.line_byte_range(row).end;
        self.apply_horizontal_move(target, extend);
    }

    pub fn move_up(&mut self, extend: bool) {
        self.move_vertical(-1, extend);
    }

    pub fn move_down(&mut self, extend: bool) {
        self.move_vertical(1, extend);
    }

    pub fn undo(&mut self) -> bool {
        let Some(tx) = self.history.pop_undo() else {
            return false;
        };
        let start_char = self.rope.byte_to_char(tx.range_start);
        let inserted_end_char = self.rope.byte_to_char(tx.range_start + tx.inserted.len());
        if start_char < inserted_end_char {
            self.rope.remove(start_char..inserted_end_char);
        }
        if !tx.deleted.is_empty() {
            self.rope.insert(start_char, &tx.deleted);
        }
        self.selection = tx.before;
        self.revision = tx.prev_revision;
        self.goal_col = None;
        self.history.push_redo(tx);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(tx) = self.history.pop_redo() else {
            return false;
        };
        let start_char = self.rope.byte_to_char(tx.range_start);
        let deleted_end_char = self.rope.byte_to_char(tx.range_start + tx.deleted.len());
        if start_char < deleted_end_char {
            self.rope.remove(start_char..deleted_end_char);
        }
        if !tx.inserted.is_empty() {
            self.rope.insert(start_char, &tx.inserted);
        }
        self.selection = tx.after;
        self.revision = tx.next_revision;
        self.goal_col = None;
        self.history.push_undo(tx);
        true
    }

    fn apply_horizontal_move(&mut self, target: usize, extend: bool) {
        if extend {
            self.select_to(target);
        } else {
            self.move_to(target);
        }
    }

    fn move_vertical(&mut self, delta: isize, extend: bool) {
        let row = self.cursor_row();
        let line_start_char = self.rope.line_to_char(row);
        let cursor_char = self.rope.byte_to_char(self.clamp_byte_to_char_boundary(self.selection.head));
        let col = self.goal_col.unwrap_or(cursor_char.saturating_sub(line_start_char));

        let next_row = if delta < 0 {
            if row == 0 {
                0
            } else {
                row - 1
            }
        } else {
            (row + 1).min(self.line_count() - 1)
        };

        let target = if delta < 0 && row == 0 {
            0
        } else if delta > 0 && row + 1 >= self.line_count() {
            self.rope.len_bytes()
        } else {
            let line_range = self.line_byte_range(next_row);
            let line_text = self.slice_to_string(line_range.clone());
            let byte_in_line = line_text
                .char_indices()
                .nth(col)
                .map(|(idx, _)| idx)
                .unwrap_or(line_text.len());
            line_range.start + byte_in_line
        };

        if extend {
            self.selection.head = target;
        } else {
            self.selection = Selection::collapsed(target);
        }
        self.goal_col = Some(col);
    }

    fn cursor_row(&self) -> usize {
        let byte_idx = self.clamp_byte_to_char_boundary(self.selection.head);
        let char_idx = self.rope.byte_to_char(byte_idx);
        self.rope.char_to_line(char_idx)
    }

    fn prev_grapheme_offset(&self, byte_offset: usize) -> usize {
        let row = self.rope.char_to_line(self.rope.byte_to_char(self.clamp_byte_to_char_boundary(byte_offset)));
        let line_range = self.line_byte_range(row);
        if byte_offset <= line_range.start {
            if row == 0 {
                return 0;
            }
            return self.line_byte_range(row - 1).end;
        }
        let line = self.slice_to_string(line_range.clone());
        line_range.start + prev_grapheme(&line, byte_offset - line_range.start)
    }

    fn next_grapheme_offset(&self, byte_offset: usize) -> usize {
        let row = self.rope.char_to_line(self.rope.byte_to_char(self.clamp_byte_to_char_boundary(byte_offset)));
        let line_range = self.line_byte_range(row);
        if byte_offset >= line_range.end {
            if row + 1 >= self.line_count() {
                return self.rope.len_bytes();
            }
            return self.line_byte_range(row + 1).start;
        }
        let line = self.slice_to_string(line_range.clone());
        line_range.start + next_grapheme(&line, byte_offset - line_range.start)
    }

    fn prev_word_offset(&self, byte_offset: usize) -> usize {
        let clamped = self.clamp_byte_to_char_boundary(byte_offset);
        if clamped == 0 {
            return 0;
        }
        let row = self.rope.char_to_line(self.rope.byte_to_char(clamped));
        let line_range = self.line_byte_range(row);
        if clamped <= line_range.start {
            return self.line_byte_range(row - 1).end;
        }
        let line = self.slice_to_string(line_range.start..clamped);
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let rel = prev_word_char_index(chars.iter().map(|&(_, c)| c));
        line_range.start + chars.get(rel).map_or(line.len(), |&(i, _)| i)
    }

    fn next_word_offset(&self, byte_offset: usize) -> usize {
        let clamped = self.clamp_byte_to_char_boundary(byte_offset);
        let total = self.rope.len_bytes();
        if clamped >= total {
            return total;
        }
        let row = self.rope.char_to_line(self.rope.byte_to_char(clamped));
        let line_range = self.line_byte_range(row);
        if clamped >= line_range.end {
            return if row + 1 >= self.line_count() {
                total
            } else {
                self.line_byte_range(row + 1).start
            };
        }
        let line = self.slice_to_string(clamped..line_range.end);
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let rel = next_word_char_index(chars.iter().map(|&(_, c)| c));
        clamped + chars.get(rel).map_or(line.len(), |&(i, _)| i)
    }

    fn clamp_byte_to_char_boundary(&self, byte_offset: usize) -> usize {
        let clamped = byte_offset.min(self.rope.len_bytes());
        let char_idx = self.rope.byte_to_char(clamped);
        let candidate = self.rope.char_to_byte(char_idx);
        if candidate > clamped && char_idx > 0 {
            self.rope.char_to_byte(char_idx - 1)
        } else {
            candidate
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordCharClass {
    Newline,
    Space,
    Word,
    Punct,
}

pub(crate) fn word_char_class(ch: char) -> WordCharClass {
    if ch == '\n' {
        WordCharClass::Newline
    } else if ch.is_whitespace() {
        WordCharClass::Space
    } else if ch.is_alphanumeric() || ch == '_' {
        WordCharClass::Word
    } else {
        WordCharClass::Punct
    }
}

/// Returns the char index (in `0..=chars.len()`) reached when stepping one word left from the end.
pub(crate) fn prev_word_char_index(chars: impl DoubleEndedIterator<Item = char> + ExactSizeIterator) -> usize {
    let items: Vec<char> = chars.collect();
    let mut idx = items.len();
    if idx == 0 {
        return 0;
    }
    if word_char_class(items[idx - 1]) == WordCharClass::Newline {
        return idx - 1;
    }
    while idx > 0 && word_char_class(items[idx - 1]) == WordCharClass::Space {
        idx -= 1;
    }
    if idx == 0 || word_char_class(items[idx - 1]) == WordCharClass::Newline {
        return idx;
    }
    let target = word_char_class(items[idx - 1]);
    while idx > 0 && word_char_class(items[idx - 1]) == target {
        idx -= 1;
    }
    idx
}

/// Returns the char index (in `0..=chars.len()`) reached when stepping one word right from `0`.
pub(crate) fn next_word_char_index(chars: impl Iterator<Item = char>) -> usize {
    let items: Vec<char> = chars.collect();
    let len = items.len();
    let mut idx = 0;
    if idx >= len {
        return 0;
    }
    if word_char_class(items[idx]) == WordCharClass::Newline {
        return 1;
    }
    while idx < len && word_char_class(items[idx]) == WordCharClass::Space {
        idx += 1;
    }
    if idx >= len || word_char_class(items[idx]) == WordCharClass::Newline {
        return idx;
    }
    let target = word_char_class(items[idx]);
    while idx < len && word_char_class(items[idx]) == target {
        idx += 1;
    }
    idx
}

fn normalize_newlines(input: &str) -> String {
    if !input.contains('\r') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_crlf_and_preserves_on_export() {
        let mut buf = TextBuffer::from_raw("# Hi\r\nthere\r\n", LineEnding::Lf);
        assert_eq!(buf.line_ending(), LineEnding::Crlf);
        assert_eq!(buf.text(), "# Hi\nthere\n");
        assert_eq!(buf.export_text(), "# Hi\r\nthere\r\n");
        assert!(!buf.is_dirty());

        buf.replace_range(Some(0..0), "!");
        assert!(buf.is_dirty());
        assert_eq!(buf.export_text(), "!# Hi\r\nthere\r\n");
    }

    #[test]
    fn undo_to_saved_revision_clears_dirty_flag() {
        let mut buf = TextBuffer::new(LineEnding::Lf);
        buf.replace_range(None, "a");
        buf.replace_range(None, "b");
        buf.replace_range(None, " ");
        buf.replace_range(None, "c");
        assert!(buf.is_dirty());
        assert_eq!(buf.text(), "ab c");

        // Coalesced "ab" + " " + "c" => 3 undo steps
        assert!(buf.undo());
        assert_eq!(buf.text(), "ab ");
        assert!(buf.undo());
        assert_eq!(buf.text(), "ab");
        assert!(buf.undo());
        assert_eq!(buf.text(), "");
        assert!(!buf.is_dirty());

        assert!(buf.redo());
        assert_eq!(buf.text(), "ab");
        assert!(buf.is_dirty());
    }

    #[test]
    fn utf16_roundtrip_handles_multibyte_and_emoji() {
        let buf = TextBuffer::from_raw("a🦀b\nc", LineEnding::Lf);
        let b_offset = "a🦀".len();
        let utf16 = buf.byte_to_utf16(b_offset);
        assert_eq!(utf16, 3); // 'a' (1) + '🦀' (2)
        assert_eq!(buf.utf16_to_byte(utf16), b_offset);
    }

    #[test]
    fn vertical_navigation_preserves_goal_column() {
        let mut buf = TextBuffer::from_raw("123456\nhi\n123456", LineEnding::Lf);
        buf.move_to(5); // col 6 on line 1
        buf.move_down(false);
        assert_eq!(buf.cursor_line_col(), (2, 3)); // clamped to end of "hi"
        buf.move_down(false);
        assert_eq!(buf.cursor_line_col(), (3, 6)); // restored goal col
    }

    #[test]
    fn word_navigation_and_deletion_respect_word_punctuation_and_newline_boundaries() {
        let mut buf = TextBuffer::from_raw("hello   world.foo\nnext", LineEnding::Lf);
        buf.move_to("hello   world.foo".len());

        // Ctrl+Backspace deletes word ("foo"), then ".", then "world", then trailing spaces?
        assert!(buf.delete_word_left());
        assert_eq!(buf.text(), "hello   world.\nnext");
        assert!(buf.delete_word_left());
        assert_eq!(buf.text(), "hello   world\nnext");
        assert!(buf.delete_word_left());
        assert_eq!(buf.text(), "hello   \nnext");
        assert!(buf.delete_word_left());
        assert_eq!(buf.text(), "\nnext");

        // Undo restores cleanly
        assert!(buf.undo());
        assert_eq!(buf.text(), "hello   \nnext");

        // Word movement and Ctrl+Delete
        let mut nav = TextBuffer::from_raw("alpha   beta.gamma\nomega", LineEnding::Lf);
        nav.move_word_right(false);
        assert_eq!(nav.cursor_offset(), "alpha".len());
        nav.move_word_right(false);
        assert_eq!(nav.cursor_offset(), "alpha   beta".len());
        nav.move_word_left(false);
        assert_eq!(nav.cursor_offset(), "alpha   ".len());

        nav.move_word_left(true); // select "   " + "alpha"
        assert_eq!(nav.selection().range(), 0.."alpha   ".len());
        assert!(nav.delete_word_left()); // deletes active selection
        assert_eq!(nav.text(), "beta.gamma\nomega");

        assert!(nav.delete_word_right());
        assert_eq!(nav.text(), ".gamma\nomega");
        assert!(nav.delete_word_right());
        assert_eq!(nav.text(), "gamma\nomega");

        // At newline boundary, Ctrl+Backspace on "omega" crosses newline only after "omega" or from line start
        nav.move_to("gamma\n".len());
        assert!(nav.delete_word_left());
        assert_eq!(nav.text(), "gammaomega");
    }
}
