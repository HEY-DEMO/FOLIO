use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::metadata::split_note_metadata;
use crate::storage::assets::delete_unreferenced_assets_for_markdowns;
use crate::storage::error::StorageError;

pub const DEFAULT_TRASH_RETENTION_DAYS: u64 = 30;
const TRASH_REL_DIR: &str = ".folio/trash";
const META_FILE: &str = "meta.json";
const NOTE_PAYLOAD_FILE: &str = "payload.md";
const FOLDER_PAYLOAD_DIR: &str = "payload";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashKind {
    Note,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashItem {
    pub id: String,
    pub kind: TrashKind,
    pub original_rel_path: String,
    pub title: String,
    pub deleted_at_epoch_secs: u64,
}

fn trash_root(sync_folder: &Path) -> PathBuf {
    sync_folder.join(TRASH_REL_DIR)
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
                    "invalid relative trash path: {rel_path}"
                )));
            }
        }
    }
    if parts.is_empty() {
        return Err(StorageError::Sync("trash path cannot be empty".into()));
    }
    Ok(parts.join("/"))
}

fn sanitize_stem(rel_path: &str) -> String {
    let stem = Path::new(rel_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("item");
    let mut out = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "item".into()
    } else {
        trimmed.chars().take(32).collect()
    }
}

