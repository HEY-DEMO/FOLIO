use std::collections::HashMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::highlight::{LineHighlight, TokenKind, highlight_document};

const FOLIO_META_PREFIX: &str = "<!-- folio:meta ";
const FOLIO_META_SUFFIX: &str = " -->";

fn is_false(b: &bool) -> bool {
    !*b
}

fn default_x() -> u8 {
    50
}

fn is_default_x(x: &u8) -> bool {
    *x == 50
}

fn default_wrap() -> String {
    "break".to_owned()
}

fn is_default_wrap(w: &str) -> bool {
    w == "break"
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MetaStyleSpan {
    pub s: usize,
    pub e: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ff: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fs: Option<f32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub b: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub i: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub u: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
}

impl MetaStyleSpan {
    fn from_style(s: usize, e: usize, st: &InlineStyle) -> Self {
        Self {
            s,
            e,
            ff: st.font_family.clone(),
            fs: st.font_size,
            b: st.bold,
            i: st.italic,
            u: st.underline,
            c: st.color.clone(),
            bg: st.background_color.clone(),
        }
    }

    fn style(&self) -> InlineStyle {
        InlineStyle {
            font_family: self.ff.clone(),
            font_size: self.fs,
            bold: self.b,
            italic: self.i,
            underline: self.u,
            color: self.c.clone(),
            background_color: self.bg.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaImageLayout {
    pub src: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occ: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<u32>,
    #[serde(default = "default_x", skip_serializing_if = "is_default_x")]
    pub x: u8,
    #[serde(default = "default_wrap", skip_serializing_if = "is_default_wrap")]
    pub wrap: String,
}

impl MetaImageLayout {
    fn is_default(&self) -> bool {
        self.w.is_none() && self.h.is_none() && self.x == 50 && self.wrap == "break"
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FolioMeta {
    pub v: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<MetaStyleSpan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<MetaImageLayout>,
}

impl Default for FolioMeta {
    fn default() -> Self {
        Self {
            v: 1,
            styles: Vec::new(),
            images: Vec::new(),
        }
    }
}

/// Splits a `.md` document into its clean Markdown body and optional `<!-- folio:meta ... -->` footer.
pub fn split_folio_meta(raw: &str) -> (&str, FolioMeta) {
    let trimmed_end = raw.trim_end_matches([' ', '\t', '\r', '\n']);
    if let Some(after_prefix_start) = trimmed_end.rfind(FOLIO_META_PREFIX)
        && (after_prefix_start == 0 || trimmed_end.as_bytes()[after_prefix_start - 1] == b'\n')
        && trimmed_end.ends_with(FOLIO_META_SUFFIX)
    {
        let json_str = &trimmed_end
            [after_prefix_start + FOLIO_META_PREFIX.len()..trimmed_end.len() - FOLIO_META_SUFFIX.len()];
        if let Ok(meta) = serde_json::from_str::<FolioMeta>(json_str) {
            let mut body_end = after_prefix_start;
            if body_end >= 2 && &raw[body_end - 2..body_end] == "\n\n" {
                body_end -= 2;
            } else if body_end >= 1 && raw.as_bytes()[body_end - 1] == b'\n' {
                body_end -= 1;
            }
            return (&raw[..body_end], meta);
        }
    }
    (raw, FolioMeta::default())
}

fn normalize_meta(body: &str, mut meta: FolioMeta) -> FolioMeta {
    let len = body.len();
    let mut styles: Vec<MetaStyleSpan> = meta
        .styles
        .into_iter()
        .filter_map(|mut sp| {
            sp.s = clamp_char_boundary(body, sp.s.min(len));
            sp.e = clamp_char_boundary(body, sp.e.min(len));
            (sp.s < sp.e && !sp.style().is_empty()).then_some(sp)
        })
        .collect();
    styles.sort_by_key(|sp| (sp.s, sp.e));

    let mut merged: Vec<MetaStyleSpan> = Vec::with_capacity(styles.len());
    for sp in styles {
        if let Some(last) = merged.last_mut()
            && last.e >= sp.s
            && last.style() == sp.style()
        {
            last.e = last.e.max(sp.e);
            continue;
        }
        merged.push(sp);
    }

    meta.v = 1;
    meta.styles = merged;
    meta.images.retain(|im| !im.is_default());
    meta
}

/// Serializes clean Markdown `body` + normalized `FolioMeta` footer (omitted when empty).
pub fn compose_with_meta(body: &str, meta: &FolioMeta) -> String {
    let norm = normalize_meta(body, meta.clone());
    if norm.styles.is_empty() && norm.images.is_empty() {
        return body.to_owned();
    }
    let json = serde_json::to_string(&norm).unwrap_or_else(|_| "{\"v\":1}".to_owned());
    if body.is_empty() {
        format!("{FOLIO_META_PREFIX}{json}{FOLIO_META_SUFFIX}")
    } else {
        format!("{body}\n\n{FOLIO_META_PREFIX}{json}{FOLIO_META_SUFFIX}")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageAlign {
    Left,
    #[default]
    Center,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageWrap {
    /// Text breaks above and below the image.
    #[default]
    Break,
    /// Text wraps on the remaining side(s) beside the image.
    Square,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InlineStyle {
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: Option<String>,
    pub background_color: Option<String>,
}

impl InlineStyle {
    pub fn is_empty(&self) -> bool {
        self.font_family.is_none()
            && self.font_size.is_none()
            && !self.bold
            && !self.italic
            && !self.underline
            && self.color.is_none()
            && self.background_color.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InlineStylePatch {
    pub font_family: Option<Option<String>>,
    pub font_size: Option<Option<f32>>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub color: Option<Option<String>>,
    pub background_color: Option<Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StyledRun {
    pub raw_range: Range<usize>,
    /// Raw range including surrounding inline markup tags (`<span ...>...</span>` or `==...==`).
    pub outer_raw_range: Range<usize>,
    pub visible_text: String,
    pub kind: TokenKind,
    pub style: InlineStyle,
    pub is_heading: bool,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RichTextLine {
    pub raw_line_index: usize,
    pub raw_range: Range<usize>,
    pub raw_text: String,
    pub runs: Vec<StyledRun>,
    pub is_heading: bool,
    pub heading_level: u8,
    pub is_blockquote: bool,
    pub is_code_block: bool,
    pub checklist_checked: Option<bool>,
    pub checklist_marker_range: Option<Range<usize>>,
    pub callout_kind: Option<super::blocks::CalloutKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DocBlock {
    Text {
        raw_range: Range<usize>,
        lines: Vec<RichTextLine>,
    },
    Image {
        raw_range: Range<usize>,
        src: String,
        alt: String,
        width: Option<u32>,
        height: Option<u32>,
        align: ImageAlign,
        /// Horizontal image position as a percentage of free space (0 = Left, 100 = Right).
        x_percent: u8,
        wrap: ImageWrap,
    },
}

fn parse_inline_css_style(css: &str) -> InlineStyle {
    let mut style = InlineStyle::default();
    for decl in css.split(';') {
        let Some((key, val)) = decl.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let val = val.trim().trim_matches(['"', '\'']);
        if val.is_empty() {
            continue;
        }
        match key.as_str() {
            "font-family" => style.font_family = Some(val.to_owned()),
            "font-size" => {
                let num = val.strip_suffix("px").unwrap_or(val).trim();
                if let Ok(px) = num.parse::<f32>()
                    && px > 0.0
                {
                    style.font_size = Some(px);
                }
            }
            "font-weight" => {
                let lower = val.to_ascii_lowercase();
                style.bold = lower == "bold"
                    || lower == "bolder"
                    || lower.parse::<u32>().is_ok_and(|w| w >= 600);
            }
            "font-style" => {
                let lower = val.to_ascii_lowercase();
                style.italic = lower == "italic" || lower == "oblique";
            }
            "text-decoration" | "text-decoration-line" => {
                style.underline = val
                    .split_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("underline"));
            }
            "color" => style.color = Some(val.to_owned()),
            "background-color" | "background" => style.background_color = Some(val.to_owned()),
            _ => {}
        }
    }
    style
}

fn extract_html_attr(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let lower = tag.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel_idx) = lower[search_from..].find(name) {
        let idx = search_from + rel_idx;
        let before_ok = idx == 0 || bytes[idx - 1].is_ascii_whitespace();
        let after_name = idx + name.len();
        if before_ok {
            let rest = tag[after_name..].trim_start();
            if let Some(after_eq) = rest.strip_prefix('=') {
                let after_eq = after_eq.trim_start();
                if let Some(quote) = after_eq.chars().next().filter(|&c| c == '"' || c == '\'') {
                    let inner = &after_eq[1..];
                    if let Some(end_q) = inner.find(quote) {
                        return Some(inner[..end_q].to_owned());
                    }
                } else {
                    let val: String = after_eq
                        .chars()
                        .take_while(|c| !c.is_ascii_whitespace() && *c != '>' && *c != '/')
                        .collect();
                    if !val.is_empty() {
                        return Some(val);
                    }
                }
            }
        }
        search_from = after_name;
    }
    None
}

struct ParsedImage {
    src: String,
    alt: String,
    width: Option<u32>,
    height: Option<u32>,
    align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
}

fn parse_image_line(line: &str) -> Option<ParsedImage> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("![")
        && let Some((alt, after_alt)) = rest.split_once("](")
        && let Some(src) = after_alt.strip_suffix(')')
    {
        let src = src.trim();
        if !src.is_empty() && !src.contains(')') {
            return Some(ParsedImage {
                src: src.to_owned(),
                alt: alt.to_owned(),
                width: None,
                height: None,
                align: ImageAlign::Center,
                x_percent: 50,
                wrap: ImageWrap::Break,
            });
        }
    }

    if (trimmed.starts_with("<img ") || trimmed.starts_with("<img\t")) && trimmed.ends_with('>') {
        let src = extract_html_attr(trimmed, "src")?;
        if src.trim().is_empty() {
            return None;
        }
        let alt = extract_html_attr(trimmed, "alt").unwrap_or_default();
        let width = extract_html_attr(trimmed, "width")
            .and_then(|w| w.trim_end_matches("px").trim().parse::<u32>().ok());
        let height = extract_html_attr(trimmed, "height")
            .and_then(|h| h.trim_end_matches("px").trim().parse::<u32>().ok());
        let align = match extract_html_attr(trimmed, "data-align")
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("left") => ImageAlign::Left,
            Some("full") => ImageAlign::Full,
            _ => ImageAlign::Center,
        };
        let x_percent = extract_html_attr(trimmed, "data-x")
            .and_then(|x| {
                let clean = x.trim().trim_end_matches('%').trim();
                clean.parse::<f32>().ok()
            })
            .map(|x| x.clamp(0.0, 100.0).round() as u8)
            .unwrap_or(if align == ImageAlign::Left { 0 } else { 50 });
        let wrap = match extract_html_attr(trimmed, "data-wrap")
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("square") => ImageWrap::Square,
            _ => ImageWrap::Break,
        };
        return Some(ParsedImage {
            src,
            alt,
            width,
            height,
            align,
            x_percent,
            wrap,
        });
    }

    None
}

fn token_kind_at(hl: Option<&LineHighlight>, byte_in_line: usize) -> TokenKind {
    let Some(hl) = hl else {
        return TokenKind::Plain;
    };
    for seg in &hl.segments {
        if seg.range.contains(&byte_in_line) {
            return seg.kind;
        }
    }
    TokenKind::Plain
}

fn push_styled_slice(
    runs: &mut Vec<StyledRun>,
    line_start: usize,
    line_text: &str,
    rel_range: Range<usize>,
    outer_rel_range: Range<usize>,
    style: InlineStyle,
    hl: Option<&LineHighlight>,
) {
    if rel_range.is_empty() {
        return;
    }
    let is_heading = hl.is_some_and(|h| h.is_heading);
    let kind = token_kind_at(hl, rel_range.start);
    let bold = is_heading
        || matches!(kind, TokenKind::Strong | TokenKind::Heading)
        || style.bold;
    let italic = kind == TokenKind::Emphasis || style.italic;
    runs.push(StyledRun {
        raw_range: (line_start + rel_range.start)..(line_start + rel_range.end),
        outer_raw_range: (line_start + outer_rel_range.start)
            ..(line_start + outer_rel_range.end),
        visible_text: line_text[rel_range].to_owned(),
        kind,
        style,
        is_heading,
        bold,
        italic,
    });
}

fn parse_line_runs(
    line_start: usize,
    line_text: &str,
    hl: Option<&LineHighlight>,
    meta_styles: &[MetaStyleSpan],
) -> Vec<StyledRun> {
    if hl.is_some_and(|h| h.is_code_block) {
        return if line_text.is_empty() {
            Vec::new()
        } else {
            let raw_range = line_start..(line_start + line_text.len());
            vec![StyledRun {
                raw_range: raw_range.clone(),
                outer_raw_range: raw_range,
                visible_text: line_text.to_owned(),
                kind: TokenKind::CodeBlock,
                style: InlineStyle::default(),
                is_heading: false,
                bold: false,
                italic: false,
            }]
        };
    }

    if !line_text.contains("<span") && !line_text.contains("==") {
        let line_end = line_start + line_text.len();
        let overlapping: Vec<&MetaStyleSpan> = meta_styles
            .iter()
            .filter(|sp| sp.s < line_end && sp.e > line_start)
            .collect();
        if !overlapping.is_empty() {
            let mut cuts = vec![line_start, line_end];
            for sp in &overlapping {
                cuts.push(sp.s.clamp(line_start, line_end));
                cuts.push(sp.e.clamp(line_start, line_end));
            }
            cuts.sort_unstable();
            cuts.dedup();
            let mut runs = Vec::new();
            for w in cuts.windows(2) {
                let (a, b) = (w[0], w[1]);
                if a >= b {
                    continue;
                }
                let style = overlapping
                    .iter()
                    .rfind(|sp| sp.s <= a && sp.e >= b)
                    .map(|sp| sp.style())
                    .unwrap_or_default();
                let rel = (a - line_start)..(b - line_start);
                push_styled_slice(&mut runs, line_start, line_text, rel.clone(), rel, style, hl);
            }
            return runs;
        }
    }

    let mut runs = Vec::new();
    let mut pos = 0usize;
    let mut plain_start = 0usize;

    while pos < line_text.len() {
        let rest = &line_text[pos..];

        if rest.starts_with("<span")
            && rest.as_bytes().get(5).is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
            && let Some(open_end_rel) = rest.find('>')
            && let Some(close_rel) = rest[open_end_rel + 1..].find("</span>")
        {
            push_styled_slice(
                &mut runs,
                line_start,
                line_text,
                plain_start..pos,
                plain_start..pos,
                InlineStyle::default(),
                hl,
            );

            let open_tag = &rest[..=open_end_rel];
            let style = extract_html_attr(open_tag, "style")
                .map(|css| parse_inline_css_style(&css))
                .unwrap_or_default();
            let inner_start = pos + open_end_rel + 1;
            let inner_end = inner_start + close_rel;
            let outer_end = inner_end + "</span>".len();
            push_styled_slice(
                &mut runs,
                line_start,
                line_text,
                inner_start..inner_end,
                pos..outer_end,
                style,
                hl,
            );

            pos = outer_end;
            plain_start = pos;
            continue;
        }

        if let Some(after_open) = rest.strip_prefix("==")
            && let Some(close_rel) = after_open.find("==")
            && close_rel > 0
        {
            push_styled_slice(
                &mut runs,
                line_start,
                line_text,
                plain_start..pos,
                plain_start..pos,
                InlineStyle::default(),
                hl,
            );

            let inner_start = pos + 2;
            let inner_end = inner_start + close_rel;
            let outer_end = inner_end + 2;
            let style = InlineStyle {
                background_color: Some("#fef08a".to_owned()),
                ..InlineStyle::default()
            };
            push_styled_slice(
                &mut runs,
                line_start,
                line_text,
                inner_start..inner_end,
                pos..outer_end,
                style,
                hl,
            );

            pos = outer_end;
            plain_start = pos;
            continue;
        }

        if let Some(ch) = rest.chars().next() {
            pos += ch.len_utf8();
        } else {
            break;
        }
    }

    push_styled_slice(
        &mut runs,
        line_start,
        line_text,
        plain_start..line_text.len(),
        plain_start..line_text.len(),
        InlineStyle::default(),
        hl,
    );

    runs
}

fn flush_text_lines(blocks: &mut Vec<DocBlock>, pending: &mut Vec<RichTextLine>) {
    // Strip at most the single automatic Markdown blank separator before an image block
    // when preceded by non-empty content, preserving user-entered newlines.
    if pending.iter().any(|l| !l.raw_text.trim().is_empty())
        && pending.last().is_some_and(|l| l.raw_text.trim().is_empty())
    {
        pending.pop();
    }
    if pending.is_empty() {
        return;
    }
    let start = pending.first().unwrap().raw_range.start;
    let end = pending.last().unwrap().raw_range.end;
    blocks.push(DocBlock::Text {
        raw_range: start..end,
        lines: std::mem::take(pending),
    });
}

pub fn parse_rich_blocks(markdown: &str) -> Vec<DocBlock> {
    let (body, meta) = split_folio_meta(markdown);
    let highlights = highlight_document(body);
    let mut blocks = Vec::new();
    let mut pending: Vec<RichTextLine> = Vec::new();
    let mut after_image_separator = false;
    let mut img_occ_counts: HashMap<String, usize> = HashMap::new();
    let mut active_callout: Option<super::blocks::CalloutKind> = None;

    let mut line_start = 0usize;
    let raw_lines: Vec<&str> = if body.is_empty() {
        vec![""]
    } else {
        body.split('\n').collect()
    };

    for (row, raw_line) in raw_lines.into_iter().enumerate() {
        let line_clean = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line_end = line_start + line_clean.len();
        let hl = highlights.line(row);
        let is_code_block = hl.is_some_and(|h| h.is_code_block);
        let is_blockquote = hl.is_some_and(|h| h.is_blockquote);
        let is_heading = hl.is_some_and(|h| h.is_heading);
        let heading_level = if is_heading {
            line_clean
                .trim_start()
                .bytes()
                .take_while(|&b| b == b'#')
                .count()
                .min(6) as u8
        } else {
            0
        };

        if !is_code_block
            && let Some(mut img) = parse_image_line(line_clean)
        {
            flush_text_lines(&mut blocks, &mut pending);
            let trimmed_line = line_clean.trim();
            let occ = {
                let c = img_occ_counts.entry(img.src.clone()).or_insert(0);
                let cur = *c;
                *c += 1;
                cur
            };
            if trimmed_line.starts_with("![")
                && let Some(meta_img) = meta
                    .images
                    .iter()
                    .find(|m| m.src == img.src && m.occ == Some(occ))
                    .or_else(|| meta.images.iter().find(|m| m.src == img.src && m.occ.is_none()))
            {
                img.width = meta_img.w;
                img.height = meta_img.h;
                img.x_percent = meta_img.x.min(100);
                img.wrap = if meta_img.wrap == "square" {
                    ImageWrap::Square
                } else {
                    ImageWrap::Break
                };
            }
            blocks.push(DocBlock::Image {
                raw_range: line_start..line_end,
                src: img.src,
                alt: img.alt,
                width: img.width,
                height: img.height,
                align: img.align,
                x_percent: img.x_percent,
                wrap: img.wrap,
            });
            after_image_separator = true;
            line_start += raw_line.len() + 1;
            continue;
        }

        if after_image_separator && line_clean.trim().is_empty() {
            after_image_separator = false;
            line_start += raw_line.len() + 1;
            continue;
        }
        after_image_separator = false;

        let (checklist_checked, checklist_marker_range) = if !is_code_block {
            match super::blocks::parse_checklist_marker(line_clean, line_start) {
                Some((checked, range)) => (Some(checked), Some(range)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        if !is_code_block && is_blockquote {
            if let Some(kind) = super::blocks::parse_callout_header(line_clean) {
                active_callout = Some(kind);
            }
        } else {
            active_callout = None;
        }
        let callout_kind = active_callout;

        let runs = parse_line_runs(line_start, line_clean, hl, &meta.styles);
        pending.push(RichTextLine {
            raw_line_index: row,
            raw_range: line_start..line_end,
            raw_text: line_clean.to_owned(),
            runs,
            is_heading,
            heading_level,
            is_blockquote,
            is_code_block,
            checklist_checked,
            checklist_marker_range,
            callout_kind,
        });

        line_start += raw_line.len() + 1;
    }

    if !pending.is_empty() {
        let start = pending.first().unwrap().raw_range.start;
        let end = pending.last().unwrap().raw_range.end;
        blocks.push(DocBlock::Text {
            raw_range: start..end,
            lines: pending,
        });
    }

    blocks
}

fn merge_style(base: &InlineStyle, patch: &InlineStylePatch) -> InlineStyle {
    InlineStyle {
        font_family: match &patch.font_family {
            Some(v) => v.clone(),
            None => base.font_family.clone(),
        },
        font_size: match patch.font_size {
            Some(v) => v,
            None => base.font_size,
        },
        bold: patch.bold.unwrap_or(base.bold),
        italic: patch.italic.unwrap_or(base.italic),
        underline: patch.underline.unwrap_or(base.underline),
        color: match &patch.color {
            Some(v) => v.clone(),
            None => base.color.clone(),
        },
        background_color: match &patch.background_color {
            Some(v) => v.clone(),
            None => base.background_color.clone(),
        },
    }
}

struct FoundSpan {
    outer: Range<usize>,
    inner: Range<usize>,
    style: InlineStyle,
}

fn find_inline_spans(raw: &str) -> Vec<FoundSpan> {
    let mut spans = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let rest = &raw[pos..];
        if rest.starts_with("<span")
            && rest
                .as_bytes()
                .get(5)
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
            && let Some(open_end_rel) = rest.find('>')
            && let Some(close_rel) = rest[open_end_rel + 1..].find("</span>")
        {
            let open_tag = &rest[..=open_end_rel];
            let style = extract_html_attr(open_tag, "style")
                .map(|css| parse_inline_css_style(&css))
                .unwrap_or_default();
            let inner_start = pos + open_end_rel + 1;
            let inner_end = inner_start + close_rel;
            let outer_end = inner_end + "</span>".len();
            spans.push(FoundSpan {
                outer: pos..outer_end,
                inner: inner_start..inner_end,
                style,
            });
            pos = outer_end;
            continue;
        }
        if let Some(after_open) = rest.strip_prefix("==")
            && let Some(close_rel) = after_open.find("==")
            && close_rel > 0
        {
            let inner_start = pos + 2;
            let inner_end = inner_start + close_rel;
            let outer_end = inner_end + 2;
            spans.push(FoundSpan {
                outer: pos..outer_end,
                inner: inner_start..inner_end,
                style: InlineStyle {
                    background_color: Some("#fef08a".to_owned()),
                    ..InlineStyle::default()
                },
            });
            pos = outer_end;
            continue;
        }
        if let Some(ch) = rest.chars().next() {
            pos += ch.len_utf8();
        } else {
            break;
        }
    }
    spans
}

fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// The active style applied to newly typed text when the cursor has no selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActiveTypingStyle {
    pub style: InlineStyle,
    /// Preserves a user-chosen toolbar override across unstyled clicks, focus changes, and newlines.
    pub explicit_override: bool,
}

impl ActiveTypingStyle {
    /// Reads the style of the span active at `offset` (from `folio:meta` or legacy inline tags).
    pub fn at_offset(raw: &str, offset: usize) -> Self {
        let (body, meta) = split_folio_meta(raw);
        let pos = clamp_char_boundary(body, offset.min(body.len()));
        if let Some(sp) = meta.styles.iter().rfind(|sp| {
            if pos > 0 {
                sp.s < pos && pos <= sp.e
            } else {
                sp.s == 0 && sp.e > 0
            }
        }) {
            return Self {
                style: sp.style(),
                explicit_override: false,
            };
        }
        for sp in find_inline_spans(body) {
            if offset >= sp.inner.start && offset <= sp.inner.end {
                return Self {
                    style: sp.style,
                    explicit_override: false,
                };
            }
        }
        Self::default()
    }

    /// Reads the style overlapping a non-empty `range`, or falls back to `at_offset`.
    pub fn at_selection(raw: &str, range: Range<usize>) -> Self {
        if range.is_empty() {
            return Self::at_offset(raw, range.start);
        }
        let (body, meta) = split_folio_meta(raw);
        let s = clamp_char_boundary(body, range.start.min(body.len()));
        let e = clamp_char_boundary(body, range.end.min(body.len())).max(s);
        if let Some(sp) = meta.styles.iter().rfind(|sp| sp.s < e && sp.e > s) {
            return Self {
                style: sp.style(),
                explicit_override: false,
            };
        }
        for sp in find_inline_spans(body) {
            if sp.inner.start < e && sp.inner.end > s {
                return Self {
                    style: sp.style,
                    explicit_override: false,
                };
            }
        }
        Self::default()
    }

    pub fn apply_patch(&mut self, patch: &InlineStylePatch) {
        self.style = merge_style(&self.style, patch);
        self.explicit_override = true;
    }

    pub fn clear(&mut self) {
        self.style = InlineStyle::default();
        self.explicit_override = true;
    }

    /// Updates cursor style after clicking or moving while preserving pending toolbar selections
    /// on unstyled text and empty lines.
    pub fn sync_on_cursor_move(&mut self, raw: &str, offset: usize) {
        let at = Self::at_offset(raw, offset);
        if !at.style.is_empty() {
            self.style = at.style;
            self.explicit_override = false;
        } else if !self.explicit_override {
            self.style = InlineStyle::default();
        }
    }

    /// True when inserting text at `offset` should go through `apply_text_edit_preserving_meta` /
    /// `insert_styled_text`.
    pub fn should_insert_styled(&self, raw: &str, offset: usize) -> bool {
        !self.style.is_empty() || !Self::at_offset(raw, offset).style.is_empty()
    }
}

fn hidden_inline_ranges(raw: &str) -> Vec<(usize, usize)> {
    let mut hidden = Vec::new();
    for sp in find_inline_spans(raw) {
        hidden.push((sp.outer.start, sp.inner.start));
        hidden.push((sp.inner.end, sp.outer.end));
    }
    hidden
}

/// Byte `(start, end)` spans of every visible character in `raw`'s Markdown body,
/// skipping legacy inline tags and excluding the `<!-- folio:meta ... -->` footer.
pub fn visible_char_spans(raw: &str) -> Vec<(usize, usize)> {
    let (body, _) = split_folio_meta(raw);
    let hidden = hidden_inline_ranges(body);
    let mut spans = Vec::new();
    let mut i = 0usize;
    let mut hi = 0usize;
    while i < body.len() {
        while hi < hidden.len() && hidden[hi].1 <= i {
            hi += 1;
        }
        if hi < hidden.len() && hidden[hi].0 <= i && i < hidden[hi].1 {
            i = hidden[hi].1;
            continue;
        }
        let Some(ch) = body[i..].chars().next() else {
            break;
        };
        let end = i + ch.len_utf8();
        spans.push((i, end));
        i = end;
    }
    spans
}

/// Maps `old_range` in `old` to the matching visible character byte range in `new`.
pub fn visible_byte_range_after_edit(
    old: &str,
    old_range: Range<usize>,
    new: &str,
) -> Range<usize> {
    let old_start = clamp_char_boundary(old, old_range.start);
    let old_end = clamp_char_boundary(old, old_range.end.max(old_start));
    let old_visible = visible_char_spans(old);
    let vis_start = old_visible
        .iter()
        .filter(|(_, end)| *end <= old_start)
        .count();
    let vis_end = vis_start
        + old_visible
            .iter()
            .filter(|(start, end)| *start >= old_start && *end <= old_end)
            .count();
    let new_visible = visible_char_spans(new);
    let start_b = if vis_start < new_visible.len() {
        new_visible[vis_start].0
    } else {
        new.len()
    };
    let end_b = if vis_end == 0 {
        start_b
    } else if vis_end <= new_visible.len() {
        new_visible[vis_end - 1].1
    } else {
        new.len()
    };
    start_b..end_b.max(start_b)
}

/// Snaps `offset` out of hidden `<span ...>`, `</span>`, or `==` syntax onto an adjacent visible boundary.
pub fn live_snap_offset(raw: &str, offset: usize) -> usize {
    let clamped = clamp_char_boundary(raw, offset);
    for sp in find_inline_spans(raw) {
        if clamped > sp.outer.start && clamped < sp.inner.start {
            return sp.inner.start;
        }
        if clamped > sp.inner.end && clamped < sp.outer.end {
            return sp.inner.end;
        }
    }
    clamped
}

fn live_pos_index(spans: &[(usize, usize)], raw: &str, offset: usize) -> usize {
    let snapped = live_snap_offset(raw, offset);
    spans.partition_point(|&(_, end)| end <= snapped)
}

fn live_offset_for_index(spans: &[(usize, usize)], raw_len: usize, idx: usize) -> usize {
    if spans.is_empty() || idx == 0 {
        spans.first().map_or(0, |s| s.0)
    } else if idx >= spans.len() {
        spans.last().map_or(raw_len, |s| s.1)
    } else {
        spans[idx - 1].1
    }
}

/// Moves `offset` left by one visible character, skipping hidden inline markup tags.
pub fn live_move_left(raw: &str, offset: usize) -> usize {
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, offset);
    if idx == 0 {
        0
    } else {
        let next_idx = idx - 1;
        if next_idx == 0 {
            spans[0].0.min(live_snap_offset(raw, offset))
        } else {
            live_offset_for_index(&spans, raw.len(), next_idx)
        }
    }
}

/// Moves `offset` right by one visible character, skipping hidden inline markup tags.
pub fn live_move_right(raw: &str, offset: usize) -> usize {
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, offset);
    let next_idx = (idx + 1).min(spans.len());
    live_offset_for_index(&spans, raw.len(), next_idx)
}

/// Moves `offset` left by one word across visible characters, skipping hidden inline markup tags.
pub fn live_move_word_left(raw: &str, offset: usize) -> usize {
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, offset);
    if idx == 0 {
        return 0;
    }
    let chars: Vec<char> = spans[..idx]
        .iter()
        .filter_map(|&(s, _)| raw[s..].chars().next())
        .collect();
    let target_idx = crate::core::buffer::prev_word_char_index(chars.into_iter());
    if target_idx == 0 {
        spans[0].0.min(live_snap_offset(raw, offset))
    } else {
        live_offset_for_index(&spans, raw.len(), target_idx)
    }
}

/// Moves `offset` right by one word across visible characters, skipping hidden inline markup tags.
pub fn live_move_word_right(raw: &str, offset: usize) -> usize {
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, offset);
    if idx >= spans.len() {
        return live_offset_for_index(&spans, raw.len(), spans.len());
    }
    let chars: Vec<char> = spans[idx..]
        .iter()
        .filter_map(|&(s, _)| raw[s..].chars().next())
        .collect();
    let rel = crate::core::buffer::next_word_char_index(chars.into_iter());
    let next_idx = (idx + rel).min(spans.len());
    live_offset_for_index(&spans, raw.len(), next_idx)
}

/// Moves `offset` to the first visible boundary on its line.
pub fn live_line_home(raw: &str, offset: usize) -> usize {
    let snapped = live_snap_offset(raw, offset);
    let line_start = raw[..snapped].rfind('\n').map_or(0, |i| i + 1);
    let line_end = raw[snapped..].find('\n').map_or(raw.len(), |i| snapped + i);
    let spans = visible_char_spans(raw);
    spans
        .iter()
        .find(|&&(s, e)| s >= line_start && e <= line_end)
        .map_or(line_start, |&(s, _)| s)
}

/// Moves `offset` to the last visible boundary on its line.
pub fn live_line_end(raw: &str, offset: usize) -> usize {
    let snapped = live_snap_offset(raw, offset);
    let line_start = raw[..snapped].rfind('\n').map_or(0, |i| i + 1);
    let line_end = raw[snapped..].find('\n').map_or(raw.len(), |i| snapped + i);
    let spans = visible_char_spans(raw);
    spans
        .iter()
        .rfind(|&&(s, e)| s >= line_start && e <= line_end)
        .map_or(line_end, |&(_, e)| e)
}

fn strip_empty_inline_wrappers(raw: &str, mut cursor: usize) -> (String, usize) {
    let mut out = raw.to_owned();
    loop {
        let empty = find_inline_spans(&out)
            .into_iter()
            .find(|sp| sp.inner.start == sp.inner.end);
        let Some(sp) = empty else {
            break;
        };
        let len = sp.outer.end - sp.outer.start;
        out.replace_range(sp.outer.clone(), "");
        if cursor >= sp.outer.end {
            cursor -= len;
        } else if cursor > sp.outer.start {
            cursor = sp.outer.start;
        }
    }
    let clamped = cursor.min(out.len());
    (out, clamped)
}

fn delete_raw_and_clean(raw: &str, range: Range<usize>) -> (String, usize) {
    let start = clamp_char_boundary(raw, range.start);
    let end = clamp_char_boundary(raw, range.end.max(start));
    if start == end {
        return (raw.to_owned(), start);
    }
    let mut out = String::with_capacity(raw.len() - (end - start));
    out.push_str(&raw[..start]);
    out.push_str(&raw[end..]);
    strip_empty_inline_wrappers(&out, start)
}

fn live_delete_raw_range(raw: &str, range: Range<usize>) -> (String, usize) {
    let (body, meta) = split_folio_meta(raw);
    if !meta.styles.is_empty() || !meta.images.is_empty() || !body.contains("<span") {
        let s = clamp_char_boundary(body, range.start.min(body.len()));
        let e = clamp_char_boundary(body, range.end.min(body.len())).max(s);
        return apply_text_edit_preserving_meta(raw, s..e, "", None);
    }
    delete_raw_and_clean(raw, range)
}

/// Deletes either the selected range or one visible character before the cursor in Live View,
/// updating `folio:meta` offsets cleanly (and cleaning legacy empty wrapper tags).
pub fn live_backspace(raw: &str, selection: Range<usize>) -> (String, usize) {
    if selection.start != selection.end {
        return live_delete_raw_range(raw, selection);
    }
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, selection.start);
    if idx == 0 {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let (del_s, del_e) = spans[idx - 1];
    live_delete_raw_range(raw, del_s..del_e)
}

/// Deletes either the selected range or one visible character after the cursor in Live View,
/// updating `folio:meta` offsets cleanly (and cleaning legacy empty wrapper tags).
pub fn live_delete(raw: &str, selection: Range<usize>) -> (String, usize) {
    if selection.start != selection.end {
        return live_delete_raw_range(raw, selection);
    }
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, selection.start);
    if idx >= spans.len() {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let (del_s, del_e) = spans[idx];
    live_delete_raw_range(raw, del_s..del_e)
}

/// Deletes either the selected range or the word before the cursor in Live View.
pub fn live_delete_word_left(raw: &str, selection: Range<usize>) -> (String, usize) {
    if selection.start != selection.end {
        return live_delete_raw_range(raw, selection);
    }
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, selection.start);
    if idx == 0 {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let chars: Vec<char> = spans[..idx]
        .iter()
        .filter_map(|&(s, _)| raw[s..].chars().next())
        .collect();
    let target_idx = crate::core::buffer::prev_word_char_index(chars.into_iter());
    if target_idx >= idx {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let del_s = spans[target_idx].0;
    let del_e = spans[idx - 1].1;
    live_delete_raw_range(raw, del_s..del_e)
}

/// Deletes either the selected range or the word after the cursor in Live View.
pub fn live_delete_word_right(raw: &str, selection: Range<usize>) -> (String, usize) {
    if selection.start != selection.end {
        return live_delete_raw_range(raw, selection);
    }
    let spans = visible_char_spans(raw);
    let idx = live_pos_index(&spans, raw, selection.start);
    if idx >= spans.len() {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let chars: Vec<char> = spans[idx..]
        .iter()
        .filter_map(|&(s, _)| raw[s..].chars().next())
        .collect();
    let rel = crate::core::buffer::next_word_char_index(chars.into_iter());
    let target_idx = (idx + rel).min(spans.len());
    if target_idx <= idx {
        return (raw.to_owned(), live_snap_offset(raw, selection.start));
    }
    let del_s = spans[idx].0;
    let del_e = spans[target_idx - 1].1;
    live_delete_raw_range(raw, del_s..del_e)
}

fn shift_styles_for_edit(
    styles: Vec<MetaStyleSpan>,
    edit_range: Range<usize>,
    inserted_len: usize,
    explicit_style: Option<&InlineStyle>,
) -> Vec<MetaStyleSpan> {
    let start = edit_range.start;
    let end = edit_range.end.max(start);
    let deleted = end - start;
    let delta = inserted_len as isize - deleted as isize;
    let mut out = Vec::with_capacity(styles.len() + 2);

    for sp in styles {
        if sp.e <= start {
            out.push(sp);
            continue;
        }
        if sp.s >= end {
            let ns = (sp.s as isize + delta).max(0) as usize;
            let ne = (sp.e as isize + delta).max(0) as usize;
            if ns < ne {
                let mut cloned = sp;
                cloned.s = ns;
                cloned.e = ne;
                out.push(cloned);
            }
            continue;
        }

        if explicit_style.is_some() {
            if sp.s < start {
                let mut left = sp.clone();
                left.e = start;
                out.push(left);
            }
            if sp.e > end {
                let mut right = sp;
                right.s = start + inserted_len;
                right.e = (right.e as isize + delta).max(0) as usize;
                if right.s < right.e {
                    out.push(right);
                }
            }
            continue;
        }

        if sp.s <= start && sp.e >= end {
            let ne = (sp.e as isize + delta).max(sp.s as isize) as usize;
            if sp.s < ne {
                let mut grown = sp;
                grown.e = ne;
                out.push(grown);
            }
        } else if sp.s < start && sp.e > start && sp.e < end {
            let mut left = sp;
            left.e = start;
            if left.s < left.e {
                out.push(left);
            }
        } else if sp.s > start && sp.s < end && sp.e > end {
            let mut right = sp;
            right.s = start + inserted_len;
            right.e = (right.e as isize + delta).max(0) as usize;
            if right.s < right.e {
                out.push(right);
            }
        }
    }

    if let Some(st) = explicit_style
        && inserted_len > 0
        && !st.is_empty()
    {
        out.push(MetaStyleSpan::from_style(start, start + inserted_len, st));
    }
    out
}

fn remap_offset_through_removals(offset: usize, removals: &[(usize, usize)]) -> usize {
    let mut shifted = offset;
    for &(r_start, r_end) in removals {
        if offset >= r_end {
            shifted -= r_end - r_start;
        } else if offset > r_start {
            shifted -= offset - r_start;
        }
    }
    shifted
}

fn normalize_legacy_to_meta(raw: &str) -> (String, FolioMeta) {
    let (body_slice, mut meta) = split_folio_meta(raw);
    if !body_slice.contains("<span") && !body_slice.contains("==") && !body_slice.contains("<img") {
        return (body_slice.to_owned(), meta);
    }

    let mut step1_body = String::with_capacity(body_slice.len());
    let mut occ_counts: HashMap<String, usize> = HashMap::new();
    let mut pos = 0usize;
    let raw_lines: Vec<&str> = if body_slice.is_empty() {
        vec![""]
    } else {
        body_slice.split('\n').collect()
    };
    let line_count = raw_lines.len();
    for (row, raw_line) in raw_lines.into_iter().enumerate() {
        let clean = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let line_end = pos + clean.len();
        if clean.trim_start().starts_with("<img")
            && let Some(img) = parse_image_line(clean)
        {
            let occ = {
                let c = occ_counts.entry(img.src.clone()).or_insert(0);
                let cur = *c;
                *c += 1;
                cur
            };
            let md_line = format!("![{}]({})", img.alt, img.src);
            let old_len = clean.len();
            let new_len = md_line.len();
            let cur_pos = step1_body.len();
            step1_body.push_str(&md_line);
            if old_len != new_len {
                meta.styles = shift_styles_for_edit(
                    meta.styles,
                    cur_pos..(cur_pos + old_len),
                    new_len,
                    None,
                );
            }
            let wrap_str = match img.wrap {
                ImageWrap::Square => "square",
                ImageWrap::Break => "break",
            };
            meta.images.retain(|m| !(m.src == img.src && m.occ == Some(occ)));
            meta.images.push(MetaImageLayout {
                src: img.src,
                occ: Some(occ),
                w: img.width,
                h: img.height,
                x: img.x_percent.min(100),
                wrap: wrap_str.to_owned(),
            });
        } else {
            if let Some(img) = parse_image_line(clean) {
                *occ_counts.entry(img.src).or_insert(0) += 1;
            }
            step1_body.push_str(clean);
        }
        if row + 1 < line_count {
            step1_body.push('\n');
        }
        pos = line_end + 1;
    }

    let legacy_spans = find_inline_spans(&step1_body);
    if legacy_spans.is_empty() {
        return (step1_body, meta);
    }
    let mut removals: Vec<(usize, usize)> = Vec::with_capacity(legacy_spans.len() * 2);
    let mut clean_body = String::with_capacity(step1_body.len());
    let mut cursor = 0usize;
    for sp in &legacy_spans {
        clean_body.push_str(&step1_body[cursor..sp.outer.start]);
        if sp.outer.start < sp.inner.start {
            removals.push((sp.outer.start, sp.inner.start));
        }
        clean_body.push_str(&step1_body[sp.inner.clone()]);
        if sp.inner.end < sp.outer.end {
            removals.push((sp.inner.end, sp.outer.end));
        }
        cursor = sp.outer.end;
    }
    clean_body.push_str(&step1_body[cursor..]);

    for sp in &mut meta.styles {
        sp.s = remap_offset_through_removals(sp.s, &removals);
        sp.e = remap_offset_through_removals(sp.e, &removals);
    }
    for sp in legacy_spans {
        let s = remap_offset_through_removals(sp.inner.start, &removals);
        let e = remap_offset_through_removals(sp.inner.end, &removals);
        if s < e && !sp.style.is_empty() {
            meta.styles.push(MetaStyleSpan::from_style(s, e, &sp.style));
        }
    }

    (clean_body, meta)
}

/// Applies a body edit (`range` replaced with `inserted`) while keeping `folio:meta` spans
/// and `images` synchronized atomically.
pub fn apply_text_edit_preserving_meta(
    raw: &str,
    range: Range<usize>,
    inserted: &str,
    explicit_style: Option<&InlineStyle>,
) -> (String, usize) {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let start = clamp_char_boundary(&body, range.start.min(body.len()));
    let end = clamp_char_boundary(&body, range.end.min(body.len())).max(start);
    let mut new_body = String::with_capacity(body.len() + inserted.len());
    new_body.push_str(&body[..start]);
    new_body.push_str(inserted);
    new_body.push_str(&body[end..]);
    meta.styles = shift_styles_for_edit(meta.styles, start..end, inserted.len(), explicit_style);
    let cursor = start + inserted.len();
    (compose_with_meta(&new_body, &meta), cursor)
}

/// Inserts `text` at `range`, applying `style` cleanly into `folio:meta` without HTML tags.
pub fn insert_styled_text(
    raw: &str,
    range: Range<usize>,
    text: &str,
    style: &InlineStyle,
) -> (String, Range<usize>) {
    let (body, _) = split_folio_meta(raw);
    let start = clamp_char_boundary(body, range.start.min(body.len()));
    let end = clamp_char_boundary(body, range.end.min(body.len())).max(start);
    if text.is_empty() && start == end {
        return (raw.to_owned(), start..start);
    }
    let explicit = (!text.is_empty()).then_some(style);
    let (updated, cursor) = apply_text_edit_preserving_meta(raw, start..end, text, explicit);
    (updated, cursor..cursor)
}

/// Applies an inline `patch` to `range` inside the Markdown body, storing spans in `folio:meta`.
pub fn apply_inline_style(raw: &str, range: Range<usize>, patch: &InlineStylePatch) -> String {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let start = clamp_char_boundary(&body, range.start.min(body.len()));
    let end = clamp_char_boundary(&body, range.end.min(body.len())).max(start);
    if start == end {
        return compose_with_meta(&body, &meta);
    }

    let mut cuts = vec![start, end];
    for sp in &meta.styles {
        if sp.s > start && sp.s < end {
            cuts.push(sp.s);
        }
        if sp.e > start && sp.e < end {
            cuts.push(sp.e);
        }
    }
    cuts.sort_unstable();
    cuts.dedup();

    let mut next_styles = Vec::with_capacity(meta.styles.len() + cuts.len());
    for sp in &meta.styles {
        if sp.e <= start || sp.s >= end {
            next_styles.push(sp.clone());
            continue;
        }
        if sp.s < start {
            let mut left = sp.clone();
            left.e = start;
            next_styles.push(left);
        }
        if sp.e > end {
            let mut right = sp.clone();
            right.s = end;
            next_styles.push(right);
        }
    }
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a >= b {
            continue;
        }
        let base = meta
            .styles
            .iter()
            .rfind(|sp| sp.s <= a && sp.e >= b)
            .map(|sp| sp.style())
            .unwrap_or_default();
        let merged = merge_style(&base, patch);
        if !merged.is_empty() {
            next_styles.push(MetaStyleSpan::from_style(a, b, &merged));
        }
    }
    meta.styles = next_styles;
    compose_with_meta(&body, &meta)
}

/// Clears all rich inline styles over `range` without altering the Markdown body text.
pub fn clear_inline_style(raw: &str, range: Range<usize>) -> String {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let start = clamp_char_boundary(&body, range.start.min(body.len()));
    let end = clamp_char_boundary(&body, range.end.min(body.len())).max(start);
    if start == end {
        return compose_with_meta(&body, &meta);
    }

    let mut next_styles = Vec::with_capacity(meta.styles.len());
    for sp in meta.styles {
        if sp.e <= start || sp.s >= end {
            next_styles.push(sp);
            continue;
        }
        if sp.s < start {
            let mut left = sp.clone();
            left.e = start;
            next_styles.push(left);
        }
        if sp.e > end {
            let mut right = sp;
            right.s = end;
            next_styles.push(right);
        }
    }
    meta.styles = next_styles;
    compose_with_meta(&body, &meta)
}

pub fn serialize_image_tag(
    src: &str,
    alt: &str,
    width: Option<u32>,
    align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
) -> String {
    let x = x_percent.min(100);
    if width.is_none() && align == ImageAlign::Center && x == 50 && wrap == ImageWrap::Break {
        return format!("![{alt}]({src})");
    }
    let clean_alt = alt.replace('"', "'");
    let clean_src = src.replace('"', "%22");
    let mut attrs = format!("src=\"{clean_src}\" alt=\"{clean_alt}\"");
    if let Some(w) = width {
        attrs.push_str(&format!(" width=\"{w}\""));
    }
    let align_str = match align {
        ImageAlign::Left => "left",
        ImageAlign::Center => "center",
        ImageAlign::Full => "full",
    };
    attrs.push_str(&format!(" data-align=\"{align_str}\""));
    attrs.push_str(&format!(" data-x=\"{x}\""));
    let wrap_str = match wrap {
        ImageWrap::Square => "square",
        ImageWrap::Break => "break",
    };
    attrs.push_str(&format!(" data-wrap=\"{wrap_str}\""));
    format!("<img {attrs} />")
}

fn image_occurrence_at(body: &str, img_start: usize, src: &str) -> usize {
    let mut occ = 0usize;
    let mut pos = 0usize;
    for raw_line in body.split('\n') {
        let clean = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if pos >= img_start {
            break;
        }
        if let Some(parsed) = parse_image_line(clean)
            && parsed.src == src
        {
            occ += 1;
        }
        pos += raw_line.len() + 1;
    }
    occ
}

fn insert_image_into_body(
    body: &str,
    target_byte: usize,
    md_image_line: &str,
    styles: Vec<MetaStyleSpan>,
) -> (String, Range<usize>, Vec<MetaStyleSpan>) {
    let target = clamp_char_boundary(body, target_byte.min(body.len()));
    let left = &body[..target];
    let right = &body[target..];
    let left_trim_len = left.trim_end_matches([' ', '\t', '\r', '\n']).len();
    let right_trim_len = right.len() - right.trim_start_matches([' ', '\t', '\r', '\n']).len();

    let mut out = String::with_capacity(body.len() + md_image_line.len() + 8);
    let mut styles = if left_trim_len < target {
        shift_styles_for_edit(styles, left_trim_len..target, 0, None)
    } else {
        styles
    };
    let cur_target = left_trim_len;
    if cur_target > 0 {
        out.push_str(&body[..left_trim_len]);
        out.push_str("\n\n");
    }
    let sep_before = if cur_target > 0 { 2 } else { 0 };
    let img_start = out.len();
    out.push_str(md_image_line.trim());
    let img_end = out.len();
    let after_slice = &body[target + right_trim_len..];
    let sep_after = if !after_slice.is_empty() {
        out.push_str("\n\n");
        out.push_str(after_slice);
        2
    } else {
        0
    };
    styles = shift_styles_for_edit(
        styles,
        cur_target..(cur_target + right_trim_len),
        sep_before + md_image_line.trim().len() + sep_after,
        None,
    );
    (out, img_start..img_end, styles)
}

pub fn insert_image_at(raw: &str, target_byte: usize, image_markup: &str) -> (String, Range<usize>) {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let parsed = parse_image_line(image_markup);
    let (md_line, custom_layout) = if let Some(img) = parsed {
        let md = format!("![{}]({})", img.alt, img.src);
        let wrap_str = match img.wrap {
            ImageWrap::Square => "square",
            ImageWrap::Break => "break",
        };
        let layout = MetaImageLayout {
            src: img.src,
            occ: None,
            w: img.width,
            h: img.height,
            x: img.x_percent.min(100),
            wrap: wrap_str.to_owned(),
        };
        (md, Some(layout))
    } else {
        (image_markup.trim().to_owned(), None)
    };

    let (new_body, img_range, next_styles) =
        insert_image_into_body(&body, target_byte, &md_line, meta.styles);
    meta.styles = next_styles;
    if let Some(mut layout) = custom_layout
        && !layout.is_default()
    {
        let occ = image_occurrence_at(&new_body, img_range.start, &layout.src);
        layout.occ = Some(occ);
        for im in &mut meta.images {
            if im.src == layout.src
                && let Some(o) = im.occ
                && o >= occ
            {
                im.occ = Some(o + 1);
            }
        }
        meta.images.push(layout);
    }
    (compose_with_meta(&new_body, &meta), img_range)
}

pub fn remove_image_anchor(raw: &str, image_raw_range: Range<usize>) -> (String, usize) {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let img_start = clamp_char_boundary(&body, image_raw_range.start.min(body.len()));
    let img_end = clamp_char_boundary(&body, image_raw_range.end.min(body.len())).max(img_start);

    if let Some(img) = parse_image_line(&body[img_start..img_end]) {
        let occ = image_occurrence_at(&body, img_start, &img.src);
        meta.images.retain(|m| !(m.src == img.src && m.occ == Some(occ)));
        for im in &mut meta.images {
            if im.src == img.src
                && let Some(o) = im.occ
                && o > occ
            {
                im.occ = Some(o - 1);
            }
        }
    }

    let mut del_start = img_start;
    let mut del_end = img_end;
    if del_start == 0 {
        while del_end < body.len() && body.as_bytes()[del_end] == b'\n' {
            del_end += 1;
        }
    } else if del_end == body.len() {
        while del_start > 0 && body.as_bytes()[del_start - 1] == b'\n' {
            del_start -= 1;
        }
    } else {
        while del_start > 0 && body.as_bytes()[del_start - 1] == b'\n' {
            del_start -= 1;
        }
        while del_end < body.len() && body.as_bytes()[del_end] == b'\n' {
            del_end += 1;
        }
    }

    let needs_sep = del_start > 0 && del_end < body.len();
    let sep = if needs_sep { "\n\n" } else { "" };
    let mut new_body = String::with_capacity(body.len());
    new_body.push_str(&body[..del_start]);
    new_body.push_str(sep);
    new_body.push_str(&body[del_end..]);
    meta.styles = shift_styles_for_edit(meta.styles, del_start..del_end, sep.len(), None);
    (compose_with_meta(&new_body, &meta), del_start)
}

pub fn move_image_anchor(
    raw: &str,
    image_raw_range: Range<usize>,
    target_byte: usize,
) -> (String, Range<usize>) {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let img_start = clamp_char_boundary(&body, image_raw_range.start.min(body.len()));
    let img_end = clamp_char_boundary(&body, image_raw_range.end.min(body.len())).max(img_start);
    let image_markup = body[img_start..img_end].trim().to_owned();

    let saved_layout = parse_image_line(&image_markup).and_then(|img| {
        let occ = image_occurrence_at(&body, img_start, &img.src);
        let idx = meta
            .images
            .iter()
            .position(|m| m.src == img.src && m.occ == Some(occ))
            .or_else(|| meta.images.iter().position(|m| m.src == img.src && m.occ.is_none()))?;
        let removed = meta.images.remove(idx);
        for im in &mut meta.images {
            if im.src == img.src
                && let Some(o) = im.occ
                && o > occ
            {
                im.occ = Some(o - 1);
            }
        }
        Some(removed)
    });

    let mut del_start = img_start;
    let mut del_end = img_end;
    if del_start == 0 {
        while del_end < body.len() && body.as_bytes()[del_end] == b'\n' {
            del_end += 1;
        }
    } else if del_end == body.len() {
        while del_start > 0 && body.as_bytes()[del_start - 1] == b'\n' {
            del_start -= 1;
        }
    } else {
        while del_start > 0 && body.as_bytes()[del_start - 1] == b'\n' {
            del_start -= 1;
        }
        while del_end < body.len() && body.as_bytes()[del_end] == b'\n' {
            del_end += 1;
        }
    }

    let needs_sep = del_start > 0 && del_end < body.len();
    let sep = if needs_sep { "\n\n" } else { "" };
    let mut without_img = String::with_capacity(body.len());
    without_img.push_str(&body[..del_start]);
    without_img.push_str(sep);
    without_img.push_str(&body[del_end..]);
    meta.styles = shift_styles_for_edit(meta.styles, del_start..del_end, sep.len(), None);

    let adjusted_target = if target_byte <= del_start {
        target_byte
    } else if target_byte >= del_end {
        target_byte - (del_end - del_start) + sep.len()
    } else {
        del_start
    };

    let (new_body, img_range, next_styles) =
        insert_image_into_body(&without_img, adjusted_target, &image_markup, meta.styles);
    meta.styles = next_styles;
    if let Some(mut layout) = saved_layout
        && !layout.is_default()
    {
        let occ = image_occurrence_at(&new_body, img_range.start, &layout.src);
        layout.occ = Some(occ);
        for im in &mut meta.images {
            if im.src == layout.src
                && let Some(o) = im.occ
                && o >= occ
            {
                im.occ = Some(o + 1);
            }
        }
        meta.images.push(layout);
    }
    (compose_with_meta(&new_body, &meta), img_range)
}

pub fn update_image_attrs(
    raw: &str,
    image_raw_range: Range<usize>,
    width: Option<u32>,
    align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
) -> (String, Range<usize>) {
    update_image_attrs_with_height(raw, image_raw_range, width, None, align, x_percent, wrap)
}

pub fn update_image_attrs_with_height(
    raw: &str,
    image_raw_range: Range<usize>,
    width: Option<u32>,
    height: Option<u32>,
    _align: ImageAlign,
    x_percent: u8,
    wrap: ImageWrap,
) -> (String, Range<usize>) {
    let (body, mut meta) = normalize_legacy_to_meta(raw);
    let start = clamp_char_boundary(&body, image_raw_range.start.min(body.len()));
    let end = clamp_char_boundary(&body, image_raw_range.end.min(body.len())).max(start);
    let Some(img) = parse_image_line(&body[start..end]) else {
        return (compose_with_meta(&body, &meta), start..end);
    };
    let occ = image_occurrence_at(&body, start, &img.src);
    let replacement = format!("![{}]({})", img.alt, img.src);
    let mut new_body = String::with_capacity(body.len());
    new_body.push_str(&body[..start]);
    new_body.push_str(&replacement);
    new_body.push_str(&body[end..]);
    let new_end = start + replacement.len();
    if end - start != replacement.len() {
        meta.styles = shift_styles_for_edit(meta.styles, start..end, replacement.len(), None);
    }

    let wrap_str = match wrap {
        ImageWrap::Square => "square",
        ImageWrap::Break => "break",
    };
    meta.images.retain(|m| !(m.src == img.src && m.occ == Some(occ)));
    let entry = MetaImageLayout {
        src: img.src,
        occ: Some(occ),
        w: width,
        h: height,
        x: x_percent.min(100),
        wrap: wrap_str.to_owned(),
    };
    if !entry.is_default() {
        meta.images.push(entry);
    }
    (compose_with_meta(&new_body, &meta), start..new_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rich_blocks_with_inline_styles_highlights_and_memory_images() {
        let md = "# Morning Note\n\nWalked by the <span style=\"color:#ef4444;background-color:#fef08a;font-family:Georgia;font-size:20px\">lake</span> with ==coffee==.\n\n![lake](assets/lake.png)\n\n<img src=\"assets/sunset.jpg\" alt=\"Sunset\" width=\"420\" data-align=\"left\" />\n\nBack home.";

        let blocks = parse_rich_blocks(md);
        assert_eq!(blocks.len(), 4);

        match &blocks[0] {
            DocBlock::Text { lines, .. } => {
                let styled_line = lines.last().unwrap();
                let lake = styled_line
                    .runs
                    .iter()
                    .find(|r| r.visible_text == "lake")
                    .expect("styled lake run");
                assert_eq!(lake.style.color.as_deref(), Some("#ef4444"));
                assert_eq!(lake.style.background_color.as_deref(), Some("#fef08a"));
                assert_eq!(lake.style.font_family.as_deref(), Some("Georgia"));
                assert_eq!(lake.style.font_size, Some(20.0));

                let coffee = styled_line
                    .runs
                    .iter()
                    .find(|r| r.visible_text == "coffee")
                    .expect("highlighted coffee run");
                assert_eq!(coffee.style.background_color.as_deref(), Some("#fef08a"));
            }
            other => panic!("expected Text block, got {other:?}"),
        }

        match &blocks[1] {
            DocBlock::Image {
                src,
                alt,
                width,
                align,
                ..
            } => {
                assert_eq!(src, "assets/lake.png");
                assert_eq!(alt, "lake");
                assert_eq!(*width, None);
                assert_eq!(*align, ImageAlign::Center);
            }
            other => panic!("expected Image block, got {other:?}"),
        }

        match &blocks[2] {
            DocBlock::Image {
                src,
                alt,
                width,
                align,
                ..
            } => {
                assert_eq!(src, "assets/sunset.jpg");
                assert_eq!(alt, "Sunset");
                assert_eq!(*width, Some(420));
                assert_eq!(align, &ImageAlign::Left);
            }
            other => panic!("expected Image block, got {other:?}"),
        }
    }

    #[test]
    fn applies_and_updates_inline_styles_without_nesting_and_clears_cleanly() {
        let raw = "Hello bright world";
        let start = raw.find("bright").unwrap();
        let end = start + "bright".len();

        let with_color = apply_inline_style(
            raw,
            start..end,
            &InlineStylePatch {
                color: Some(Some("#ef4444".to_owned())),
                ..Default::default()
            },
        );
        assert!(!with_color.contains("<span"));
        assert!(with_color.contains("#ef4444"));

        // Updating highlight on the already-styled word merges styles cleanly without cluttering prose
        let blocks = parse_rich_blocks(&with_color);
        let run = match &blocks[0] {
            DocBlock::Text { lines, .. } => lines[0]
                .runs
                .iter()
                .find(|r| r.visible_text == "bright")
                .unwrap()
                .clone(),
            _ => panic!("expected text"),
        };
        let with_both = apply_inline_style(
            &with_color,
            run.raw_range.clone(),
            &InlineStylePatch {
                background_color: Some(Some("#fef08a".to_owned())),
                font_size: Some(Some(20.0)),
                ..Default::default()
            },
        );
        assert!(!with_both.contains("<span"));
        assert_eq!(split_folio_meta(&with_both).1.styles.len(), 1);
        let parsed = parse_rich_blocks(&with_both);
        if let DocBlock::Text { lines, .. } = &parsed[0] {
            let r = lines[0]
                .runs
                .iter()
                .find(|r| r.visible_text == "bright")
                .unwrap();
            assert_eq!(r.style.color.as_deref(), Some("#ef4444"));
            assert_eq!(r.style.background_color.as_deref(), Some("#fef08a"));
            assert_eq!(r.style.font_size, Some(20.0));
        }

        // Clearing removes the span cleanly back to raw text
        let cleared = clear_inline_style(&with_both, run.raw_range);
        assert_eq!(cleared, "Hello bright world");
    }

    #[test]
    fn parses_and_applies_bold_italic_underline_inline_styles() {
        let raw = "Hello bright world";
        let start = raw.find("bright").unwrap();
        let end = start + "bright".len();

        let styled = apply_inline_style(
            raw,
            start..end,
            &InlineStylePatch {
                bold: Some(true),
                italic: Some(true),
                underline: Some(true),
                ..Default::default()
            },
        );
        assert!(!styled.contains("<span"));
        assert_eq!(split_folio_meta(&styled).1.styles.len(), 1);

        let blocks = parse_rich_blocks(&styled);
        let run = match &blocks[0] {
            DocBlock::Text { lines, .. } => lines[0]
                .runs
                .iter()
                .find(|r| r.visible_text == "bright")
                .unwrap()
                .clone(),
            _ => panic!("expected text"),
        };
        assert!(run.style.bold);
        assert!(run.style.italic);
        assert!(run.style.underline);
        assert!(run.bold && run.italic);

        // Turning Bold off keeps Italic and Underline on the same span.
        let unbold = apply_inline_style(
            &styled,
            run.raw_range.clone(),
            &InlineStylePatch {
                bold: Some(false),
                ..Default::default()
            },
        );
        assert_eq!(split_folio_meta(&unbold).1.styles.len(), 1);
        let parsed = parse_rich_blocks(&unbold);
        let DocBlock::Text { lines, .. } = &parsed[0] else {
            panic!("expected text");
        };
        let r = lines[0]
            .runs
            .iter()
            .find(|r| r.visible_text == "bright")
            .unwrap();
        assert!(!r.style.bold);
        assert!(r.style.italic);
        assert!(r.style.underline);
        assert!(r.italic && !r.bold);
    }

    #[test]
    fn active_typing_style_follows_cursor_and_merges_typed_text_into_one_span() {
        let raw = "Hello bright world";
        let styled = apply_inline_style(
            raw,
            raw.find("bright").unwrap()..raw.find("bright").unwrap() + "bright".len(),
            &InlineStylePatch {
                color: Some(Some("#ef4444".to_owned())),
                bold: Some(true),
                ..Default::default()
            },
        );
        let blocks = parse_rich_blocks(&styled);
        let bright = match &blocks[0] {
            DocBlock::Text { lines, .. } => lines[0]
                .runs
                .iter()
                .find(|r| r.visible_text == "bright")
                .unwrap()
                .clone(),
            _ => panic!("expected text"),
        };
        let cursor = bright.raw_range.end;

        let mut active = ActiveTypingStyle::at_offset(&styled, cursor);
        assert_eq!(active.style.color.as_deref(), Some("#ef4444"));
        assert!(active.style.bold);
        assert!(ActiveTypingStyle::at_offset(&styled, 0).style.is_empty());

        active.apply_patch(&InlineStylePatch {
            italic: Some(true),
            ..Default::default()
        });

        let (typed, after_first) =
            insert_styled_text(&styled, cursor..cursor, "!", &active.style);
        assert!(!typed.contains("<span"));
        assert_eq!(split_folio_meta(&typed).0, "Hello bright! world");

        let (typed_more, _) =
            insert_styled_text(&typed, after_first.end..after_first.end, "?", &active.style);
        assert!(!typed_more.contains("<span"));
        assert_eq!(split_folio_meta(&typed_more).0, "Hello bright!? world");
        assert_eq!(split_folio_meta(&typed_more).1.styles.len(), 2);

        // Typing bold into plain text keeps plain body with metadata span.
        let bold_only = InlineStyle {
            bold: true,
            ..Default::default()
        };
        let (plain_styled, _) = insert_styled_text("a b", 1..1, "X", &bold_only);
        assert_eq!(split_folio_meta(&plain_styled).0, "aX b");
        assert_eq!(split_folio_meta(&plain_styled).1.styles.len(), 1);
    }

    #[test]
    fn parses_and_serializes_memory_position_and_wrap_attrs() {
        let md = "![lake](assets/lake.png)\n\n<img src=\"assets/p.png\" alt=\"p\" width=\"320\" data-align=\"left\" data-x=\"25\" data-wrap=\"square\" />";
        let blocks = parse_rich_blocks(md);
        match &blocks[0] {
            DocBlock::Image {
                width,
                align,
                x_percent,
                wrap,
                ..
            } => {
                assert_eq!(*width, None);
                assert_eq!(*align, ImageAlign::Center);
                assert_eq!(*x_percent, 50);
                assert_eq!(*wrap, ImageWrap::Break);
            }
            other => panic!("expected Image block, got {other:?}"),
        }
        let second_range = match &blocks[1] {
            DocBlock::Image {
                width,
                align,
                x_percent,
                wrap,
                raw_range,
                ..
            } => {
                assert_eq!(*width, Some(320));
                assert_eq!(*align, ImageAlign::Left);
                assert_eq!(*x_percent, 25);
                assert_eq!(*wrap, ImageWrap::Square);
                raw_range.clone()
            }
            other => panic!("expected Image block, got {other:?}"),
        };

        assert_eq!(
            serialize_image_tag(
                "assets/p.png",
                "p",
                Some(320),
                ImageAlign::Left,
                25,
                ImageWrap::Square
            ),
            "<img src=\"assets/p.png\" alt=\"p\" width=\"320\" data-align=\"left\" data-x=\"25\" data-wrap=\"square\" />"
        );
        assert_eq!(
            serialize_image_tag(
                "assets/p.png",
                "p",
                None,
                ImageAlign::Center,
                50,
                ImageWrap::Break
            ),
            "![p](assets/p.png)"
        );

        let (updated, new_range) = update_image_attrs(
            md,
            second_range,
            Some(320),
            ImageAlign::Left,
            75,
            ImageWrap::Square,
        );
        assert!(!updated.contains("<img"));
        let parsed = parse_rich_blocks(&updated);
        assert!(matches!(
            &parsed[1],
            DocBlock::Image {
                x_percent: 75,
                wrap: ImageWrap::Square,
                ..
            }
        ));
        assert_eq!(new_range.end, split_folio_meta(&updated).0.len());
    }

    #[test]
    fn drags_image_into_middle_of_paragraph_splits_text_and_supports_undo() {
        use crate::core::buffer::LineEnding;
        use crate::core::note::{Note, NoteId};

        let raw = "![sky](assets/sky.png)\n\nFirst sentence.\nSecond sentence.";
        let blocks = parse_rich_blocks(raw);
        let img_range = match &blocks[0] {
            DocBlock::Image { raw_range, .. } => raw_range.clone(),
            _ => panic!("expected first block image"),
        };

        let mut note = Note::from_loaded(
            NoteId(1),
            std::path::PathBuf::from("day.md"),
            raw,
            LineEnding::Lf,
            None,
        );
        let split_target = raw.find("Second").unwrap();
        let (moved_text, new_img_range) = move_image_anchor(&note.buffer().text(), img_range, split_target);
        assert!(moved_text.contains("First sentence.\n\n![sky](assets/sky.png)\n\nSecond sentence."));

        note.mutate_buffer(|buf| {
            let len = buf.len_bytes();
            buf.replace_range(Some(0..len), &moved_text);
        });

        let (resized, _) = update_image_attrs(
            &note.buffer().text(),
            new_img_range,
            Some(520),
            ImageAlign::Full,
            50,
            ImageWrap::Break,
        );
        assert!(!resized.contains("<img"));
        assert!(matches!(
            &parse_rich_blocks(&resized)[1],
            DocBlock::Image {
                width: Some(520),
                wrap: ImageWrap::Break,
                ..
            }
        ));

        // Ctrl+Z Undo restores exact original order
        note.mutate_buffer(|buf| {
            buf.undo();
        });
        assert_eq!(note.buffer().text(), raw);
    }

    #[test]
    fn cleared_typing_style_mid_span_still_routes_to_split_span() {
        let raw = "hello <span style=\"font-weight:bold\">world</span>";
        let mid = raw.rfind("ld").unwrap();

        let mut typing = ActiveTypingStyle::at_offset(raw, mid);
        assert!(typing.style.bold);

        // User toggles Bold off or hits Clear mid-span.
        typing.clear();
        assert!(typing.style.is_empty());
        assert!(typing.should_insert_styled(raw, mid));
        assert!(!typing.should_insert_styled(raw, 2));

        let body_mid = "hello wor".len();
        let (updated, cursor) = insert_styled_text(raw, body_mid..body_mid, "X", &typing.style);
        assert_eq!(split_folio_meta(&updated).0, "hello worXld");
        assert!(!ActiveTypingStyle::at_offset(&updated, cursor.end).style.bold);
    }

    #[test]
    fn visible_selection_range_preserved_across_sequential_style_applications() {
        let raw = "Hello bright world";
        let sel = raw.find("bright").unwrap()..(raw.find("bright").unwrap() + "bright".len());

        let after_bold = apply_inline_style(
            raw,
            sel.clone(),
            &InlineStylePatch {
                bold: Some(true),
                ..Default::default()
            },
        );
        let sel2 = visible_byte_range_after_edit(raw, sel, &after_bold);
        assert_eq!(&after_bold[sel2.clone()], "bright");

        let after_color = apply_inline_style(
            &after_bold,
            sel2.clone(),
            &InlineStylePatch {
                color: Some(Some("#ef4444".to_owned())),
                ..Default::default()
            },
        );
        let sel3 = visible_byte_range_after_edit(&after_bold, sel2, &after_color);
        assert_eq!(&after_color[sel3.clone()], "bright");
        let meta = split_folio_meta(&after_color).1;
        assert!(meta.styles[0].b);
        assert_eq!(meta.styles[0].c.as_deref(), Some("#ef4444"));
    }

    #[test]
    fn live_navigation_and_deletion_skip_hidden_tags_and_remove_empty_spans() {
        let raw = "hi <span style=\"color:#ef4444\">red</span> ok";
        // Moving right from just before "hi" steps over visible chars only.
        let mut cur = 0usize;
        let mut seen = Vec::new();
        while cur < raw.len() {
            let next = live_move_right(raw, cur);
            assert!(next > cur, "cursor stalled at {cur}");
            cur = next;
            seen.push(cur);
        }
        assert_eq!(seen.len(), "hi red ok".chars().count());

        // Moving left from the end never enters hidden tag bytes.
        let mut cur_left = raw.len();
        let mut steps_left = 0usize;
        while cur_left > 0 {
            let prev = live_move_left(raw, cur_left);
            assert!(prev < cur_left, "left cursor stalled at {cur_left}");
            assert!(!raw[prev..].starts_with("span"));
            cur_left = prev;
            steps_left += 1;
        }
        assert_eq!(steps_left, "hi red ok".chars().count());

        // Backspace at the end of a single-char span deletes both the char and empty wrapper tag.
        let single = "hi <span style=\"color:#ef4444\">x</span>";
        let end_of_x = single.find("</span>").unwrap();
        let (after_bs, bs_cursor) = live_backspace(single, end_of_x..end_of_x);
        assert_eq!(after_bs, "hi ");
        assert_eq!(bs_cursor, 3);
    }

    #[test]
    fn tag_free_folio_meta_handles_multiline_sizes_edits_and_clean_images() {
        let raw = "line one\nline two";
        let styled = apply_inline_style(
            raw,
            0..raw.len(),
            &InlineStylePatch {
                font_size: Some(Some(24.0)),
                color: Some(Some("#60a5fa".to_owned())),
                ..Default::default()
            },
        );
        assert!(!styled.contains("<span"));
        let (body, meta) = split_folio_meta(&styled);
        assert_eq!(body, raw);
        assert_eq!(meta.styles.len(), 1);

        let blocks = parse_rich_blocks(&styled);
        let DocBlock::Text { lines, .. } = &blocks[0] else {
            panic!("expected text");
        };
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].runs[0].style.font_size, Some(24.0));
        assert_eq!(lines[1].runs[0].style.font_size, Some(24.0));

        // Typing before styled text shifts metadata spans instead of leaking tags.
        let (edited, cursor) = apply_text_edit_preserving_meta(&styled, 0..0, "pre ", None);
        assert_eq!(cursor, 4);
        assert_eq!(split_folio_meta(&edited).0, "pre line one\nline two");
        let parsed = parse_rich_blocks(&edited);
        let DocBlock::Text { lines, .. } = &parsed[0] else {
            panic!("expected text");
        };
        assert_eq!(lines[0].runs[0].visible_text, "pre ");
        assert_eq!(lines[0].runs[0].style.font_size, None);
        assert_eq!(lines[0].runs[1].visible_text, "line one");
        assert_eq!(lines[0].runs[1].style.font_size, Some(24.0));
        assert_eq!(lines[1].runs[0].visible_text, "line two");
        assert_eq!(lines[1].runs[0].style.font_size, Some(24.0));

        // Removing an image removes its line + layout metadata cleanly.
        let with_img = "![pic](assets/p.png)\n\nhello";
        let (with_layout, img_rng) =
            update_image_attrs(with_img, 0..20, Some(300), ImageAlign::Center, 75, ImageWrap::Square);
        assert!(!with_layout.contains("<img"));
        let (after_rm, rm_cur) = remove_image_anchor(&with_layout, img_rng);
        assert_eq!(rm_cur, 0);
        assert_eq!(after_rm, "hello");
    }

    #[test]
    fn memory_image_height_persists_in_folio_meta_and_legacy_tags() {
        let with_img = "![pic](assets/p.png)\n\nhello";
        let (updated, _) = update_image_attrs_with_height(
            with_img,
            0..20,
            Some(340),
            Some(420),
            ImageAlign::Center,
            60,
            ImageWrap::Square,
        );
        let blocks = parse_rich_blocks(&updated);
        let DocBlock::Image { width, height, x_percent, wrap, .. } = &blocks[0] else {
            panic!("expected image");
        };
        assert_eq!(*width, Some(340));
        assert_eq!(*height, Some(420));
        assert_eq!(*x_percent, 60);
        assert_eq!(*wrap, ImageWrap::Square);

        // Legacy <img height="..." /> normalizes cleanly too.
        let legacy = "<img src=\"assets/p.png\" alt=\"p\" width=\"280\" height=\"360\" data-wrap=\"square\" />";
        let legacy_blocks = parse_rich_blocks(legacy);
        let DocBlock::Image { width, height, .. } = &legacy_blocks[0] else {
            panic!("expected image");
        };
        assert_eq!(*width, Some(280));
        assert_eq!(*height, Some(360));
    }

    #[test]
    fn active_typing_style_stays_sticky_on_unstyled_clicks_and_newlines() {
        let raw = "Plain opening\n";
        let mut typing = ActiveTypingStyle::default();
        typing.apply_patch(&InlineStylePatch {
            font_family: Some(Some("Georgia".to_owned())),
            font_size: Some(Some(22.0)),
            bold: Some(true),
            ..Default::default()
        });
        assert!(typing.explicit_override);

        // Clicking an unstyled offset or after Enter keeps the pending toolbar selection.
        typing.sync_on_cursor_move(raw, 0);
        assert_eq!(typing.style.font_family.as_deref(), Some("Georgia"));
        assert_eq!(typing.style.font_size, Some(22.0));
        assert!(typing.style.bold);

        // Pressing Enter preserves metadata positions cleanly and stays sticky on the new line.
        let (with_nl, nl_cur) =
            apply_text_edit_preserving_meta(raw, raw.len()..raw.len(), "\n", None);
        typing.sync_on_cursor_move(&with_nl, nl_cur);
        assert_eq!(typing.style.font_family.as_deref(), Some("Georgia"));
        assert_eq!(typing.style.font_size, Some(22.0));

        // Typing after Enter creates a span with Georgia 22px Bold.
        let (typed, typed_range) =
            insert_styled_text(&with_nl, nl_cur..nl_cur, "Next", &typing.style);
        let blocks = parse_rich_blocks(&typed);
        let DocBlock::Text { lines, .. } = &blocks[0] else {
            panic!("expected text");
        };
        let next_run = lines
            .iter()
            .flat_map(|l| &l.runs)
            .find(|r| r.visible_text == "Next")
            .unwrap();
        assert_eq!(next_run.style.font_family.as_deref(), Some("Georgia"));
        assert_eq!(next_run.style.font_size, Some(22.0));
        assert!(next_run.style.bold);

        // Clicking into another differently-styled span adopts its style.
        let two_spans = apply_inline_style(
            &typed,
            0..5,
            &InlineStylePatch {
                font_family: Some(Some("Consolas".to_owned())),
                font_size: Some(Some(14.0)),
                ..Default::default()
            },
        );
        typing.sync_on_cursor_move(&two_spans, 2);
        assert_eq!(typing.style.font_family.as_deref(), Some("Consolas"));
        assert_eq!(typing.style.font_size, Some(14.0));
        assert!(!typing.style.bold);

        // Clicking Clear drops explicit styling.
        typing.clear();
        assert!(typing.style.is_empty());
        let _ = typed_range;
    }

    #[test]
    fn live_word_navigation_and_deletion_preserve_folio_meta_and_spans() {
        let styled = apply_inline_style(
            "hello world there",
            6..11,
            &InlineStylePatch {
                bold: Some(true),
                ..Default::default()
            },
        );
        // Cursor at end of "there"
        let end = split_folio_meta(&styled).0.len();
        let (after_del, cur) = live_delete_word_left(&styled, end..end);
        let (body, meta) = split_folio_meta(&after_del);
        assert_eq!(body, "hello world ");
        assert_eq!(cur, "hello world ".len());
        // "world" bold style span must remain intact at 6..11
        assert_eq!(meta.styles.len(), 1);
        assert_eq!((meta.styles[0].s, meta.styles[0].e), (6, 11));

        // Ctrl+Backspace at end of "hello world " skips trailing space and deletes "world"
        let (after_del2, cur2) = live_delete_word_left(&after_del, cur..cur);
        let (body2, meta2) = split_folio_meta(&after_del2);
        assert_eq!(body2, "hello ");
        assert_eq!(cur2, "hello ".len());
        assert!(meta2.styles.is_empty());

        // Word movement and Ctrl+Delete in Live View
        assert_eq!(live_move_word_left(&styled, end), "hello world ".len());
        assert_eq!(live_move_word_right(&styled, 0), "hello".len());
        let (after_del_r, cur_r) = live_delete_word_right(&styled, 0..0);
        let (body_r, meta_r) = split_folio_meta(&after_del_r);
        assert_eq!(body_r, " world there");
        assert_eq!(cur_r, 0);
        assert_eq!((meta_r.styles[0].s, meta_r.styles[0].e), (1, 6));
    }

    #[test]
    fn parses_blank_lines_added_above_memory_image() {
        // Default image attachment ("Hello\n\n![img](...)") keeps the single markdown block separator hidden.
        let attached = "Hello\n\n![mem](assets/mem.png)";
        let blocks = parse_rich_blocks(attached);
        assert_eq!(blocks.len(), 2);
        let DocBlock::Text { lines, .. } = &blocks[0] else {
            panic!("expected leading text block");
        };
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].raw_text, "Hello");

        // Pressing Enter at end of "Hello" inserts a newline -> "Hello\n\n\n![mem](...)" with cursor at 6.
        let after_enter = "Hello\n\n\n![mem](assets/mem.png)";
        let blocks_after_enter = parse_rich_blocks(after_enter);
        assert_eq!(blocks_after_enter.len(), 2);
        let DocBlock::Text { raw_range, lines } = &blocks_after_enter[0] else {
            panic!("expected leading text block after Enter");
        };
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].raw_text, "Hello");
        assert_eq!(lines[1].raw_text, "");
        assert_eq!(lines[1].raw_range, 6..6);
        assert_eq!(raw_range.end, 6);

        // Pressing Enter above a leading image ("\n![mem](...)") exposes the new empty line at row 0.
        let top_enter = "\n![mem](assets/mem.png)";
        let blocks_top = parse_rich_blocks(top_enter);
        assert_eq!(blocks_top.len(), 2);
        let DocBlock::Text { lines, .. } = &blocks_top[0] else {
            panic!("expected empty text block above top image");
        };
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].raw_range, 0..0);
    }
}
