use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// Semantic syntax categories for raw Markdown rendering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenKind {
    Plain,
    CodeBlock,
    Blockquote,
    Heading,
    Punctuation,
    ListMarker,
    Emphasis,
    Strong,
    LinkUrl,
    LinkLabel,
    InlineCode,
}

/// A contiguous byte range within a single line sharing one `TokenKind`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineSegment {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

/// Per-line highlight metadata and ordered syntax segments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineHighlight {
    pub is_code_block: bool,
    pub is_blockquote: bool,
    pub is_heading: bool,
    pub segments: Vec<LineSegment>,
}

/// Cached per-line highlight table for a Markdown document.
#[derive(Clone, Debug, Default)]
pub struct DocumentHighlights {
    lines: Vec<LineHighlight>,
}

impl DocumentHighlights {
    pub fn line(&self, row: usize) -> Option<&LineHighlight> {
        self.lines.get(row)
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

/// Computes per-line syntax spans from normalized `\n` Markdown text.
pub fn highlight_document(text: &str) -> DocumentHighlights {
    let mut kinds = vec![TokenKind::Plain; text.len()];
    let mut line_starts = vec![0usize];
    for (idx, b) in text.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(idx + 1);
        }
    }
    let line_count = line_starts.len();
    let mut line_flags = vec![(false, false, false); line_count]; // (code_block, blockquote, heading)

    let mut options = Options::empty();
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_STRIKETHROUGH);

    let mut heading_start: Option<usize> = None;
    let mut code_block_start: Option<usize> = None;
    let mut quote_start: Option<usize> = None;
    let mut strong_start: Option<usize> = None;
    let mut emphasis_start: Option<usize> = None;
    let mut link_start: Option<usize> = None;

    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                heading_start = Some(range.start);
                let row = line_index_for_byte(&line_starts, range.start);
                line_flags[row].2 = true;
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(start) = heading_start.take() {
                    let end = range.end.min(text.len());
                    paint_range(&mut kinds, start..end, TokenKind::Heading);
                    let marker_len = text[start..end]
                        .bytes()
                        .take_while(|&b| b == b'#')
                        .count();
                    let punct_end = (start + marker_len + usize::from(text[start + marker_len..end].starts_with(' '))).min(end);
                    paint_range(&mut kinds, start..punct_end, TokenKind::Punctuation);
                }
            }
            Event::Start(Tag::CodeBlock(_)) => {
                code_block_start = Some(range.start);
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(start) = code_block_start.take() {
                    let end = range.end.min(text.len());
                    let start_row = line_index_for_byte(&line_starts, start);
                    let end_probe = end.saturating_sub(usize::from(end > start && text.as_bytes()[end - 1] == b'\n'));
                    let end_row = line_index_for_byte(&line_starts, end_probe);
                    for flag in &mut line_flags[start_row..=end_row] {
                        flag.0 = true;
                    }
                    paint_range(&mut kinds, start..end, TokenKind::CodeBlock);
                    paint_fence_lines(text, start, end, &mut kinds);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                quote_start = Some(range.start);
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                if let Some(start) = quote_start.take() {
                    let end = range.end.min(text.len());
                    let start_row = line_index_for_byte(&line_starts, start);
                    let end_probe = end.saturating_sub(usize::from(end > start && text.as_bytes()[end - 1] == b'\n'));
                    let end_row = line_index_for_byte(&line_starts, end_probe);
                    for flag in &mut line_flags[start_row..=end_row] {
                        flag.1 = true;
                    }
                    paint_range(&mut kinds, start..end, TokenKind::Blockquote);
                    paint_quote_markers(text, start, end, &mut kinds);
                }
            }
            Event::Start(Tag::Item) => {
                paint_list_marker(text, range.start, range.end.min(text.len()), &mut kinds);
            }
            Event::TaskListMarker(_) => {
                paint_range(&mut kinds, range.start..range.end.min(text.len()), TokenKind::ListMarker);
            }
            Event::Start(Tag::Strong) => strong_start = Some(range.start),
            Event::End(TagEnd::Strong) => {
                if let Some(start) = strong_start.take() {
                    let end = range.end.min(text.len());
                    paint_delimited(&mut kinds, text, start..end, 2, TokenKind::Strong);
                }
            }
            Event::Start(Tag::Emphasis) => emphasis_start = Some(range.start),
            Event::End(TagEnd::Emphasis) => {
                if let Some(start) = emphasis_start.take() {
                    let end = range.end.min(text.len());
                    paint_delimited(&mut kinds, text, start..end, 1, TokenKind::Emphasis);
                }
            }
            Event::Start(Tag::Link { .. }) => link_start = Some(range.start),
            Event::End(TagEnd::Link) => {
                if let Some(start) = link_start.take() {
                    let end = range.end.min(text.len());
                    paint_link(&mut kinds, text, start..end);
                }
            }
            Event::Code(_) => {
                paint_range(&mut kinds, range.start..range.end.min(text.len()), TokenKind::InlineCode);
            }
            Event::Rule => {
                paint_range(&mut kinds, range.start..range.end.min(text.len()), TokenKind::Punctuation);
            }
            _ => {}
        }
    }

    let mut lines = Vec::with_capacity(line_count);
    for row in 0..line_count {
        let start = line_starts[row];
        let end = if row + 1 < line_count {
            line_starts[row + 1] - 1
        } else {
            text.len()
        };
        let (is_code_block, is_blockquote, is_heading) = line_flags[row];
        lines.push(LineHighlight {
            is_code_block,
            is_blockquote,
            is_heading,
            segments: slice_line_segments(text, &kinds, start, end),
        });
    }

    DocumentHighlights { lines }
}

