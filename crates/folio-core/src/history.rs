use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::metadata::split_note_metadata;
use crate::storage::error::StorageError;

pub const MAX_REVISIONS_PER_NOTE: usize = 25;
const HISTORY_REL_DIR: &str = ".folio/history";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryRevision {
    pub rev_id: String,
    pub created_at_epoch_secs: u64,
    pub byte_len: usize,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffHunk {
    pub old_start: usize,
    pub new_start: usize,
    pub lines: Vec<DiffLine>,
}

fn normalize_rel_path(rel_path: &str) -> Result<String, StorageError> {
    let trimmed = rel_path.trim().replace('\\', "/");
    let path = Path::new(&trimmed);
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(p) => parts.push(p.to_string_lossy().to_string()),
            Component::CurDir => {}
            _ => {
                return Err(StorageError::Sync(format!(
                    "invalid relative history path: {rel_path}"
                )));
            }
        }
    }
    if parts.is_empty() {
        return Err(StorageError::Sync("history path cannot be empty".into()));
    }
    Ok(parts.join("/"))
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn note_history_dir(sync_folder: &Path, rel_path: &str) -> Result<PathBuf, StorageError> {
    let norm = normalize_rel_path(rel_path)?;
    let stem = Path::new(&norm)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("note");
    let mut slug = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let prefix = if slug.is_empty() { "note" } else { slug };
    let short_prefix: String = prefix.chars().take(24).collect();
    let hash = fnv1a_64(norm.as_bytes());
    Ok(sync_folder
        .join(HISTORY_REL_DIR)
        .join(format!("{short_prefix}-{hash:016x}")))
}

fn safe_rev_id(rev_id: &str) -> Result<&str, StorageError> {
    let valid = !rev_id.is_empty()
        && rev_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return Err(StorageError::Sync(format!("invalid revision id: {rev_id}")));
    }
    Ok(rev_id)
}

fn summarize_revision(content: &str) -> String {
    let (_meta, body) = split_note_metadata(content);
    let line = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("<!--"))
        .unwrap_or("(empty note)");
    line.chars().take(72).collect()
}

fn next_rev_id(dir: &Path, now_epoch_secs: u64) -> String {
    for seq in 0..10_000u32 {
        let candidate = format!("{now_epoch_secs:012}-{seq:04}");
        if !dir.join(format!("{candidate}.json")).exists() {
            return candidate;
        }
    }
    format!("{now_epoch_secs:012}-extra")
}

pub fn record_revision(
    sync_folder: &Path,
    rel_path: &str,
    content: &str,
    now_epoch_secs: u64,
) -> Result<Option<HistoryRevision>, StorageError> {
    let dir = note_history_dir(sync_folder, rel_path)?;
    fs::create_dir_all(&dir)?;

    let existing = list_revisions(sync_folder, rel_path)?;
    if let Some(latest) = existing.first()
        && let Ok(latest_content) = fs::read_to_string(dir.join(format!("{}.md", latest.rev_id)))
        && latest_content == content
    {
        return Ok(None);
    }

    let rev_id = next_rev_id(&dir, now_epoch_secs);
    let rev = HistoryRevision {
        rev_id: rev_id.clone(),
        created_at_epoch_secs: now_epoch_secs,
        byte_len: content.len(),
        summary: summarize_revision(content),
    };
    let meta_json = serde_json::to_string_pretty(&rev)
        .map_err(|e| StorageError::Sync(format!("failed to serialize revision: {e}")))?;

    fs::write(dir.join(format!("{rev_id}.md")), content)?;
    fs::write(dir.join(format!("{rev_id}.json")), meta_json)?;

    let mut all = list_revisions(sync_folder, rel_path)?;
    if all.len() > MAX_REVISIONS_PER_NOTE {
        for stale in all.drain(MAX_REVISIONS_PER_NOTE..) {
            let _ = fs::remove_file(dir.join(format!("{}.md", stale.rev_id)));
            let _ = fs::remove_file(dir.join(format!("{}.json", stale.rev_id)));
        }
    }

    Ok(Some(rev))
}

pub fn list_revisions(
    sync_folder: &Path,
    rel_path: &str,
) -> Result<Vec<HistoryRevision>, StorageError> {
    let dir = note_history_dir(sync_folder, rel_path)?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut revisions = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read_to_string(&path)?;
        if let Ok(rev) = serde_json::from_str::<HistoryRevision>(&raw) {
            revisions.push(rev);
        }
    }
    revisions.sort_by(|a, b| {
        b.created_at_epoch_secs
            .cmp(&a.created_at_epoch_secs)
            .then_with(|| b.rev_id.cmp(&a.rev_id))
    });
    Ok(revisions)
}

pub fn read_revision(
    sync_folder: &Path,
    rel_path: &str,
    rev_id: &str,
) -> Result<String, StorageError> {
    let dir = note_history_dir(sync_folder, rel_path)?;
    let rev_id = safe_rev_id(rev_id)?;
    let md_path = dir.join(format!("{rev_id}.md"));
    fs::read_to_string(&md_path).map_err(|e| StorageError::from_io(&md_path, e))
}

