use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::storage::config_store::{DEFAULT_FAVORITE_CATEGORY, FavoriteCategory};
use crate::storage::error::StorageError;
use crate::storage::file_io::{LoadedFile, ensure_markdown_extension, read_note, write_note};
use crate::storage::git_sync::is_markdown_path;
use crate::storage::platform::canonical_path_key;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidebarScan {
    pub folders: Vec<String>,
    pub notes: Vec<SidebarNoteEntry>,
}

fn relative_unix_path(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root)
        .ok()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
}

fn sanitize_relative_path(raw: &str) -> Result<PathBuf, StorageError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(StorageError::Sync("name cannot be empty".to_owned()));
    }
    let rel = Path::new(trimmed);
    if rel.is_absolute()
        || rel.components().any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(StorageError::Sync("invalid relative folder or file path".to_owned()));
    }
    Ok(rel.to_path_buf())
}

pub fn scan_sync_folder_contents(sync_folder: &Path) -> SidebarScan {
    let mut scan = SidebarScan::default();
    if sync_folder.is_dir() {
        collect_markdown_recursive(sync_folder, sync_folder, &mut scan);
    }
    scan.folders.sort();
    scan.folders.dedup();
    scan.notes
        .sort_by(|a, b| a.folder.cmp(&b.folder).then_with(|| a.title.cmp(&b.title)));
    scan
}

pub fn create_folder_in_sync(
    sync_folder: &Path,
    relative_folder: &str,
) -> Result<PathBuf, StorageError> {
    let rel = sanitize_relative_path(relative_folder)?;
    let target = sync_folder.join(rel);
    std::fs::create_dir_all(&target).map_err(|e| StorageError::from_io(&target, e))?;
    Ok(canonical_path_key(&target))
}

pub fn create_regular_note_in_folder(
    folder: &Path,
    note_name: &str,
) -> Result<LoadedFile, StorageError> {
    let rel = sanitize_relative_path(note_name)?;
    let path = ensure_markdown_extension(folder.join(rel));
    if !path.exists() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Note");
        let seed = format!("# {stem}\n\n");
        write_note(&path, &seed, None, false)?;
    }
    read_note(&path)
}

pub fn create_favorite_category(categories: &mut Vec<FavoriteCategory>, name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || categories
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(trimmed))
    {
        return false;
    }
    categories.push(FavoriteCategory {
        name: trimmed.to_owned(),
        notes: Vec::new(),
    });
    true
}

pub fn toggle_favorite_in_category(
    categories: &mut Vec<FavoriteCategory>,
    category_name: Option<&str>,
    path: &Path,
) -> bool {
    let target_name = category_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_FAVORITE_CATEGORY);
    let key = canonical_path_key(path);

    let idx = if let Some(pos) = categories
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(target_name))
    {
        pos
    } else {
        categories.push(FavoriteCategory {
            name: target_name.to_owned(),
            notes: Vec::new(),
        });
        categories.len() - 1
    };

    toggle_favorite(&mut categories[idx].notes, &key)
}

pub fn is_favorited_anywhere(categories: &[FavoriteCategory], path: &Path) -> bool {
    let key = canonical_path_key(path);
    categories
        .iter()
        .any(|c| c.notes.iter().any(|p| canonical_path_key(p) == key))
}

pub fn categories_for_note(categories: &[FavoriteCategory], path: &Path) -> Vec<String> {
    let key = canonical_path_key(path);
    categories
        .iter()
        .filter(|c| c.notes.iter().any(|p| canonical_path_key(p) == key))
        .map(|c| c.name.clone())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarNoteEntry {
    pub path: PathBuf,
    pub title: String,
    pub folder: Option<String>,
}

fn collect_markdown_recursive(root: &Path, dir: &Path, out: &mut SidebarScan) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if let Some(rel_folder) = relative_unix_path(root, &path) {
                out.folders.push(rel_folder);
            }
            collect_markdown_recursive(root, &path, out);
        } else if path.is_file() && is_markdown_path(&path) {
            let rel_parent = path.parent().and_then(|p| relative_unix_path(root, p));
            let title = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled.md")
                .to_owned();
            out.notes.push(SidebarNoteEntry {
                path: canonical_path_key(&path),
                title,
                folder: rel_parent,
            });
        }
    }
}

pub fn scan_sync_folder(sync_folder: &Path) -> Vec<SidebarNoteEntry> {
    scan_sync_folder_contents(sync_folder).notes
}

