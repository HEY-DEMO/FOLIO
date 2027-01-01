use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::core::markdown::{DocBlock, parse_rich_blocks, split_folio_meta};
use crate::metadata::{NoteColor, normalize_tag, split_note_metadata};
use crate::sidebar::is_favorited_anywhere;
use crate::storage::config_store::FavoriteCategory;
use crate::storage::git_sync::is_markdown_path;
use crate::storage::platform::canonical_path_key;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteListScope {
    #[default]
    AllNotes,
    Journals,
    Favorites,
    Archive,
    Tag(String),
    Color(NoteColor),
    Folder(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteSortOrder {
    #[default]
    UpdatedDesc,
    CreatedDesc,
    TitleAsc,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NoteListFilter {
    pub scope: NoteListScope,
    pub search_query: String,
    pub sort: NoteSortOrder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteCardSummary {
    pub path: PathBuf,
    pub relative_path: String,
    pub folder: Option<String>,
    pub title: String,
    pub snippet: String,
    pub is_journal: bool,
    pub journal_date: Option<String>,
    pub mood: Option<u8>,
    pub is_favorited: bool,
    pub has_memory_images: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub color: Option<NoteColor>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub weather: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub reminder: Option<String>,
    pub word_count: usize,
    pub created_ms: u64,
    pub updated_ms: u64,
    #[serde(default)]
    pub search_blob: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeatmapDay {
    pub date: String,
    pub day_of_month: u32,
    pub has_journal: bool,
    pub note_count: usize,
    pub mood: Option<u8>,
    pub activity_level: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthHeatmap {
    pub year: i32,
    pub month: u32,
    /// 0 = Sunday .. 6 = Saturday leading padding before the 1st.
    pub first_weekday_sun0: u8,
    pub days: Vec<HeatmapDay>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceIndex {
    #[serde(default)]
    pub root: Option<PathBuf>,
    pub entries: Vec<NoteCardSummary>,
}

impl WorkspaceIndex {
    pub fn scan(sync_folder: &Path, favorite_categories: &[FavoriteCategory]) -> Self {
        let root = canonical_path_key(sync_folder);
        let mut entries = Vec::new();
        if root.is_dir() {
            scan_dir_recursive(&root, &root, favorite_categories, &mut entries);
        }
        Self {
            root: Some(root),
            entries,
        }
    }

    pub fn load_or_scan(
        sync_folder: &Path,
        favorite_categories: &[FavoriteCategory],
        cache_path: &Path,
    ) -> Self {
        let root = canonical_path_key(sync_folder);
        if let Ok(raw) = std::fs::read_to_string(cache_path)
            && let Ok(cached) = serde_json::from_str::<WorkspaceIndex>(&raw)
            && cached.root.as_ref() == Some(&root)
        {
            return cached;
        }
        let fresh = Self::scan(&root, favorite_categories);
        let _ = fresh.save_cache(cache_path);
        fresh
    }

    pub fn save_cache(&self, cache_path: &Path) -> Result<(), String> {
        if let Some(parent) = cache_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(cache_path, json).map_err(|e| e.to_string())
    }

    pub fn upsert_note(
        &mut self,
        sync_folder: &Path,
        note_path: &Path,
        favorite_categories: &[FavoriteCategory],
    ) {
        let root = canonical_path_key(sync_folder);
        let canon = canonical_path_key(note_path);
        self.entries.retain(|e| e.path != canon);
        if let Some(card) = build_card(&root, &canon, favorite_categories) {
            self.entries.push(card);
        }
    }

    pub fn remove_note(&mut self, note_path: &Path) {
        let canon = canonical_path_key(note_path);
        self.entries.retain(|e| e.path != canon);
    }

    pub fn query(&self, filter: &NoteListFilter) -> Vec<NoteCardSummary> {
        let query = filter.search_query.trim().to_ascii_lowercase();
        let mut out: Vec<NoteCardSummary> = self
            .entries
            .iter()
            .filter(|e| matches_scope(e, &filter.scope))
            .filter(|e| {
                query.is_empty()
                    || e.title.to_ascii_lowercase().contains(&query)
                    || e.relative_path.to_ascii_lowercase().contains(&query)
                    || e.snippet.to_ascii_lowercase().contains(&query)
                    || e.search_blob.contains(&query)
            })
            .cloned()
            .collect();

        match filter.sort {
            NoteSortOrder::UpdatedDesc => out.sort_by(|a, b| {
                b.pinned
                    .cmp(&a.pinned)
                    .then_with(|| b.updated_ms.cmp(&a.updated_ms))
                    .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
            }),
            NoteSortOrder::CreatedDesc => out.sort_by(|a, b| {
                b.pinned
                    .cmp(&a.pinned)
                    .then_with(|| b.created_ms.cmp(&a.created_ms))
                    .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
            }),
            NoteSortOrder::TitleAsc => out.sort_by(|a, b| {
                b.pinned
                    .cmp(&a.pinned)
                    .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
                    .then_with(|| a.relative_path.cmp(&b.relative_path))
            }),
        }
        out
    }

    pub fn all_tags(&self) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for entry in &self.entries {
            if entry.archived {
                continue;
            }
            for tag in &entry.tags {
                *counts.entry(tag.clone()).or_insert(0) += 1;
            }
        }
        let mut list: Vec<(String, usize)> = counts.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list
    }

    pub fn all_colors(&self) -> Vec<(NoteColor, usize)> {
        let mut counts: BTreeMap<NoteColor, usize> = BTreeMap::new();
        for entry in &self.entries {
            if entry.archived {
                continue;
            }
            if let Some(c) = entry.color {
                *counts.entry(c).or_insert(0) += 1;
            }
        }
        counts.into_iter().collect()
    }

    pub fn monthly_heatmap(&self, year: i32, month: u32) -> MonthHeatmap {
        let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
            return MonthHeatmap {
                year,
                month,
                first_weekday_sun0: 0,
                days: Vec::new(),
            };
        };
        let next_month_first = if month == 12 {
            NaiveDate::from_ymd_opt(year + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(year, month + 1, 1)
        }
        .unwrap_or(first);
        let days_in_month = (next_month_first - first).num_days().max(0) as u32;
        let first_weekday_sun0 = first.weekday().num_days_from_sunday() as u8;

        let mut days = Vec::with_capacity(days_in_month as usize);
        for d in 1..=days_in_month {
            let date = NaiveDate::from_ymd_opt(year, month, d).unwrap();
            let date_iso = date.format("%Y-%m-%d").to_string();
            let mut has_journal = false;
            let mut note_count = 0usize;
            let mut mood = None;
            let mut total_words = 0usize;

            for entry in &self.entries {
                let matches_day = if entry.journal_date.as_deref() == Some(date_iso.as_str()) {
                    true
                } else {
                    Utc.timestamp_millis_opt(entry.updated_ms as i64)
                        .single()
                        .is_some_and(|dt| dt.date_naive() == date)
                };
                if matches_day {
                    note_count += 1;
                    total_words += entry.word_count;
                    if entry.is_journal {
                        has_journal = true;
                        if entry.mood.is_some() {
                            mood = entry.mood;
                        }
                    }
                }
            }

            let activity_level = match (note_count, total_words) {
                (0, _) => 0,
                (_, w) if w >= 200 || note_count >= 3 => 4,
                (_, w) if w >= 80 || note_count >= 2 => 3,
                (_, w) if w >= 20 => 2,
                _ => 1,
            };

            days.push(HeatmapDay {
                date: date_iso,
                day_of_month: d,
                has_journal,
                note_count,
                mood,
                activity_level,
            });
        }

        MonthHeatmap {
            year,
            month,
            first_weekday_sun0,
            days,
        }
    }
}

fn matches_scope(entry: &NoteCardSummary, scope: &NoteListScope) -> bool {
    match scope {
        NoteListScope::AllNotes => !entry.archived,
        NoteListScope::Journals => entry.is_journal && !entry.archived,
        NoteListScope::Favorites => entry.is_favorited && !entry.archived,
        NoteListScope::Archive => entry.archived,
        NoteListScope::Tag(tag) => {
            !entry.archived
                && normalize_tag(tag).is_some_and(|norm| entry.tags.iter().any(|t| t == &norm))
        }
        NoteListScope::Color(color) => !entry.archived && entry.color == Some(*color),
        NoteListScope::Folder(folder) => {
            !entry.archived && entry.folder.as_deref() == Some(folder.as_str())
        }
    }
}

fn rel_unix(root: &Path, path: &Path) -> Option<String> {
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

fn scan_dir_recursive(
    root: &Path,
    dir: &Path,
    favorite_categories: &[FavoriteCategory],
    out: &mut Vec<NoteCardSummary>,
) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            scan_dir_recursive(root, &path, favorite_categories, out);
        } else if path.is_file()
            && is_markdown_path(&path)
            && let Some(card) = build_card(root, &path, favorite_categories)
        {
            out.push(card);
        }
    }
}

fn system_time_ms(t: std::io::Result<std::time::SystemTime>) -> u64 {
    t.ok()
        .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_card(
    root: &Path,
    path: &Path,
    favorite_categories: &[FavoriteCategory],
) -> Option<NoteCardSummary> {
    let raw = std::fs::read_to_string(path).ok()?;
    let meta = std::fs::metadata(path).ok();
    let updated_ms = meta
        .as_ref()
        .map(|m| system_time_ms(m.modified()))
        .unwrap_or(0);
    let created_ms = meta
        .as_ref()
        .map(|m| {
            let c = system_time_ms(m.created());
            if c > 0 { c } else { updated_ms }
        })
        .unwrap_or(0);

    let canon = canonical_path_key(path);
    let relative_path = rel_unix(root, path)?;
    let folder = path
        .parent()
        .and_then(|p| rel_unix(root, p));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled");

    let (note_meta, body_no_frontmatter) = split_note_metadata(&raw);
    let mood = note_meta.mood;
    let (body_no_meta, _) = split_folio_meta(body_no_frontmatter);
    let blocks = parse_rich_blocks(body_no_meta);
    let has_memory_images = blocks
        .iter()
        .any(|b| matches!(b, DocBlock::Image { .. }))
        || body_no_meta.contains("![")
        || body_no_meta.contains("<img ");

    let parsed_journal_date = if folder.as_deref() == Some("journals") {
        NaiveDate::parse_from_str(stem, "%Y-%m-%d").ok()
    } else {
        None
    };
    let is_journal = parsed_journal_date.is_some();
    let journal_date = parsed_journal_date.map(|d| d.format("%Y-%m-%d").to_string());

    let (title, raw_snippet) = extract_title_and_snippet(body_no_meta, stem);
    let (snippet, has_memory_images, word_count, mut search_parts) = if note_meta.locked {
        (
            "🔒 Locked note".to_owned(),
            false,
            0usize,
            vec![title.to_ascii_lowercase()],
        )
    } else {
        (
            raw_snippet,
            has_memory_images,
            body_no_meta.split_whitespace().count(),
            vec![body_no_meta.to_ascii_lowercase()],
        )
    };
    for t in &note_meta.tags {
        search_parts.push(t.clone());
    }
    if let Some(w) = &note_meta.weather {
        search_parts.push(w.to_ascii_lowercase());
    }
    if let Some(l) = &note_meta.location {
        search_parts.push(l.to_ascii_lowercase());
    }
    let search_blob = search_parts.join(" ");

    Some(NoteCardSummary {
        path: canon.clone(),
        relative_path,
        folder,
        title,
        snippet,
        is_journal,
        journal_date,
        mood,
        is_favorited: is_favorited_anywhere(favorite_categories, &canon),
        has_memory_images,
        pinned: note_meta.pinned,
        archived: note_meta.archived,
        locked: note_meta.locked,
        color: note_meta.color,
        tags: note_meta.tags,
        weather: note_meta.weather,
        location: note_meta.location,
        reminder: note_meta.reminder,
        word_count,
        created_ms,
        updated_ms,
        search_blob,
    })
}

fn extract_title_and_snippet(body: &str, fallback_stem: &str) -> (String, String) {
    let mut heading: Option<String> = None;
    let mut body_parts: Vec<String> = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if heading.is_none() && t.starts_with('#') {
            let h = t.trim_start_matches('#').trim();
            if !h.is_empty() {
                heading = Some(h.to_owned());
                continue;
            }
        }
        if t.starts_with("![") || t.starts_with("<img") || t.starts_with("```") {
            continue;
        }
        body_parts.push(t.to_owned());
    }
    let title = heading.unwrap_or_else(|| fallback_stem.to_owned());
    let joined = body_parts.join(" ");
    let snippet: String = joined.chars().take(120).collect();
    (title, snippet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::platform::canonical_path_key;
    use tempfile::tempdir;

    #[test]
    fn scans_notes_and_journals_strips_meta_and_filters_by_scope_and_sort() {
        let dir = tempdir().unwrap();
        let sync = canonical_path_key(dir.path());
        std::fs::create_dir_all(sync.join("journals")).unwrap();
        std::fs::create_dir_all(sync.join("Work")).unwrap();

        std::fs::write(
            sync.join("journals/2026-12-26.md"),
            "---\nmood: 4\n---\n# Dec 26, 2026\n\nGreat morning walk with ![sky](assets/sky.png)\n\n<!-- folio:meta {\"v\":1,\"styles\":[{\"s\":16,\"e\":21,\"fs\":20.0}]} -->\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("Work/alpha.md"),
            "# Alpha Spec\n\nArchitecture outline for sync and tags.\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("zebra.md"),
            "# Zebra Thoughts\n\nQuick scratch note.\n",
        )
        .unwrap();

        let favs = vec![FavoriteCategory {
            name: "Default".to_owned(),
            notes: vec![canonical_path_key(&sync.join("Work/alpha.md"))],
        }];

        let index = WorkspaceIndex::scan(&sync, &favs);
        assert_eq!(index.entries.len(), 3);

        let all_alpha = index.query(&NoteListFilter {
            scope: NoteListScope::AllNotes,
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(all_alpha.len(), 3);
        assert_eq!(all_alpha[0].title, "Alpha Spec");
        assert_eq!(all_alpha[1].title, "Dec 26, 2026");
        assert_eq!(all_alpha[2].title, "Zebra Thoughts");

        let journal_cards = index.query(&NoteListFilter {
            scope: NoteListScope::Journals,
            search_query: String::new(),
            sort: NoteSortOrder::UpdatedDesc,
        });
        assert_eq!(journal_cards.len(), 1);
        let j = &journal_cards[0];
        assert!(j.is_journal);
        assert_eq!(j.journal_date.as_deref(), Some("2026-12-26"));
        assert_eq!(j.mood, Some(4));
        assert!(j.has_memory_images);
        assert!(!j.snippet.contains("mood:"));
        assert!(!j.snippet.contains("folio:meta"));
        assert!(j.snippet.contains("Great morning walk"));

        let folder_cards = index.query(&NoteListFilter {
            scope: NoteListScope::Folder("Work".to_owned()),
            search_query: String::new(),
            sort: NoteSortOrder::UpdatedDesc,
        });
        assert_eq!(folder_cards.len(), 1);
        assert!(folder_cards[0].is_favorited);

        let fav_cards = index.query(&NoteListFilter {
            scope: NoteListScope::Favorites,
            search_query: "architecture".to_owned(),
            sort: NoteSortOrder::UpdatedDesc,
        });
        assert_eq!(fav_cards.len(), 1);
        assert_eq!(fav_cards[0].relative_path, "Work/alpha.md");
    }

    #[test]
    fn monthly_heatmap_computes_calendar_alignment_mood_and_recovers_corrupt_cache() {
        let dir = tempdir().unwrap();
        let sync = canonical_path_key(dir.path());
        std::fs::create_dir_all(sync.join("journals")).unwrap();
        let long_body = "reflection ".repeat(140);
        std::fs::write(
            sync.join("journals/2026-02-14.md"),
            format!("---\nmood: 5\n---\n# Feb 14, 2026\n\n{long_body}\n"),
        )
        .unwrap();

        let index = WorkspaceIndex::scan(&sync, &[]);
        let feb_leap = index.monthly_heatmap(2024, 2);
        assert_eq!(feb_leap.first_weekday_sun0, 4); // 2024-02-01 = Thursday
        assert_eq!(feb_leap.days.len(), 29);

        let feb_2026 = index.monthly_heatmap(2026, 2);
        assert_eq!(feb_2026.first_weekday_sun0, 0); // 2026-02-01 = Sunday
        assert_eq!(feb_2026.days.len(), 28);
        let d14 = &feb_2026.days[13];
        assert_eq!(d14.day_of_month, 14);
        assert_eq!(d14.date, "2026-02-14");
        assert!(d14.has_journal);
        assert_eq!(d14.mood, Some(5));
        assert!(d14.note_count >= 1);
        assert!(d14.activity_level >= 3);

        let cache_dir = tempdir().unwrap();
        let cache_path = cache_dir.path().join("index.json");
        index.save_cache(&cache_path).unwrap();
        assert!(cache_path.is_file());
        let reloaded = WorkspaceIndex::load_or_scan(&sync, &[], &cache_path);
        assert_eq!(reloaded.entries.len(), 1);

        std::fs::write(&cache_path, "{corrupt json").unwrap();
        let recovered = WorkspaceIndex::load_or_scan(&sync, &[], &cache_path);
        assert_eq!(recovered.entries.len(), 1);
    }

    #[test]
    fn filters_pins_archive_tags_colors_and_aggregates_facets() {
        let dir = tempdir().unwrap();
        let sync = canonical_path_key(dir.path());
        std::fs::create_dir_all(sync.join("journals")).unwrap();

        std::fs::write(
            sync.join("zebra.md"),
            "---\npinned: true\ncolor: purple\ntags: [design, work]\n---\n# Zebra Pinned\n\nBody\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("alpha.md"),
            "---\ncolor: blue\ntags: [work]\n---\n# Alpha Note\n\nBody\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("old.md"),
            "---\narchived: true\ntags: [work]\ncolor: blue\n---\n# Archived Old\n\nBody\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("journals/2026-12-27.md"),
            "---\nmood: 5\nweather: Rainy\nlocation: Cafe\ntags: [reflection]\n---\n# Dec 27, 2026\n\nTea time\n",
        )
        .unwrap();

        let index = WorkspaceIndex::scan(&sync, &[]);
        // AllNotes hides archived, puts pinned "Zebra Pinned" before "Alpha Note" even in TitleAsc.
        let all = index.query(&NoteListFilter {
            scope: NoteListScope::AllNotes,
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].title, "Zebra Pinned");
        assert!(all[0].pinned);

        let archived = index.query(&NoteListFilter {
            scope: NoteListScope::Archive,
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].title, "Archived Old");

        let by_tag = index.query(&NoteListFilter {
            scope: NoteListScope::Tag("work".to_owned()),
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(by_tag.len(), 2);

        let by_color = index.query(&NoteListFilter {
            scope: NoteListScope::Color(NoteColor::Blue),
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(by_color.len(), 1);
        assert_eq!(by_color[0].title, "Alpha Note");

        let j_cards = index.query(&NoteListFilter {
            scope: NoteListScope::Journals,
            search_query: String::new(),
            sort: NoteSortOrder::TitleAsc,
        });
        assert_eq!(j_cards[0].weather.as_deref(), Some("Rainy"));
        assert_eq!(j_cards[0].location.as_deref(), Some("Cafe"));

        let tags = index.all_tags();
        assert!(tags.contains(&("work".to_owned(), 2)));
        assert!(tags.contains(&("reflection".to_owned(), 1)));

        let colors = index.all_colors();
        assert!(colors.contains(&(NoteColor::Blue, 1)));
        assert!(colors.contains(&(NoteColor::Purple, 1)));
    }
}