fn derive_note_title(path: &Path, raw: &str) -> String {
    let (_meta, body) = split_note_metadata(raw);
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("# ") {
            let h = heading.trim();
            if !h.is_empty() {
                return h.to_string();
            }
        } else if !trimmed.is_empty() {
            break;
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

fn allocate_trash_entry_dir(trash_dir: &Path, rel_path: &str, now_epoch_secs: u64) -> String {
    let stem = sanitize_stem(rel_path);
    for idx in 0..10_000u32 {
        let candidate = if idx == 0 {
            format!("{now_epoch_secs}-{stem}")
        } else {
            format!("{now_epoch_secs}-{idx}-{stem}")
        };
        if !trash_dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{now_epoch_secs}-{stem}-extra")
}

pub fn move_to_trash(
    sync_folder: &Path,
    rel_path: &str,
    now_epoch_secs: u64,
) -> Result<TrashItem, StorageError> {
    let norm_rel = normalize_rel_path(rel_path)?;
    let source = sync_folder.join(&norm_rel);
    if !source.exists() {
        return Err(StorageError::NotFound(source));
    }

    let trash_dir = trash_root(sync_folder);
    fs::create_dir_all(&trash_dir)?;

    let id = allocate_trash_entry_dir(&trash_dir, &norm_rel, now_epoch_secs);
    let entry_dir = trash_dir.join(&id);
    fs::create_dir_all(&entry_dir)?;

    let (kind, title) = if source.is_dir() {
        let dest = entry_dir.join(FOLDER_PAYLOAD_DIR);
        fs::rename(&source, &dest).map_err(|e| StorageError::from_io(&source, e))?;
        let name = Path::new(&norm_rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Folder")
            .to_string();
        (TrashKind::Folder, name)
    } else {
        let raw = fs::read_to_string(&source).map_err(|e| StorageError::from_io(&source, e))?;
        let title = derive_note_title(&source, &raw);
        let dest = entry_dir.join(NOTE_PAYLOAD_FILE);
        fs::rename(&source, &dest).map_err(|e| StorageError::from_io(&source, e))?;
        (TrashKind::Note, title)
    };

    let item = TrashItem {
        id,
        kind,
        original_rel_path: norm_rel,
        title,
        deleted_at_epoch_secs: now_epoch_secs,
    };
    let meta_json = serde_json::to_string_pretty(&item)
        .map_err(|e| StorageError::Sync(format!("failed to serialize trash item: {e}")))?;
    fs::write(entry_dir.join(META_FILE), meta_json)?;
    Ok(item)
}

pub fn list_trash(sync_folder: &Path) -> Result<Vec<TrashItem>, StorageError> {
    let trash_dir = trash_root(sync_folder);
    if !trash_dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&trash_dir)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        let meta_path = entry.path().join(META_FILE);
        if !meta_path.is_file() {
            continue;
        }
        let raw = fs::read_to_string(&meta_path)?;
        if let Ok(item) = serde_json::from_str::<TrashItem>(&raw) {
            items.push(item);
        }
    }
    items.sort_by(|a, b| {
        b.deleted_at_epoch_secs
            .cmp(&a.deleted_at_epoch_secs)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(items)
}

fn collision_safe_restore_target(sync_folder: &Path, rel_path: &str) -> PathBuf {
    let desired = sync_folder.join(rel_path);
    if !desired.exists() {
        return desired;
    }
    let parent = desired.parent().unwrap_or(sync_folder);
    let stem = desired
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("restored");
    let ext = desired.extension().and_then(|s| s.to_str());
    for idx in 1..10_000u32 {
        let candidate_name = match ext {
            Some(ext) if !ext.is_empty() => format!("{stem} (restored {idx}).{ext}"),
            _ => format!("{stem} (restored {idx})"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    desired
}

pub fn restore_from_trash(sync_folder: &Path, trash_id: &str) -> Result<PathBuf, StorageError> {
    let entry_dir = safe_trash_entry_dir(sync_folder, trash_id)?;
    let meta_path = entry_dir.join(META_FILE);
    if !meta_path.is_file() {
        return Err(StorageError::NotFound(meta_path));
    }
    let item: TrashItem = serde_json::from_str(&fs::read_to_string(&meta_path)?)
        .map_err(|e| StorageError::Sync(format!("invalid trash metadata: {e}")))?;

    let target = collision_safe_restore_target(sync_folder, &item.original_rel_path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }

    let payload = match item.kind {
        TrashKind::Note => entry_dir.join(NOTE_PAYLOAD_FILE),
        TrashKind::Folder => entry_dir.join(FOLDER_PAYLOAD_DIR),
    };
    if !payload.exists() {
        return Err(StorageError::NotFound(payload));
    }
    fs::rename(&payload, &target).map_err(|e| StorageError::from_io(&payload, e))?;
    fs::remove_dir_all(&entry_dir)?;
    Ok(target)
}

fn safe_trash_entry_dir(sync_folder: &Path, trash_id: &str) -> Result<PathBuf, StorageError> {
    let mut comps = Path::new(trash_id).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(trash_root(sync_folder).join(trash_id)),
        _ => Err(StorageError::Sync(format!("invalid trash id: {trash_id}"))),
    }
}

fn collect_trashed_markdowns(entry_dir: &Path, out: &mut Vec<(String, Option<PathBuf>)>) {
    let note_payload = entry_dir.join(NOTE_PAYLOAD_FILE);
    if note_payload.is_file() {
        if let Ok(raw) = fs::read_to_string(&note_payload) {
            out.push((raw, None));
        }
        return;
    }
    let folder_payload = entry_dir.join(FOLDER_PAYLOAD_DIR);
    if folder_payload.is_dir() {
        fn walk(dir: &Path, acc: &mut Vec<(String, Option<PathBuf>)>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    walk(&p, acc);
                } else if p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
                    && let Ok(raw) = fs::read_to_string(&p)
                {
                    acc.push((raw, None));
                }
            }
        }
        walk(&folder_payload, out);
    }
}

pub fn delete_forever(sync_folder: &Path, trash_id: &str) -> Result<(), StorageError> {
    let entry_dir = safe_trash_entry_dir(sync_folder, trash_id)?;
    if !entry_dir.exists() {
        return Err(StorageError::NotFound(entry_dir));
    }
    let mut candidate_markdowns = Vec::new();
    collect_trashed_markdowns(&entry_dir, &mut candidate_markdowns);
    fs::remove_dir_all(&entry_dir)?;
    if !candidate_markdowns.is_empty() {
        let _ = delete_unreferenced_assets_for_markdowns(sync_folder, &candidate_markdowns);
    }
    Ok(())
}

pub fn empty_trash(sync_folder: &Path) -> Result<usize, StorageError> {
    let items = list_trash(sync_folder)?;
    let count = items.len();
    for item in items {
        delete_forever(sync_folder, &item.id)?;
    }
    Ok(count)
}

pub fn purge_expired_trash(
    sync_folder: &Path,
    now_epoch_secs: u64,
    retention_days: u64,
) -> Result<usize, StorageError> {
    let max_age_secs = retention_days.saturating_mul(86_400);
    let mut purged = 0;
    for item in list_trash(sync_folder)? {
        if now_epoch_secs.saturating_sub(item.deleted_at_epoch_secs) >= max_age_secs {
            delete_forever(sync_folder, &item.id)?;
            purged += 1;
        }
    }
    Ok(purged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn moves_note_to_trash_lists_it_and_restores_to_original_path() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        let note = sync.join("work/alpha.md");
        std::fs::create_dir_all(note.parent().unwrap()).unwrap();
        std::fs::write(&note, "# Alpha\n\nSecret draft").unwrap();

        let item = move_to_trash(sync, "work/alpha.md", 1_700_000_100).unwrap();
        assert_eq!(item.kind, TrashKind::Note);
        assert_eq!(item.original_rel_path, "work/alpha.md");
        assert_eq!(item.title, "Alpha");
        assert!(!note.exists());

        let listed = list_trash(sync).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, item.id);

        let restored_path = restore_from_trash(sync, &item.id).unwrap();
        assert_eq!(restored_path, note);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "# Alpha\n\nSecret draft");
        assert!(list_trash(sync).unwrap().is_empty());
    }

    #[test]
    fn restores_with_collision_suffix_and_supports_folders() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        let folder = sync.join("projects/ideas");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("roadmap.md"), "# Roadmap\n").unwrap();

        let folder_item = move_to_trash(sync, "projects/ideas", 1_700_000_200).unwrap();
        assert_eq!(folder_item.kind, TrashKind::Folder);
        assert!(!folder.exists());

        // Re-create a file at the original path before restoring the note
        let note = sync.join("note.md");
        std::fs::write(&note, "old copy").unwrap();
        let note_item = move_to_trash(sync, "note.md", 1_700_000_201).unwrap();
        std::fs::write(&note, "new replacement").unwrap();

        let restored_note = restore_from_trash(sync, &note_item.id).unwrap();
        assert_eq!(restored_note, sync.join("note (restored 1).md"));
        assert_eq!(std::fs::read_to_string(&restored_note).unwrap(), "old copy");
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "new replacement");

        let restored_folder = restore_from_trash(sync, &folder_item.id).unwrap();
        assert_eq!(restored_folder, folder);
        assert_eq!(
            std::fs::read_to_string(folder.join("roadmap.md")).unwrap(),
            "# Roadmap\n"
        );
    }

    #[test]
    fn deletes_forever_empties_and_purges_expired_trash() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        std::fs::write(sync.join("old.md"), "old").unwrap();
        std::fs::write(sync.join("recent.md"), "recent").unwrap();
        std::fs::write(sync.join("manual.md"), "manual").unwrap();

        let old_ts = 1_700_000_000;
        let now = old_ts + 31 * 86_400; // 31 days later

        let old_item = move_to_trash(sync, "old.md", old_ts).unwrap();
        let recent_item = move_to_trash(sync, "recent.md", now - 2 * 86_400).unwrap();
        let manual_item = move_to_trash(sync, "manual.md", now - 86_400).unwrap();

        delete_forever(sync, &manual_item.id).unwrap();
        let after_delete = list_trash(sync).unwrap();
        assert_eq!(after_delete.len(), 2);

        let purged = purge_expired_trash(sync, now, DEFAULT_TRASH_RETENTION_DAYS).unwrap();
        assert_eq!(purged, 1);
        let remaining = list_trash(sync).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, recent_item.id);
        assert!(!trash_root(sync).join(&old_item.id).exists());

        let emptied = empty_trash(sync).unwrap();
        assert_eq!(emptied, 1);
        assert!(list_trash(sync).unwrap().is_empty());
    }
}
