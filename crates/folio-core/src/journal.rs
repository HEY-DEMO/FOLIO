use std::path::{Path, PathBuf};

use chrono::{Datelike, Duration, NaiveDate};

use crate::storage::config_store::SyncConfig;
use crate::storage::error::StorageError;
use crate::storage::file_io::{LoadedFile, read_note, write_note};

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub const MOOD_LABELS: [&str; 5] = ["Bad", "Rough", "Okay", "Good", "Best"];

pub fn mood_label(score: u8) -> &'static str {
    MOOD_LABELS
        .get(score.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("")
}

use crate::metadata::{NoteMetadataPatch, apply_note_metadata_patch, split_note_metadata};

pub fn split_journal_content(raw: &str) -> (Option<u8>, String) {
    let (meta, body) = split_note_metadata(raw);
    (meta.mood, body.to_owned())
}

pub fn compose_journal_file(body: &str, mood: Option<u8>) -> String {
    with_journal_mood(body, mood)
}

/// Composes a journal file while preserving any non-mood frontmatter already stored in `existing_raw`.
pub fn compose_journal_preserving_metadata(
    existing_raw: Option<&str>,
    body: &str,
    mood: Option<u8>,
) -> String {
    let Some(prev) = existing_raw else {
        return compose_journal_file(body, mood);
    };
    let (mut meta, _) = split_note_metadata(prev);
    meta.mood = mood.filter(|m| (1..=5).contains(m));
    let seeded = apply_note_metadata_patch(
        prev,
        &NoteMetadataPatch {
            mood: Some(meta.mood),
            ..Default::default()
        },
    );
    let (_, _) = split_note_metadata(&seeded);
    let eol = if seeded.contains("\r\n") { "\r\n" } else { "\n" };
    if let Some((lines, _, _)) = split_frontmatter(&seeded) {
        let kept: Vec<String> = lines.into_iter().map(ToOwned::to_owned).collect();
        if kept.is_empty() {
            body.to_owned()
        } else {
            format!("---{eol}{}{eol}---{eol}{body}", kept.join(eol))
        }
    } else {
        compose_journal_file(body, mood)
    }
}