pub fn diff_revisions(old_text: &str, new_text: &str) -> Vec<DiffHunk> {
    if old_text == new_text {
        return Vec::new();
    }
    let old_lines: Vec<&str> = old_text.lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();
    let n = old_lines.len();
    let m = new_lines.len();

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old_lines[i] == new_lines[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut raw_ops: Vec<DiffLine> = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if old_lines[i] == new_lines[j] {
            raw_ops.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: Some(i + 1),
                new_line: Some(j + 1),
                text: old_lines[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            raw_ops.push(DiffLine {
                kind: DiffLineKind::Removed,
                old_line: Some(i + 1),
                new_line: None,
                text: old_lines[i].to_string(),
            });
            i += 1;
        } else {
            raw_ops.push(DiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: Some(j + 1),
                text: new_lines[j].to_string(),
            });
            j += 1;
        }
    }
    while i < n {
        raw_ops.push(DiffLine {
            kind: DiffLineKind::Removed,
            old_line: Some(i + 1),
            new_line: None,
            text: old_lines[i].to_string(),
        });
        i += 1;
    }
    while j < m {
        raw_ops.push(DiffLine {
            kind: DiffLineKind::Added,
            old_line: None,
            new_line: Some(j + 1),
            text: new_lines[j].to_string(),
        });
        j += 1;
    }

    let changed_indices: Vec<usize> = raw_ops
        .iter()
        .enumerate()
        .filter_map(|(idx, line)| (line.kind != DiffLineKind::Context).then_some(idx))
        .collect();
    if changed_indices.is_empty() {
        return Vec::new();
    }

    const CONTEXT: usize = 2;
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for idx in changed_indices {
        let start = idx.saturating_sub(CONTEXT);
        let end = (idx + CONTEXT).min(raw_ops.len().saturating_sub(1));
        if let Some(last) = ranges.last_mut()
            && start <= last.1 + 1
        {
            last.1 = last.1.max(end);
            continue;
        }
        ranges.push((start, end));
    }

    ranges
        .into_iter()
        .map(|(start, end)| {
            let slice = raw_ops[start..=end].to_vec();
            let old_start = slice.iter().find_map(|l| l.old_line).unwrap_or(1);
            let new_start = slice.iter().find_map(|l| l.new_line).unwrap_or(1);
            DiffHunk {
                old_start,
                new_start,
                lines: slice,
            }
        })
        .collect()
}

pub fn restore_revision(
    sync_folder: &Path,
    rel_path: &str,
    rev_id: &str,
) -> Result<String, StorageError> {
    let norm = normalize_rel_path(rel_path)?;
    let content = read_revision(sync_folder, &norm, rev_id)?;
    let target = sync_folder.join(&norm);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, &content)?;
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn records_deduplicates_and_caps_revisions_at_25() {
        let dir = tempdir().unwrap();
        let sync = dir.path();

        let rev1 = record_revision(sync, "work/alpha.md", "# Alpha\nv1\n", 1_700_000_001)
            .unwrap()
            .expect("first snapshot should be saved");
        assert_eq!(rev1.created_at_epoch_secs, 1_700_000_001);

        // Identical save must not create duplicate snapshot
        let dup = record_revision(sync, "work/alpha.md", "# Alpha\nv1\n", 1_700_000_002).unwrap();
        assert!(dup.is_none());

        // Write 26 more distinct revisions -> total kept capped at 25 (newest retained)
        for idx in 2..=27 {
            let content = format!("# Alpha\nv{idx}\n");
            record_revision(
                sync,
                "work/alpha.md",
                &content,
                1_700_000_000 + idx as u64,
            )
            .unwrap()
            .expect("distinct snapshot should save");
        }

        let revs = list_revisions(sync, "work/alpha.md").unwrap();
        assert_eq!(revs.len(), MAX_REVISIONS_PER_NOTE);
        assert_eq!(revs[0].created_at_epoch_secs, 1_700_000_027);
        assert_eq!(revs.last().unwrap().created_at_epoch_secs, 1_700_000_003);
    }

    #[test]
    fn computes_line_diff_hunks_and_restores_snapshot() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        let note_path = sync.join("notes/daily.md");
        std::fs::create_dir_all(note_path.parent().unwrap()).unwrap();

        let v1 = "# Daily\nline one\nline two\nline three";
        let v2 = "# Daily\nline one\nline TWO edited\nline three\nline four added";
        std::fs::write(&note_path, v2).unwrap();

        let rev1 = record_revision(sync, "notes/daily.md", v1, 1_700_001_000)
            .unwrap()
            .unwrap();
        record_revision(sync, "notes/daily.md", v2, 1_700_001_100)
            .unwrap()
            .unwrap();

        let hunks = diff_revisions(v1, v2);
        assert_eq!(hunks.len(), 1);
        let lines = &hunks[0].lines;
        assert!(lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Removed && l.text == "line two"));
        assert!(lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text == "line TWO edited"));
        assert!(lines
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.text == "line four added"));
        assert!(diff_revisions(v2, v2).is_empty());

        let restored = restore_revision(sync, "notes/daily.md", &rev1.rev_id).unwrap();
        assert_eq!(restored, v1);
        assert_eq!(std::fs::read_to_string(&note_path).unwrap(), v1);
    }
}