fn line_index_for_byte(line_starts: &[usize], byte: usize) -> usize {
    match line_starts.binary_search(&byte) {
        Ok(idx) => idx,
        Err(idx) => idx.saturating_sub(1),
    }
}

fn paint_range(kinds: &mut [TokenKind], range: Range<usize>, kind: TokenKind) {
    let start = range.start.min(kinds.len());
    let end = range.end.min(kinds.len());
    for slot in &mut kinds[start..end] {
        if kind > *slot {
            *slot = kind;
        }
    }
}

fn paint_delimited(
    kinds: &mut [TokenKind],
    text: &str,
    range: Range<usize>,
    delim_len: usize,
    inner_kind: TokenKind,
) {
    if range.end.saturating_sub(range.start) <= delim_len * 2 {
        paint_range(kinds, range, TokenKind::Punctuation);
        return;
    }
    let open_end = range.start + delim_len;
    let close_start = range.end - delim_len;
    if text.is_char_boundary(open_end) && text.is_char_boundary(close_start) {
        paint_range(kinds, range.start..open_end, TokenKind::Punctuation);
        paint_range(kinds, open_end..close_start, inner_kind);
        paint_range(kinds, close_start..range.end, TokenKind::Punctuation);
    } else {
        paint_range(kinds, range, inner_kind);
    }
}

fn paint_link(kinds: &mut [TokenKind], text: &str, range: Range<usize>) {
    let slice = &text[range.start..range.end];
    if let Some(split_rel) = slice.find("](")
        && slice.starts_with('[')
        && slice.ends_with(')')
    {
        let label_start = range.start + 1;
        let label_end = range.start + split_rel;
        let url_start = label_end + 2;
        let url_end = range.end - 1;
        paint_range(kinds, range.start..label_start, TokenKind::Punctuation);
        paint_range(kinds, label_start..label_end, TokenKind::LinkLabel);
        paint_range(kinds, label_end..url_start, TokenKind::Punctuation);
        paint_range(kinds, url_start..url_end, TokenKind::LinkUrl);
        paint_range(kinds, url_end..range.end, TokenKind::Punctuation);
    } else {
        paint_range(kinds, range, TokenKind::LinkLabel);
    }
}

