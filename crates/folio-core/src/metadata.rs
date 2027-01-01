use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NoteColor {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Gray,
}

impl NoteColor {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Gray => "gray",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "red" => Some(Self::Red),
            "orange" => Some(Self::Orange),
            "yellow" => Some(Self::Yellow),
            "green" => Some(Self::Green),
            "blue" => Some(Self::Blue),
            "purple" => Some(Self::Purple),
            "pink" => Some(Self::Pink),
            "gray" | "grey" => Some(Self::Gray),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteMetadata {
    pub mood: Option<u8>,
    pub pinned: bool,
    pub archived: bool,
    pub locked: bool,
    pub color: Option<NoteColor>,
    pub tags: Vec<String>,
    pub weather: Option<String>,
    pub location: Option<String>,
    pub reminder: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteMetadataPatch {
    pub mood: Option<Option<u8>>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub locked: Option<bool>,
    pub color: Option<Option<NoteColor>>,
    pub tags: Option<Vec<String>>,
    pub add_tag: Option<String>,
    pub remove_tag: Option<String>,
    pub weather: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub reminder: Option<Option<String>>,
}

pub fn normalize_tag(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('#').trim().to_ascii_lowercase();
    (!trimmed.is_empty()).then_some(trimmed)
}

const MANAGED_KEYS: &[&str] = &[
    "mood:",
    "pinned:",
    "archived:",
    "locked:",
    "color:",
    "tags:",
    "weather:",
    "location:",
    "reminder:",
];

fn split_raw_frontmatter(raw: &str) -> Option<(Vec<&str>, &str, &str)> {
    let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let rest = raw
        .strip_prefix("---\r\n")
        .or_else(|| raw.strip_prefix("---\n"))?;
    let mut offset = 0usize;
    let mut lines = Vec::new();
    for segment in rest.split_inclusive('\n') {
        let trimmed = segment.trim_end_matches(['\r', '\n']);
        offset += segment.len();
        if trimmed == "---" {
            return Some((lines, &rest[offset..], eol));
        }
        lines.push(trimmed);
    }
    None
}

fn unquote_yaml(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].to_owned()
    } else {
        t.to_owned()
    }
}

fn format_yaml_scalar(s: &str) -> String {
    if s.contains(':') || s.contains('#') || s.starts_with('"') || s.starts_with('\'') {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_owned()
    }
}

fn push_unique_tag(tags: &mut Vec<String>, raw: &str) {
    if let Some(norm) = normalize_tag(raw)
        && !tags.contains(&norm)
    {
        tags.push(norm);
    }
}

fn is_managed_key_line(trimmed_start: &str) -> bool {
    MANAGED_KEYS.iter().any(|k| trimmed_start.starts_with(k))
}

pub fn split_note_metadata(raw: &str) -> (NoteMetadata, &str) {
    let Some((lines, body, _)) = split_raw_frontmatter(raw) else {
        return (NoteMetadata::default(), raw);
    };
    let mut meta = NoteMetadata::default();
    let mut in_tags_list = false;

    for line in lines {
        let trimmed = line.trim();
        if in_tags_list {
            if let Some(item) = trimmed.strip_prefix("- ") {
                push_unique_tag(&mut meta.tags, &unquote_yaml(item));
                continue;
            }
            if !trimmed.is_empty() {
                in_tags_list = false;
            }
        }
        if let Some(v) = trimmed.strip_prefix("mood:") {
            if let Ok(score) = v.trim().parse::<u8>()
                && (1..=5).contains(&score)
            {
                meta.mood = Some(score);
            }
        } else if let Some(v) = trimmed.strip_prefix("pinned:") {
            meta.pinned = v.trim().eq_ignore_ascii_case("true");
        } else if let Some(v) = trimmed.strip_prefix("archived:") {
            meta.archived = v.trim().eq_ignore_ascii_case("true");
        } else if let Some(v) = trimmed.strip_prefix("locked:") {
            meta.locked = v.trim().eq_ignore_ascii_case("true");
        } else if let Some(v) = trimmed.strip_prefix("color:") {
            meta.color = NoteColor::parse(&unquote_yaml(v));
        } else if let Some(v) = trimmed.strip_prefix("weather:") {
            let val = unquote_yaml(v);
            if !val.is_empty() {
                meta.weather = Some(val);
            }
        } else if let Some(v) = trimmed.strip_prefix("location:") {
            let val = unquote_yaml(v);
            if !val.is_empty() {
                meta.location = Some(val);
            }
        } else if let Some(v) = trimmed.strip_prefix("reminder:") {
            let val = unquote_yaml(v);
            if !val.is_empty() {
                meta.reminder = Some(val);
            }
        } else if let Some(v) = trimmed.strip_prefix("tags:") {
            let rest = v.trim();
            if rest.is_empty() {
                in_tags_list = true;
            } else {
                let inner = rest
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .unwrap_or(rest);
                for item in inner.split(',') {
                    push_unique_tag(&mut meta.tags, &unquote_yaml(item));
                }
            }
        }
    }

    (meta, body)
}

