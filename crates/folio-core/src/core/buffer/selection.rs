use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Byte-offset selection inside a normalized UTF-8 `TextBuffer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub head: usize,
}

impl Selection {
    pub fn collapsed(offset: usize) -> Self {
        Self {
            anchor: offset,
            head: offset,
        }
    }

    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    pub fn range(&self) -> Range<usize> {
        if self.anchor <= self.head {
            self.anchor..self.head
        } else {
            self.head..self.anchor
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn is_reversed(&self) -> bool {
        self.head < self.anchor
    }
}

/// Returns the byte offset of the previous grapheme cluster before `offset`.
pub fn prev_grapheme(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    text[..clamped]
        .grapheme_indices(true)
        .next_back()
        .map(|(idx, _)| idx)
        .unwrap_or(0)
}

/// Returns the byte offset of the next grapheme cluster after `offset`.
pub fn next_grapheme(text: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(text, offset);
    if clamped >= text.len() {
        return text.len();
    }
    text[clamped..]
        .grapheme_indices(true)
        .nth(1)
        .map(|(rel, _)| clamped + rel)
        .unwrap_or(text.len())
}

/// Clamps `offset` down to a valid UTF-8 character boundary within `text`.
pub fn clamp_char_boundary(text: &str, offset: usize) -> usize {
    let mut pos = offset.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}
