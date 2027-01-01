use crate::index::WorkspaceIndex;
use crate::metadata::split_note_metadata;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLinkRef {
    pub raw: String,
    pub target: String,
    pub alias: Option<String>,
    pub line_number: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedWikiLink {
    pub link: WikiLinkRef,
    pub resolved_rel_path: Option<String>,
    pub resolved_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacklinkHit {
    pub source_rel_path: String,
    pub source_title: String,
    pub line_number: usize,
    pub snippet: String,
}

fn trim_snippet(line: &str) -> String {
    let trimmed = line.trim();
    let chars: String = trimmed.chars().take(120).collect();
    if trimmed.chars().count() > 120 {
        format!("{chars}…")
    } else {
        chars
    }
}

pub fn extract_wikilinks(body: &str) -> Vec<WikiLinkRef> {
    let (_meta, visible_body) = split_note_metadata(body);
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut fence_marker = "";

    for (idx, line) in visible_body.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(marker) = ["```", "~~~"].iter().copied().find(|m| trimmed.starts_with(m)) {
            if !in_fence {
                in_fence = true;
                fence_marker = marker;
                continue;
            } else if trimmed.starts_with(fence_marker) {
                in_fence = false;
                fence_marker = "";
                continue;
            }
        }
        if in_fence {
            continue;
        }

        let bytes = line.as_bytes();
        let mut i = 0;
        let mut in_inline_code = false;
        while i < bytes.len() {
            if bytes[i] == b'`' {
                in_inline_code = !in_inline_code;
                i += 1;
                continue;
            }
            if !in_inline_code
                && i + 1 < bytes.len()
                && bytes[i] == b'['
                && bytes[i + 1] == b'['
                && let Some(rel_end) = line[i + 2..].find("]]")
            {
                let inner = &line[i + 2..i + 2 + rel_end];
                let raw = line[i..i + 4 + rel_end].to_string();
                if !inner.contains('\n') && !inner.contains('[') {
                    let (target_raw, alias_raw) = match inner.split_once('|') {
                        Some((t, a)) => (t.trim(), Some(a.trim())),
                        None => (inner.trim(), None),
                    };
                    if !target_raw.is_empty() {
                        out.push(WikiLinkRef {
                            raw,
                            target: target_raw.to_string(),
                            alias: alias_raw
                                .filter(|a| !a.is_empty())
                                .map(ToOwned::to_owned),
                            line_number: idx + 1,
                            snippet: trim_snippet(line),
                        });
                    }
                }
                i = i + 4 + rel_end;
                continue;
            }
            i += 1;
        }
    }

    out
}

fn normalize_link_key(raw: &str) -> String {
    let slash = raw.trim().replace('\\', "/");
    let no_dot = slash.strip_prefix("./").unwrap_or(&slash);
    let lower = no_dot.to_ascii_lowercase();
    if let Some(s) = lower.strip_suffix(".markdown") {
        s.to_string()
    } else if let Some(s) = lower.strip_suffix(".md") {
        s.to_string()
    } else {
        lower
    }
}

fn find_entry_by_rel_path<'a>(
    index: &'a WorkspaceIndex,
    rel_path: &str,
) -> Option<&'a crate::index::NoteCardSummary> {
    let norm = rel_path.trim().replace('\\', "/");
    index
        .entries
        .iter()
        .find(|e| e.relative_path.replace('\\', "/").eq_ignore_ascii_case(&norm))
}

fn resolve_entry<'a>(
    index: &'a WorkspaceIndex,
    target: &str,
) -> Option<&'a crate::index::NoteCardSummary> {
    let needle = normalize_link_key(target);
    if needle.is_empty() {
        return None;
    }

    if let Some(found) = index
        .entries
        .iter()
        .find(|e| normalize_link_key(&e.relative_path) == needle)
    {
        return Some(found);
    }

    if let Some(found) = index
        .entries
        .iter()
        .find(|e| e.title.trim().to_ascii_lowercase() == needle)
    {
        return Some(found);
    }

    index.entries.iter().find(|e| {
        let stem = std::path::Path::new(&e.relative_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        stem.trim().to_ascii_lowercase() == needle
    })
}

pub fn resolve_wikilink_target(index: &WorkspaceIndex, target: &str) -> Option<String> {
    resolve_entry(index, target).map(|e| e.relative_path.replace('\\', "/"))
}