pub fn search_notes(
    entries: &[SidebarNoteEntry],
    open_notes: &[(PathBuf, String, String)],
    query: &str,
) -> Vec<SidebarNoteEntry> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return entries.to_vec();
    }

    let mut open_text_by_path: HashMap<PathBuf, String> = HashMap::new();
    let mut all_entries: Vec<SidebarNoteEntry> = entries.to_vec();
    let mut seen: std::collections::HashSet<PathBuf> = entries
        .iter()
        .map(|e| canonical_path_key(&e.path))
        .collect();

    for (path, title, text) in open_notes {
        let key = canonical_path_key(path);
        open_text_by_path.insert(key.clone(), text.clone());
        if seen.insert(key.clone()) {
            all_entries.push(SidebarNoteEntry {
                path: key,
                title: title.clone(),
                folder: None,
            });
        }
    }

    all_entries
        .into_iter()
        .filter(|entry| {
            if entry.title.to_ascii_lowercase().contains(&q)
                || entry
                    .folder
                    .as_ref()
                    .is_some_and(|f| f.to_ascii_lowercase().contains(&q))
            {
                return true;
            }
            let key = canonical_path_key(&entry.path);
            if let Some(in_mem) = open_text_by_path.get(&key) {
                return in_mem.to_ascii_lowercase().contains(&q);
            }
            std::fs::read_to_string(&entry.path)
                .map(|text| text.to_ascii_lowercase().contains(&q))
                .unwrap_or(false)
        })
        .collect()
}

pub fn toggle_favorite(favorites: &mut Vec<PathBuf>, path: &Path) -> bool {
    let key = canonical_path_key(path);
    if let Some(pos) = favorites.iter().position(|p| canonical_path_key(p) == key) {
        favorites.remove(pos);
        false
    } else {
        favorites.push(key);
        true
    }
}

pub fn is_favorite(favorites: &[PathBuf], path: &Path) -> bool {
    let key = canonical_path_key(path);
    favorites.iter().any(|p| canonical_path_key(p) == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scans_markdown_notes_searches_content_and_toggles_favorites() {
        let dir = tempfile::tempdir().unwrap();
        let sync_dir = dir.path();
        fs::create_dir_all(sync_dir.join(".git")).unwrap();
        fs::create_dir_all(sync_dir.join("work")).unwrap();
        fs::write(sync_dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(sync_dir.join("alpha.md"), "# Alpha\nDaily tasks\n").unwrap();
        fs::write(sync_dir.join("work/roadmap.markdown"), "Ship sidebar search\n").unwrap();
        fs::write(sync_dir.join("photo.png"), [1, 2, 3]).unwrap();

        let entries = scan_sync_folder(sync_dir);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "alpha.md");
        assert_eq!(entries[0].folder, None);
        assert_eq!(entries[1].title, "roadmap.markdown");
        assert_eq!(entries[1].folder.as_deref(), Some("work"));

        // Content search matches roadmap.markdown
        let by_content = search_notes(&entries, &[], "sidebar");
        assert_eq!(by_content.len(), 1);
        assert_eq!(by_content[0].title, "roadmap.markdown");

        // Filename search matches alpha.md
        let by_name = search_notes(&entries, &[], "ALPHA");
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].title, "alpha.md");

        // Favorites toggle
        let mut favs = Vec::new();
        let note_path = sync_dir.join("alpha.md");
        assert!(toggle_favorite(&mut favs, &note_path));
        assert!(is_favorite(&favs, &note_path));
        assert!(!toggle_favorite(&mut favs, &note_path));
        assert!(!is_favorite(&favs, &note_path));
    }

    #[test]
    fn creates_folders_regular_notes_and_manages_favorite_categories() {
        let dir = tempfile::tempdir().unwrap();
        let sync_dir = dir.path();

        let created_dir = create_folder_in_sync(sync_dir, "projects/alpha").unwrap();
        assert!(created_dir.is_dir());

        let scan1 = scan_sync_folder_contents(sync_dir);
        assert!(scan1.folders.contains(&"projects".to_owned()));
        assert!(scan1.folders.contains(&"projects/alpha".to_owned()));

        let note = create_regular_note_in_folder(&created_dir, "spec").unwrap();
        assert_eq!(note.path.file_name().unwrap(), "spec.md");
        assert!(note.raw_text.starts_with("# spec"));

        let scan2 = scan_sync_folder_contents(sync_dir);
        assert_eq!(scan2.notes.len(), 1);
        assert_eq!(scan2.notes[0].folder.as_deref(), Some("projects/alpha"));

        let mut cats: Vec<FavoriteCategory> = Vec::new();
        // No custom categories yet -> adds to Default automatically
        assert!(toggle_favorite_in_category(&mut cats, None, &note.path));
        assert_eq!(categories_for_note(&cats, &note.path), vec!["Default"]);
        assert!(is_favorited_anywhere(&cats, &note.path));

        assert!(create_favorite_category(&mut cats, "Work"));
        assert!(!create_favorite_category(&mut cats, "work")); // duplicate ignored
        assert!(toggle_favorite_in_category(&mut cats, Some("Work"), &note.path));
        assert_eq!(
            categories_for_note(&cats, &note.path),
            vec!["Default", "Work"]
        );

        // Toggle off in Default
        assert!(!toggle_favorite_in_category(&mut cats, None, &note.path));
        assert_eq!(categories_for_note(&cats, &note.path), vec!["Work"]);
    }
}