fn serialize_managed_lines(meta: &NoteMetadata) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(m) = meta.mood.filter(|m| (1..=5).contains(m)) {
        out.push(format!("mood: {m}"));
    }
    if meta.pinned {
        out.push("pinned: true".to_owned());
    }
    if meta.archived {
        out.push("archived: true".to_owned());
    }
    if meta.locked {
        out.push("locked: true".to_owned());
    }
    if let Some(c) = meta.color {
        out.push(format!("color: {}", c.as_str()));
    }
    if !meta.tags.is_empty() {
        out.push(format!("tags: [{}]", meta.tags.join(", ")));
    }
    if let Some(w) = meta.weather.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        out.push(format!("weather: {}", format_yaml_scalar(w)));
    }
    if let Some(l) = meta.location.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        out.push(format!("location: {}", format_yaml_scalar(l)));
    }
    if let Some(r) = meta.reminder.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        out.push(format!("reminder: {}", format_yaml_scalar(r)));
    }
    out
}

pub fn compose_note_with_metadata(body: &str, meta: &NoteMetadata) -> String {
    let eol = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = serialize_managed_lines(meta);
    if lines.is_empty() {
        return body.to_owned();
    }
    format!("---{eol}{}{eol}---{eol}{body}", lines.join(eol))
}

pub fn apply_note_metadata_patch(raw: &str, patch: &NoteMetadataPatch) -> String {
    let (mut meta, body) = split_note_metadata(raw);
    if let Some(mood_opt) = patch.mood {
        meta.mood = mood_opt.filter(|m| (1..=5).contains(m));
    }
    if let Some(pinned) = patch.pinned {
        meta.pinned = pinned;
    }
    if let Some(archived) = patch.archived {
        meta.archived = archived;
    }
    if let Some(locked) = patch.locked {
        meta.locked = locked;
    }
    if let Some(color_opt) = patch.color {
        meta.color = color_opt;
    }
    if let Some(tags) = &patch.tags {
        meta.tags.clear();
        for t in tags {
            push_unique_tag(&mut meta.tags, t);
        }
    }
    if let Some(add) = &patch.add_tag {
        push_unique_tag(&mut meta.tags, add);
    }
    if let Some(rem) = &patch.remove_tag
        && let Some(norm) = normalize_tag(rem)
    {
        meta.tags.retain(|t| t != &norm);
    }
    if let Some(w_opt) = &patch.weather {
        meta.weather = w_opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
    }
    if let Some(l_opt) = &patch.location {
        meta.location = l_opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
    }
    if let Some(r_opt) = &patch.reminder {
        meta.reminder = r_opt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
    }

    let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let mut frontmatter_lines = serialize_managed_lines(&meta);

    if let Some((existing_lines, _, _)) = split_raw_frontmatter(raw) {
        let mut skipping_tags_sublist = false;
        for line in existing_lines {
            let trimmed = line.trim();
            if skipping_tags_sublist {
                if trimmed.starts_with("- ") {
                    continue;
                }
                skipping_tags_sublist = false;
            }
            if is_managed_key_line(trimmed) {
                if trimmed.starts_with("tags:") && trimmed == "tags:" {
                    skipping_tags_sublist = true;
                }
                continue;
            }
            frontmatter_lines.push(line.to_owned());
        }
    }

    if frontmatter_lines.is_empty() {
        return body.to_owned();
    }
    format!(
        "---{eol}{}{eol}---{eol}{body}",
        frontmatter_lines.join(eol)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_metadata_roundtrips_with_crlf_unknown_keys_and_folio_meta() {
        let initial = "---\r\nmood: 4\r\ncustom_author: alice\r\n---\r\n# Morning\r\n\r\nHello world\r\n\r\n<!-- folio:meta {\"v\":1,\"styles\":[{\"s\":15,\"e\":20,\"b\":true}]} -->\r\n";

        let updated = apply_note_metadata_patch(
            initial,
            &NoteMetadataPatch {
                pinned: Some(true),
                color: Some(Some(NoteColor::Blue)),
                add_tag: Some("#Work".to_owned()),
                weather: Some(Some("Sunny 24°C".to_owned())),
                location: Some(Some("Home Desk".to_owned())),
                ..Default::default()
            },
        );
        let updated = apply_note_metadata_patch(
            &updated,
            &NoteMetadataPatch {
                add_tag: Some("journal".to_owned()),
                ..Default::default()
            },
        );

        assert!(updated.contains("\r\n"));
        assert!(updated.contains("custom_author: alice"));
        assert!(updated.contains("<!-- folio:meta {\"v\":1,\"styles\":[{\"s\":15,\"e\":20,\"b\":true}]} -->"));

        let (meta, body) = split_note_metadata(&updated);
        assert_eq!(meta.mood, Some(4));
        assert!(meta.pinned);
        assert!(!meta.archived);
        assert_eq!(meta.color, Some(NoteColor::Blue));
        assert_eq!(meta.tags, vec!["work".to_owned(), "journal".to_owned()]);
        assert_eq!(meta.weather.as_deref(), Some("Sunny 24°C"));
        assert_eq!(meta.location.as_deref(), Some("Home Desk"));
        assert!(body.starts_with("# Morning\r\n\r\nHello world"));

        // Clearing metadata leaves plain body + folio:meta when no unknown frontmatter remains.
        let plain = apply_note_metadata_patch(
            "# Note\n\nBody\n",
            &NoteMetadataPatch {
                pinned: Some(true),
                add_tag: Some("tmp".to_owned()),
                ..Default::default()
            },
        );
        let cleared = apply_note_metadata_patch(
            &plain,
            &NoteMetadataPatch {
                pinned: Some(false),
                remove_tag: Some("tmp".to_owned()),
                ..Default::default()
            },
        );
        assert_eq!(cleared, "# Note\n\nBody\n");
    }
}