impl WorkspaceIndex {
    pub fn outbound_links(&self, rel_path: &str) -> Vec<ResolvedWikiLink> {
        let Some(entry) = find_entry_by_rel_path(self, rel_path) else {
            return Vec::new();
        };
        let Ok(raw) = std::fs::read_to_string(&entry.path) else {
            return Vec::new();
        };
        extract_wikilinks(&raw)
            .into_iter()
            .map(|link| {
                let target_entry = resolve_entry(self, &link.target);
                ResolvedWikiLink {
                    link,
                    resolved_rel_path: target_entry.map(|e| e.relative_path.replace('\\', "/")),
                    resolved_title: target_entry.map(|e| e.title.clone()),
                }
            })
            .collect()
    }

    pub fn backlinks_for(&self, target_rel_path: &str) -> Vec<BacklinkHit> {
        let Some(target_entry) = find_entry_by_rel_path(self, target_rel_path) else {
            return Vec::new();
        };
        let target_norm = target_entry.relative_path.replace('\\', "/");
        let mut hits = Vec::new();

        for source in &self.entries {
            let source_norm = source.relative_path.replace('\\', "/");
            if source_norm.eq_ignore_ascii_case(&target_norm) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&source.path) else {
                continue;
            };
            for link in extract_wikilinks(&raw) {
                if let Some(resolved) = resolve_entry(self, &link.target)
                    && resolved
                        .relative_path
                        .replace('\\', "/")
                        .eq_ignore_ascii_case(&target_norm)
                {
                    hits.push(BacklinkHit {
                        source_rel_path: source_norm.clone(),
                        source_title: source.title.clone(),
                        line_number: link.line_number,
                        snippet: link.snippet,
                    });
                }
            }
        }

        hits.sort_by(|a, b| {
            a.source_rel_path
                .cmp(&b.source_rel_path)
                .then_with(|| a.line_number.cmp(&b.line_number))
        });
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn extracts_wikilinks_ignoring_fenced_and_inline_code() {
        let md = "\
# Daily Log
Met with [[Project Roadmap]] and read [[work/sprint-notes|Sprint Notes]].
Do not index `[[Inline Code Link]]` here.
```rust
let fake = \"[[Fenced Code Link]]\";
```
Follow up with [[Daily/2027-01-01]] and [[]].";

        let links = extract_wikilinks(md);
        assert_eq!(links.len(), 3);
        assert_eq!(links[0].target, "Project Roadmap");
        assert_eq!(links[0].alias, None);
        assert_eq!(links[0].line_number, 2);

        assert_eq!(links[1].target, "work/sprint-notes");
        assert_eq!(links[1].alias.as_deref(), Some("Sprint Notes"));
        assert_eq!(links[1].line_number, 2);

        assert_eq!(links[2].target, "Daily/2027-01-01");
        assert_eq!(links[2].line_number, 7);
    }

    #[test]
    fn resolves_targets_case_insensitively_and_collects_inbound_backlinks() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        std::fs::create_dir_all(sync.join("work")).unwrap();
        std::fs::write(
            sync.join("work/sprint-notes.md"),
            "# Sprint Notes\nDiscussed [[project roadmap|Roadmap]] and [[Missing Note]].\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("Project Roadmap.md"),
            "# Project Roadmap\nTarget overview.\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("daily.md"),
            "# Daily\nReviewed [[work/sprint-notes]] then [[Project Roadmap]].\n",
        )
        .unwrap();

        let index = WorkspaceIndex::scan(sync, &[]);
        assert_eq!(
            resolve_wikilink_target(&index, "project roadmap").as_deref(),
            Some("Project Roadmap.md")
        );
        assert_eq!(
            resolve_wikilink_target(&index, "work/sprint-notes").as_deref(),
            Some("work/sprint-notes.md")
        );
        assert_eq!(resolve_wikilink_target(&index, "Missing Note"), None);

        let outbound = index.outbound_links("work/sprint-notes.md");
        assert_eq!(outbound.len(), 2);
        assert_eq!(
            outbound[0].resolved_rel_path.as_deref(),
            Some("Project Roadmap.md")
        );
        assert_eq!(outbound[1].resolved_rel_path, None);

        let backlinks = index.backlinks_for("Project Roadmap.md");
        assert_eq!(backlinks.len(), 2);
        assert_eq!(backlinks[0].source_rel_path, "daily.md");
        assert_eq!(backlinks[1].source_rel_path, "work/sprint-notes.md");
    }
}
