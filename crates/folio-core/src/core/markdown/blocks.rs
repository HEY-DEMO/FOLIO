use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::split_folio_meta;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl CalloutKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Tip => "TIP",
            Self::Important => "IMPORTANT",
            Self::Warning => "WARNING",
            Self::Caution => "CAUTION",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FencedCodeBlock {
    pub raw_range: Range<usize>,
    pub language: Option<String>,
    pub code_text: String,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableAlign {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownTableBlock {
    pub raw_range: Range<usize>,
    pub headers: Vec<String>,
    pub alignments: Vec<TableAlign>,
    pub rows: Vec<Vec<String>>,
    pub start_line: usize,
    pub end_line: usize,
}

pub fn parse_callout_header(line: &str) -> Option<CalloutKind> {
    let after_quote = line.trim_start().strip_prefix('>')?.trim_start();
    let upper = after_quote.to_ascii_uppercase();
    for (tag, kind) in [
        ("[!NOTE]", CalloutKind::Note),
        ("[!TIP]", CalloutKind::Tip),
        ("[!IMPORTANT]", CalloutKind::Important),
        ("[!WARNING]", CalloutKind::Warning),
        ("[!CAUTION]", CalloutKind::Caution),
    ] {
        if let Some(rest) = upper.strip_prefix(tag)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            return Some(kind);
        }
    }
    None
}

pub fn parse_checklist_marker(line: &str, line_start: usize) -> Option<(bool, Range<usize>)> {
    let clean = line.strip_suffix('\r').unwrap_or(line);
    let indent = clean.len() - clean.trim_start_matches([' ', '\t']).len();
    let after_indent = &clean[indent..];

    let bullet_len = if after_indent.starts_with("- ")
        || after_indent.starts_with("* ")
        || after_indent.starts_with("+ ")
    {
        2usize
    } else {
        let digits = after_indent.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 {
            let rest = &after_indent[digits..];
            if rest.starts_with(". ") || rest.starts_with(") ") {
                digits + 2
            } else {
                return None;
            }
        } else {
            return None;
        }
    };

    let after_bullet = &after_indent[bullet_len..];
    let extra_ws = after_bullet.len() - after_bullet.trim_start_matches(' ').len();
    let marker_start_in_line = indent + bullet_len + extra_ws;
    let marker_slice = clean.get(marker_start_in_line..marker_start_in_line + 3)?;
    let checked = match marker_slice {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let tail = clean.get(marker_start_in_line + 3..).unwrap_or("");
    if !tail.is_empty() && !tail.starts_with([' ', '\t']) {
        return None;
    }
    let abs_start = line_start + marker_start_in_line;
    Some((checked, abs_start..abs_start + 3))
}

fn fence_open(trimmed_line: &str) -> Option<(&'static str, Option<String>)> {
    for marker in ["```", "~~~"] {
        if let Some(after) = trimmed_line.strip_prefix(marker) {
            let lang = after.trim();
            let lang_opt = (!lang.is_empty()).then(|| lang.to_owned());
            return Some((marker, lang_opt));
        }
    }
    None
}

pub fn toggle_checklist_at_offset(markdown: &str, offset: usize) -> Option<(String, Range<usize>)> {
    let (body, _) = split_folio_meta(markdown);
    let target = offset.min(body.len());
    let mut line_start = 0usize;
    let mut in_fence = false;
    let mut fence_marker = "";

    for raw_line in body.split('\n') {
        let line_clean = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line_end = line_start + raw_line.len();
        let trimmed = line_clean.trim_start();
        if !in_fence {
            if let Some((marker, _)) = fence_open(trimmed) {
                in_fence = true;
                fence_marker = marker;
                line_start = line_end + 1;
                continue;
            }
        } else if trimmed.starts_with(fence_marker) {
            in_fence = false;
            fence_marker = "";
            line_start = line_end + 1;
            continue;
        }

        let in_this_line = target >= line_start && target <= line_start + line_clean.len();
        if in_this_line && !in_fence {
            let (checked, range) = parse_checklist_marker(line_clean, line_start)?;
            let replacement = if checked { "[ ]" } else { "[x]" };
            let mut out = String::with_capacity(markdown.len());
            out.push_str(&markdown[..range.start]);
            out.push_str(replacement);
            out.push_str(&markdown[range.end..]);
            return Some((out, range));
        }
        line_start = line_end + 1;
    }

    None
}

struct OpenFence {
    start_row: usize,
    start_byte: usize,
    marker: &'static str,
    lang: Option<String>,
    code_lines: Vec<String>,
}

pub fn extract_fenced_code_blocks(markdown: &str) -> Vec<FencedCodeBlock> {
    let (body, _) = split_folio_meta(markdown);
    let mut out = Vec::new();
    let mut line_start = 0usize;
    let mut open: Option<OpenFence> = None;

    for (row, raw_line) in body.split('\n').enumerate() {
        let line_clean = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line_end = line_start + line_clean.len();
        let trimmed = line_clean.trim_start();

        if let Some(mut cur) = open.take() {
            if trimmed.starts_with(cur.marker) && trimmed[cur.marker.len()..].trim().is_empty() {
                out.push(FencedCodeBlock {
                    raw_range: cur.start_byte..line_end,
                    language: cur.lang,
                    code_text: cur.code_lines.join("\n"),
                    start_line: cur.start_row,
                    end_line: row,
                });
            } else {
                cur.code_lines.push(line_clean.to_owned());
                open = Some(cur);
            }
        } else if let Some((marker, lang)) = fence_open(trimmed) {
            open = Some(OpenFence {
                start_row: row,
                start_byte: line_start,
                marker,
                lang,
                code_lines: Vec::new(),
            });
        }

        line_start = line_end + 1;
    }

    out
}

fn split_table_cells(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return None;
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '|' {
            cells.push(cur.trim().to_owned());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur.trim().to_owned());
    (!cells.is_empty()).then_some(cells)
}

fn parse_delimiter_row(line: &str) -> Option<Vec<TableAlign>> {
    let cells = split_table_cells(line)?;
    let mut aligns = Vec::with_capacity(cells.len());
    for cell in cells {
        let c = cell.trim();
        if c.is_empty() {
            return None;
        }
        let left = c.starts_with(':');
        let right = c.ends_with(':');
        let middle = c
            .trim_start_matches(':')
            .trim_end_matches(':');
        if middle.len() < 3 || !middle.chars().all(|ch| ch == '-') {
            return None;
        }
        aligns.push(match (left, right) {
            (true, true) => TableAlign::Center,
            (true, false) => TableAlign::Left,
            (false, true) => TableAlign::Right,
            (false, false) => TableAlign::None,
        });
    }
    Some(aligns)
}

pub fn extract_markdown_tables(markdown: &str) -> Vec<MarkdownTableBlock> {
    let (body, _) = split_folio_meta(markdown);
    let lines: Vec<&str> = body.split('\n').collect();
    let mut line_starts = Vec::with_capacity(lines.len());
    let mut off = 0usize;
    for raw in &lines {
        line_starts.push(off);
        off += raw.len() + 1;
    }

    let mut out = Vec::new();
    let mut i = 0usize;
    let mut in_fence = false;
    let mut fence_marker = "";

    while i < lines.len() {
        let clean = lines[i].strip_suffix('\r').unwrap_or(lines[i]);
        let trimmed = clean.trim_start();
        if !in_fence {
            if let Some((m, _)) = fence_open(trimmed) {
                in_fence = true;
                fence_marker = m;
                i += 1;
                continue;
            }
        } else if trimmed.starts_with(fence_marker) {
            in_fence = false;
            fence_marker = "";
            i += 1;
            continue;
        }

        if !in_fence
            && i + 1 < lines.len()
            && let Some(headers) = split_table_cells(clean)
            && let Some(alignments) = parse_delimiter_row(lines[i + 1].strip_suffix('\r').unwrap_or(lines[i + 1]))
            && headers.len() == alignments.len()
        {
            let start_line = i;
            let start_byte = line_starts[i];
            let mut end_line = i + 1;
            let mut rows = Vec::new();
            let mut j = i + 2;
            while j < lines.len() {
                let row_clean = lines[j].strip_suffix('\r').unwrap_or(lines[j]);
                if row_clean.trim().is_empty() || fence_open(row_clean.trim_start()).is_some() {
                    break;
                }
                let Some(mut cells) = split_table_cells(row_clean) else {
                    break;
                };
                cells.resize(headers.len(), String::new());
                rows.push(cells);
                end_line = j;
                j += 1;
            }
            let end_clean = lines[end_line].strip_suffix('\r').unwrap_or(lines[end_line]);
            let end_byte = line_starts[end_line] + end_clean.len();
            out.push(MarkdownTableBlock {
                raw_range: start_byte..end_byte,
                headers,
                alignments,
                rows,
                start_line,
                end_line,
            });
            i = j;
            continue;
        }
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::markdown::split_folio_meta;

    #[test]
    fn toggles_checklists_preserving_folio_meta_and_skips_code() {
        let md = "- [ ] Buy milk\n- [x] Send PR\n```md\n- [ ] Not interactive\n```\n\n<!-- folio:meta {\"v\":1} -->\n";
        let (toggled, range) = toggle_checklist_at_offset(md, 4).expect("line 1 checklist");
        assert!(toggled.starts_with("- [x] Buy milk\n- [x] Send PR\n"));
        assert_eq!(range.len(), 3);
        assert_eq!(split_folio_meta(&toggled).1.v, 1);

        let (untoggled, _) = toggle_checklist_at_offset(&toggled, toggled.find("Send PR").unwrap()).unwrap();
        assert!(untoggled.contains("- [ ] Send PR"));

        let inside_code = md.find("Not interactive").unwrap();
        assert!(toggle_checklist_at_offset(md, inside_code).is_none());
    }

    #[test]
    fn parses_callouts_fenced_code_blocks_and_gfm_tables() {
        assert_eq!(parse_callout_header("> [!NOTE]"), Some(CalloutKind::Note));
        assert_eq!(parse_callout_header("> [!WARNING] Heads up"), Some(CalloutKind::Warning));
        assert_eq!(parse_callout_header("> normal quote"), None);

        let md = "\
# Spec
```rust
fn main() {
    println!(\"hi\");
}
```

| Feature | Status | Score |
| :--- | :---: | ---: |
| Trash | Done | 100 |
| Tables | WIP | 80 |
";

        let codes = extract_fenced_code_blocks(md);
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].language.as_deref(), Some("rust"));
        assert_eq!(codes[0].code_text, "fn main() {\n    println!(\"hi\");\n}");
        assert_eq!((codes[0].start_line, codes[0].end_line), (1, 5));

        let tables = extract_markdown_tables(md);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].headers, vec!["Feature", "Status", "Score"]);
        assert_eq!(
            tables[0].alignments,
            vec![TableAlign::Left, TableAlign::Center, TableAlign::Right]
        );
        assert_eq!(tables[0].rows.len(), 2);
        assert_eq!(tables[0].rows[0], vec!["Trash", "Done", "100"]);
        assert_eq!(tables[0].rows[1], vec!["Tables", "WIP", "80"]);
    }
}
