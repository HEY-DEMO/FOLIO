use chrono::{DateTime, Duration, Local, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::index::WorkspaceIndex;
use crate::storage::config_store::DailyJournalReminderConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderRepeat {
    Once,
    DailyHabit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderItem {
    pub id: String,
    pub title: String,
    pub target_rel_path: Option<String>,
    pub journal_date: Option<String>,
    pub due_at_iso: String,
    pub repeat: ReminderRepeat,
    pub is_due: bool,
}

pub fn parse_reminder_datetime(raw: &str) -> Option<NaiveDateTime> {
    let trimmed = raw.trim();
    for fmt in [
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%dT%H:%M:%S",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(dt);
        }
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Local).naive_local());
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(9, 0, 0))
}

pub fn snooze_reminder_timestamp(now_local: NaiveDateTime, minutes: i64) -> String {
    (now_local + Duration::minutes(minutes.max(1)))
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

pub fn collect_reminders(
    index: &WorkspaceIndex,
    daily_habit: &DailyJournalReminderConfig,
    now_local: NaiveDateTime,
) -> Vec<ReminderItem> {
    let mut items = Vec::new();
    let today_iso = now_local.date().format("%Y-%m-%d").to_string();
    let mut has_today_journal = false;

    for entry in &index.entries {
        if entry.is_journal && entry.journal_date.as_deref() == Some(today_iso.as_str()) {
            has_today_journal = true;
        }
        let Some(raw_rem) = entry.reminder.as_deref() else {
            continue;
        };
        let Some(due_dt) = parse_reminder_datetime(raw_rem) else {
            continue;
        };
        items.push(ReminderItem {
            id: format!("note:{}", entry.relative_path),
            title: entry.title.clone(),
            target_rel_path: Some(entry.relative_path.clone()),
            journal_date: entry.journal_date.clone(),
            due_at_iso: due_dt.format("%Y-%m-%d %H:%M").to_string(),
            repeat: ReminderRepeat::Once,
            is_due: due_dt <= now_local,
        });
    }

    if daily_habit.enabled {
        let target_date = if has_today_journal {
            now_local.date() + Duration::days(1)
        } else {
            now_local.date()
        };
        let hour = u32::from(daily_habit.hour.min(23));
        let minute = u32::from(daily_habit.minute.min(59));
        if let Some(due_dt) = target_date.and_hms_opt(hour, minute, 0) {
            let target_iso = target_date.format("%Y-%m-%d").to_string();
            items.push(ReminderItem {
                id: format!("daily-journal:{target_iso}"),
                title: "Daily Journal Check-in".to_owned(),
                target_rel_path: Some(format!("journals/{target_iso}.md")),
                journal_date: Some(target_iso),
                due_at_iso: due_dt.format("%Y-%m-%d %H:%M").to_string(),
                repeat: ReminderRepeat::DailyHabit,
                is_due: due_dt <= now_local,
            });
        }
    }

    items.sort_by(|a, b| {
        b.is_due
            .cmp(&a.is_due)
            .then_with(|| a.due_at_iso.cmp(&b.due_at_iso))
            .then_with(|| a.title.cmp(&b.title))
    });
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use tempfile::tempdir;

    #[test]
    fn collects_due_and_upcoming_note_reminders_and_daily_journal_habit() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        std::fs::create_dir_all(sync.join("tasks")).unwrap();
        std::fs::create_dir_all(sync.join("journals")).unwrap();

        std::fs::write(
            sync.join("tasks/renew.md"),
            "---\nreminder: \"2027-01-01 14:00\"\n---\n# Renew Domain\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("tasks/trip.md"),
            "---\nreminder: \"2027-01-01 21:30\"\n---\n# Pack Bags\n",
        )
        .unwrap();

        let index = WorkspaceIndex::scan(sync, &[]);
        let now = NaiveDate::from_ymd_opt(2027, 1, 1)
            .unwrap()
            .and_hms_opt(20, 15, 0)
            .unwrap();
        let habit = DailyJournalReminderConfig {
            enabled: true,
            hour: 20,
            minute: 0,
        };

        let items = collect_reminders(&index, &habit, now);
        assert_eq!(items.len(), 3);

        // Renew Domain at 14:00 is due!
        let renew = items
            .iter()
            .find(|r| r.title == "Renew Domain")
            .expect("renew reminder");
        assert!(renew.is_due);
        assert_eq!(renew.repeat, ReminderRepeat::Once);
        assert_eq!(renew.target_rel_path.as_deref(), Some("tasks/renew.md"));

        // Daily habit at 20:00 is due because 2027-01-01 journal does not exist yet
        let daily = items
            .iter()
            .find(|r| r.repeat == ReminderRepeat::DailyHabit)
            .expect("daily journal habit");
        assert!(daily.is_due);
        assert_eq!(daily.journal_date.as_deref(), Some("2027-01-01"));

        // Pack Bags at 21:30 is upcoming (not due yet)
        let trip = items
            .iter()
            .find(|r| r.title == "Pack Bags")
            .expect("trip reminder");
        assert!(!trip.is_due);

        // Snooze helper advances 15 minutes cleanly
        assert_eq!(snooze_reminder_timestamp(now, 15), "2027-01-01 20:30");

        // Once today's journal exists, daily habit moves to tomorrow (not due today)
        std::fs::write(sync.join("journals/2027-01-01.md"), "# Jan 1\nWritten!").unwrap();
        let index_after = WorkspaceIndex::scan(sync, &[]);
        let items_after = collect_reminders(&index_after, &habit, now);
        let daily_after = items_after
            .iter()
            .find(|r| r.repeat == ReminderRepeat::DailyHabit)
            .unwrap();
        assert!(!daily_after.is_due);
        assert_eq!(daily_after.journal_date.as_deref(), Some("2027-01-02"));
    }
}