pub fn is_journal_content_empty(date: NaiveDate, body: &str, mood: Option<u8>) -> bool {
    if mood.is_some() {
        return false;
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed == format!("# {}", format_journal_heading(date))
}

pub fn is_disk_journal_empty(raw: &str) -> bool {
    let (mood, body) = split_journal_content(raw);
    mood.is_none() && body.trim().is_empty()
}

pub fn discard_empty_journal(base_folder: &Path, date: NaiveDate) -> Result<bool, StorageError> {
    let path = journal_file_path(base_folder, date);
    if !path.is_file() {
        return Ok(false);
    }
    let raw = std::fs::read_to_string(&path).ok();
    std::fs::remove_file(&path).map_err(|e| StorageError::from_io(&path, e))?;
    if let Some(content) = raw {
        let _ = crate::storage::assets::delete_unreferenced_assets_for_markdowns(
            base_folder,
            &[(content, Some(path))],
        );
    }
    Ok(true)
}

pub const MOOD_EMOJIS: [(u8, &str); 5] = [
    (1, "😞"),
    (2, "😕"),
    (3, "😐"),
    (4, "🙂"),
    (5, "🤩"),
];

fn split_frontmatter(raw: &str) -> Option<(Vec<&str>, &str, &str)> {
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

pub fn parse_journal_mood(raw: &str) -> Option<u8> {
    let (lines, _, _) = split_frontmatter(raw)?;
    for line in lines {
        if let Some(val) = line.trim().strip_prefix("mood:")
            && let Ok(score) = val.trim().parse::<u8>()
            && (1..=5).contains(&score)
        {
            return Some(score);
        }
    }
    None
}

pub fn with_journal_mood(raw: &str, mood: Option<u8>) -> String {
    let clamped = mood.filter(|m| (1..=5).contains(m));
    if let Some((lines, body, eol)) = split_frontmatter(raw) {
        let mut kept: Vec<String> = lines
            .into_iter()
            .filter(|l| !l.trim_start().starts_with("mood:"))
            .map(ToOwned::to_owned)
            .collect();
        if let Some(m) = clamped {
            kept.push(format!("mood: {m}"));
        }
        if kept.is_empty() {
            return body.to_owned();
        }
        format!("---{eol}{}{eol}---{eol}{body}", kept.join(eol))
    } else if let Some(m) = clamped {
        let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
        format!("---{eol}mood: {m}{eol}---{eol}{raw}")
    } else {
        raw.to_owned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalDay {
    pub date: NaiveDate,
    pub weekday_short: &'static str,
    pub day_num: u32,
    pub is_today: bool,
    pub has_journal: bool,
}

pub fn default_notes_folder() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MarkdownNotes")
}

pub fn journal_base_folder(sync_config: &SyncConfig) -> PathBuf {
    sync_config
        .sync_folder
        .clone()
        .unwrap_or_else(default_notes_folder)
}

pub fn journal_file_path(base_folder: &Path, date: NaiveDate) -> PathBuf {
    base_folder
        .join("journals")
        .join(format!("{}.md", date.format("%Y-%m-%d")))
}

pub fn format_journal_heading(date: NaiveDate) -> String {
    format!("{} {}, {}", date.format("%b"), date.day(), date.year())
}

pub fn week_days_for(anchor: NaiveDate, today: NaiveDate, base_folder: &Path) -> Vec<JournalDay> {
    let offset = i64::from(anchor.weekday().num_days_from_sunday());
    let sunday = anchor - Duration::days(offset);
    (0..7)
        .map(|i| {
            let date = sunday + Duration::days(i);
            let idx = date.weekday().num_days_from_sunday() as usize;
            let path = journal_file_path(base_folder, date);
            let has_journal = std::fs::read_to_string(&path)
                .map(|raw| !is_disk_journal_empty(&raw))
                .unwrap_or(false);
            JournalDay {
                date,
                weekday_short: WEEKDAYS[idx],
                day_num: date.day(),
                is_today: date == today,
                has_journal,
            }
        })
        .collect()
}

pub fn create_daily_journal(base_folder: &Path, date: NaiveDate) -> Result<LoadedFile, StorageError> {
    let path = journal_file_path(base_folder, date);
    let needs_seed = match std::fs::read_to_string(&path) {
        Ok(raw) => is_disk_journal_empty(&raw),
        Err(_) => true,
    };
    if needs_seed {
        let seed = format!("# {}\n\n", format_journal_heading(date));
        write_note(&path, &seed, None, true)?;
    }
    read_note(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn week_strip_spans_sunday_to_saturday_and_creates_journal_idempotently() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();

        let dec26 = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        assert_eq!(format_journal_heading(dec26), "Dec 26, 2026");

        let days = week_days_for(dec26, dec26, base);
        assert_eq!(days.len(), 7);
        assert_eq!(days[0].weekday_short, "Sun");
        assert_eq!(days[0].day_num, 20);
        assert!(!days[0].is_today);
        assert_eq!(days[6].weekday_short, "Sat");
        assert_eq!(days[6].day_num, 26);
        assert!(days[6].is_today);
        assert!(!days[6].has_journal);

        // Year boundary week (Jan 1, 2027 is Friday -> Sun Dec 27 .. Sat Jan 2)
        let jan1 = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let cross_year = week_days_for(jan1, dec26, base);
        assert_eq!(cross_year[0].date, NaiveDate::from_ymd_opt(2026, 12, 27).unwrap());
        assert_eq!(cross_year[6].date, NaiveDate::from_ymd_opt(2027, 1, 2).unwrap());

        let loaded = create_daily_journal(base, dec26).unwrap();
        assert!(loaded.raw_text.starts_with("# Dec 26, 2026"));
        let expected_path = journal_file_path(base, dec26);
        assert!(expected_path.exists());

        let days_after = week_days_for(dec26, dec26, base);
        assert!(days_after[6].has_journal);

        // Editing the file and calling create_daily_journal again must not overwrite
        fs::write(&expected_path, "# Dec 26, 2026\nMy entry\n").unwrap();
        let reloaded = create_daily_journal(base, dec26).unwrap();
        assert_eq!(reloaded.raw_text, "# Dec 26, 2026\nMy entry\n");
    }

    #[test]
    fn parses_sets_updates_and_clears_journal_mood_frontmatter() {
        let plain = "# Dec 26, 2026\n\nGreat day!";
        assert_eq!(parse_journal_mood(plain), None);

        // Set mood on plain note
        let with_4 = with_journal_mood(plain, Some(4));
        assert_eq!(parse_journal_mood(&with_4), Some(4));
        assert!(with_4.starts_with("---\nmood: 4\n---\n"));
        assert!(with_4.ends_with("# Dec 26, 2026\n\nGreat day!"));

        // Update existing mood preserving other frontmatter keys
        let custom = "---\ntitle: Daily\nmood: 2\n---\nBody\n";
        let updated = with_journal_mood(custom, Some(5));
        assert_eq!(parse_journal_mood(&updated), Some(5));
        assert!(updated.contains("title: Daily"));
        assert!(updated.ends_with("Body\n"));

        // Clear mood removes empty frontmatter cleanly
        let cleared = with_journal_mood(&with_4, None);
        assert_eq!(parse_journal_mood(&cleared), None);
        assert_eq!(cleared, plain);

        // Out-of-range mood ignored
        assert_eq!(parse_journal_mood("---\nmood: 9\n---\n"), None);
    }

    #[test]
    fn splitting_and_recomposing_never_duplicates_mood_or_body() {
        let initial = "# Dec 26, 2026\n\nNotes from today\n";
        let (mood0, body0) = split_journal_content(initial);
        assert_eq!(mood0, None);
        assert_eq!(body0, initial);

        let disk1 = compose_journal_file(&body0, Some(2));
        let disk2 = compose_journal_file(&body0, Some(3));
        let disk3 = compose_journal_file(&body0, Some(5));
        let (mood3, body3) = split_journal_content(&disk3);

        assert_eq!(mood3, Some(5));
        assert_eq!(body3, initial);
        assert_eq!(disk1.matches("# Dec 26, 2026").count(), 1);
        assert_eq!(disk2.matches("mood:").count(), 1);
        assert_eq!(disk3.matches("mood:").count(), 1);
        assert_eq!(mood_label(5), "Best");
        assert_eq!(mood_label(1), "Bad");
    }

    #[test]
    fn detects_and_discards_empty_journals_without_losing_non_empty_ones() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let dec26 = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();

        // Untouched seeded heading with no mood -> empty
        assert!(is_journal_content_empty(dec26, "# Dec 26, 2026\n\n", None));
        assert!(is_journal_content_empty(dec26, "   \n", None));

        // Has mood or user text -> NOT empty
        assert!(!is_journal_content_empty(dec26, "# Dec 26, 2026\n\n", Some(3)));
        assert!(!is_journal_content_empty(dec26, "# Dec 26, 2026\nHello", None));

        // Whitespace-only file on disk counts as empty for Create button + week dot
        let path = journal_file_path(base, dec26);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "  \n ").unwrap();
        assert!(is_disk_journal_empty("  \n "));
        assert!(!week_days_for(dec26, dec26, base)[6].has_journal);

        // Discard deletes the empty file
        assert!(discard_empty_journal(base, dec26).unwrap());
        assert!(!path.exists());
        assert!(!discard_empty_journal(base, dec26).unwrap());
    }
}
