use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::buffer::{LineEnding, TextBuffer};
use super::markdown::{DocumentHighlights, highlight_document};

/// Unique identifier for an open `Note` within a workspace session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NoteId(pub u64);

/// A single Markdown item open in the application.
#[derive(Clone, Debug)]
pub struct Note {
    pub id: NoteId,
    pub path: Option<PathBuf>,
    pub title: String,
    pub last_saved_mtime: Option<SystemTime>,
    buffer: TextBuffer,
    highlights: DocumentHighlights,
}

impl Note {
    pub fn new_scratch(id: NoteId, title: String, line_ending: LineEnding) -> Self {
        let buffer = TextBuffer::new(line_ending);
        let highlights = highlight_document("");
        Self {
            id,
            path: None,
            title,
            last_saved_mtime: None,
            buffer,
            highlights,
        }
    }

    pub fn from_loaded(
        id: NoteId,
        path: PathBuf,
        raw_text: &str,
        default_line_ending: LineEnding,
        mtime: Option<SystemTime>,
    ) -> Self {
        let title = file_title(&path);
        let buffer = TextBuffer::from_raw(raw_text, default_line_ending);
        let highlights = highlight_document(&buffer.text());
        Self {
            id,
            path: Some(path),
            title,
            last_saved_mtime: mtime,
            buffer,
            highlights,
        }
    }

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    pub fn highlights(&self) -> &DocumentHighlights {
        &self.highlights
    }

    pub fn is_dirty(&self) -> bool {
        self.buffer.is_dirty()
    }

    pub fn mutate_buffer<R>(&mut self, f: impl FnOnce(&mut TextBuffer) -> R) -> R {
        let prev_rev = self.buffer.revision();
        let result = f(&mut self.buffer);
        if self.buffer.revision() != prev_rev {
            self.rehighlight();
        }
        result
    }

    pub fn rehighlight(&mut self) {
        self.highlights = highlight_document(&self.buffer.text());
    }

    pub fn mark_saved(&mut self, path: PathBuf, mtime: Option<SystemTime>) {
        self.title = file_title(&path);
        self.path = Some(path);
        self.last_saved_mtime = mtime;
        self.buffer.mark_saved();
    }

    pub fn reload_from_disk(
        &mut self,
        raw_text: &str,
        default_line_ending: LineEnding,
        mtime: Option<SystemTime>,
    ) {
        self.buffer = TextBuffer::from_raw(raw_text, default_line_ending);
        self.last_saved_mtime = mtime;
        self.rehighlight();
    }
}

fn file_title(path: &Path) -> String {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| "Untitled.md".to_owned())
}