fn paint_list_marker(text: &str, start: usize, end: usize, kinds: &mut [TokenKind]) {
    let slice = &text[start..end];
    let trimmed = slice.trim_start_matches([' ', '\t']);
    let indent = slice.len() - trimmed.len();
    let marker_start = start + indent;
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        paint_range(kinds, marker_start..marker_start + 1, TokenKind::ListMarker);
    } else if let Some(dot_rel) = trimmed.find(". ")
        && trimmed[..dot_rel].bytes().all(|b| b.is_ascii_digit())
    {
        paint_range(kinds, marker_start..marker_start + dot_rel + 1, TokenKind::ListMarker);
    }
}

fn paint_fence_lines(text: &str, start: usize, end: usize, kinds: &mut [TokenKind]) {
    let slice = &text[start..end];
    if let Some(first_nl) = slice.find('\n')
        && (slice[..first_nl].trim_start().starts_with("```")
            || slice[..first_nl].trim_start().starts_with("~~~"))
    {
        paint_range(kinds, start..start + first_nl, TokenKind::Punctuation);
    }
    let trimmed_end = slice.trim_end_matches('\n');
    if let Some(last_nl) = trimmed_end.rfind('\n') {
        let last_line = &trimmed_end[last_nl + 1..];
        if last_line.trim_start().starts_with("```") || last_line.trim_start().starts_with("~~~") {
            let abs_start = start + last_nl + 1;
            let abs_end = start + trimmed_end.len();
            paint_range(kinds, abs_start..abs_end, TokenKind::Punctuation);
        }
    }
}

fn paint_quote_markers(text: &str, start: usize, end: usize, kinds: &mut [TokenKind]) {
    let mut pos = start;
    for line in text[start..end].split('\n') {
        let trimmed = line.trim_start_matches(' ');
        let offset = line.len() - trimmed.len();
        if trimmed.starts_with('>') {
            paint_range(kinds, pos + offset..pos + offset + 1, TokenKind::Punctuation);
        }
        pos += line.len() + 1;
    }
}

fn slice_line_segments(
    text: &str,
    kinds: &[TokenKind],
    line_start: usize,
    line_end: usize,
) -> Vec<LineSegment> {
    if line_start >= line_end {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut seg_start = 0usize;
    let mut current_kind = kinds[line_start];
    let rel_len = line_end - line_start;

    for (rel_idx, _) in text[line_start..line_end].char_indices().skip(1) {
        let kind = kinds[line_start + rel_idx];
        if kind != current_kind {
            segments.push(LineSegment {
                range: seg_start..rel_idx,
                kind: current_kind,
            });
            seg_start = rel_idx;
            current_kind = kind;
        }
    }
    segments.push(LineSegment {
        range: seg_start..rel_len,
        kind: current_kind,
    });
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_heading_inline_code_and_fenced_block() {
        let src = "# Title\nUse `TextBuffer` with **UTF-8**\n```rust\nlet x = 1;\n```\n";
        let hl = highlight_document(src);

        let line0 = hl.line(0).unwrap();
        assert!(line0.is_heading);
        assert_eq!(line0.segments[0].kind, TokenKind::Punctuation);
        assert_eq!(&"# Title"[line0.segments[0].range.clone()], "# ");
        assert_eq!(line0.segments[1].kind, TokenKind::Heading);

        let line1 = hl.line(1).unwrap();
        assert!(line1.segments.iter().any(|s| s.kind == TokenKind::InlineCode));
        assert!(line1.segments.iter().any(|s| s.kind == TokenKind::Strong));

        assert!(hl.line(2).unwrap().is_code_block);
        assert!(hl.line(3).unwrap().is_code_block);
        assert!(hl.line(4).unwrap().is_code_block);
    }

    #[test]
    fn highlights_task_list_and_links() {
        let src = "- [x] Done via [pulldown-cmark](https://docs.rs)";
        let hl = highlight_document(src);
        let line0 = hl.line(0).unwrap();
        assert!(line0.segments.iter().any(|s| s.kind == TokenKind::ListMarker));
        assert!(line0.segments.iter().any(|s| s.kind == TokenKind::LinkLabel));
        assert!(line0.segments.iter().any(|s| s.kind == TokenKind::LinkUrl));
    }
}
