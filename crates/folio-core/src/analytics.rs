use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::index::WorkspaceIndex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodScoreCount {
    pub score: u8,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodTrendPoint {
    pub date: String,
    pub mood: u8,
    pub weather: Option<String>,
    pub note_rel_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeatherMoodSummary {
    pub weather: String,
    pub entry_count: usize,
    pub average_mood_x100: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodInsightsReport {
    pub total_rated_entries: usize,
    pub average_mood_x100: u32,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub distribution: [MoodScoreCount; 5],
    pub trend: Vec<MoodTrendPoint>,
    pub weather_breakdown: Vec<WeatherMoodSummary>,
}

fn entry_naive_date(entry: &crate::index::NoteCardSummary) -> Option<NaiveDate> {
    if let Some(iso) = entry.journal_date.as_deref()
        && let Ok(d) = NaiveDate::parse_from_str(iso.trim(), "%Y-%m-%d")
    {
        return Some(d);
    }
    if entry.updated_ms > 0 {
        let secs = (entry.updated_ms / 1000) as i64;
        return DateTime::from_timestamp(secs, 0).map(|dt| dt.with_timezone(&Local).date_naive());
    }
    None
}

fn compute_streaks(all_journal_dates: &BTreeSet<NaiveDate>, today: NaiveDate) -> (u32, u32) {
    if all_journal_dates.is_empty() {
        return (0, 0);
    }

    let mut longest: u32 = 0;
    let mut run: u32 = 0;
    let mut prev: Option<NaiveDate> = None;
    for &d in all_journal_dates {
        if prev.is_some_and(|p| p + Duration::days(1) == d) {
            run += 1;
        } else {
            run = 1;
        }
        longest = longest.max(run);
        prev = Some(d);
    }

    let mut current: u32 = 0;
    let mut cursor = if all_journal_dates.contains(&today) {
        Some(today)
    } else {
        today.pred_opt().filter(|y| all_journal_dates.contains(y))
    };
    while let Some(d) = cursor {
        if all_journal_dates.contains(&d) {
            current += 1;
            cursor = d.pred_opt();
        } else {
            break;
        }
    }

    (current, longest)
}

pub fn compute_mood_insights(
    index: &WorkspaceIndex,
    today: NaiveDate,
    window_days: Option<u32>,
) -> MoodInsightsReport {
    let journal_dates: BTreeSet<NaiveDate> = index
        .entries
        .iter()
        .filter(|e| e.is_journal)
        .filter_map(|e| {
            e.journal_date
                .as_deref()
                .and_then(|iso| NaiveDate::parse_from_str(iso.trim(), "%Y-%m-%d").ok())
        })
        .collect();
    let (current_streak_days, longest_streak_days) = compute_streaks(&journal_dates, today);

    let cutoff_date = window_days.map(|w| {
        if w == 0 {
            today
        } else {
            today - Duration::days(i64::from(w - 1))
        }
    });

    let mut counts = [0usize; 5];
    let mut sum_mood: u64 = 0;
    let mut total_rated_entries: usize = 0;
    let mut trend = Vec::new();
    let mut weather_acc: BTreeMap<String, (usize, u64)> = BTreeMap::new();

    for entry in &index.entries {
        let Some(score) = entry.mood.filter(|m| (1..=5).contains(m)) else {
            continue;
        };
        let date_opt = entry_naive_date(entry);
        if let Some(cutoff) = cutoff_date {
            let Some(d) = date_opt else {
                continue;
            };
            if d < cutoff || d > today {
                continue;
            }
        }

        counts[(score - 1) as usize] += 1;
        sum_mood += u64::from(score);
        total_rated_entries += 1;

        let date_label = date_opt
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        trend.push(MoodTrendPoint {
            date: date_label,
            mood: score,
            weather: entry.weather.clone(),
            note_rel_path: entry.relative_path.clone(),
        });

        if let Some(w) = entry
            .weather
            .as_deref()
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            let stat = weather_acc.entry(w.to_owned()).or_insert((0, 0));
            stat.0 += 1;
            stat.1 += u64::from(score);
        }
    }

    trend.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.note_rel_path.cmp(&b.note_rel_path))
    });

    let average_mood_x100 = if total_rated_entries == 0 {
        0
    } else {
        ((sum_mood * 100) / total_rated_entries as u64) as u32
    };

    let mut weather_breakdown: Vec<WeatherMoodSummary> = weather_acc
        .into_iter()
        .map(|(weather, (entry_count, sum))| WeatherMoodSummary {
            weather,
            entry_count,
            average_mood_x100: ((sum * 100) / entry_count as u64) as u32,
        })
        .collect();
    weather_breakdown.sort_by(|a, b| {
        b.entry_count
            .cmp(&a.entry_count)
            .then_with(|| b.average_mood_x100.cmp(&a.average_mood_x100))
            .then_with(|| a.weather.cmp(&b.weather))
    });

    MoodInsightsReport {
        total_rated_entries,
        average_mood_x100,
        current_streak_days,
        longest_streak_days,
        distribution: [
            MoodScoreCount { score: 1, count: counts[0] },
            MoodScoreCount { score: 2, count: counts[1] },
            MoodScoreCount { score: 3, count: counts[2] },
            MoodScoreCount { score: 4, count: counts[3] },
            MoodScoreCount { score: 5, count: counts[4] },
        ],
        trend,
        weather_breakdown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn computes_distribution_streaks_window_and_weather_correlation() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        std::fs::create_dir_all(sync.join("journals")).unwrap();

        // Longest streak earlier: Jan 1, 2, 3, 4 (4 days)
        std::fs::write(
            sync.join("journals/2027-01-01.md"),
            "---\nmood: 2\nweather: Rainy\n---\n# Jan 1\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("journals/2027-01-02.md"),
            "---\nmood: 3\nweather: Rainy\n---\n# Jan 2\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("journals/2027-01-03.md"),
            "---\nmood: 4\nweather: Sunny\n---\n# Jan 3\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("journals/2027-01-04.md"),
            "---\nmood: 5\nweather: Sunny\n---\n# Jan 4\n",
        )
        .unwrap();

        // Gap on Jan 5..7; current streak ending yesterday/today: Jan 8, Jan 9
        std::fs::write(
            sync.join("journals/2027-01-08.md"),
            "---\nmood: 4\nweather: Sunny\n---\n# Jan 8\n",
        )
        .unwrap();
        std::fs::write(
            sync.join("journals/2027-01-09.md"),
            "---\nmood: 5\nweather: Clear\n---\n# Jan 9\n",
        )
        .unwrap();

        let index = WorkspaceIndex::scan(sync, &[]);
        let today = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();

        // All-time insights (Jan 10 has no entry yet, yesterday Jan 9 extends streak = 2)
        let all = compute_mood_insights(&index, today, None);
        assert_eq!(all.total_rated_entries, 6);
        // Scores: 2 + 3 + 4 + 5 + 4 + 5 = 23 -> 23 * 100 / 6 = 383
        assert_eq!(all.average_mood_x100, 383);
        assert_eq!(all.current_streak_days, 2);
        assert_eq!(all.longest_streak_days, 4);
        assert_eq!(all.distribution[0].count, 0); // score 1
        assert_eq!(all.distribution[1].count, 1); // score 2
        assert_eq!(all.distribution[2].count, 1); // score 3
        assert_eq!(all.distribution[3].count, 2); // score 4
        assert_eq!(all.distribution[4].count, 2); // score 5
        assert_eq!(all.trend.len(), 6);
        assert_eq!(all.trend[0].date, "2027-01-01");
        assert_eq!(all.trend[5].date, "2027-01-09");
        // Sunny appears 3 times: 4, 5, 4 -> avg 433
        assert_eq!(all.weather_breakdown[0].weather, "Sunny");
        assert_eq!(all.weather_breakdown[0].entry_count, 3);
        assert_eq!(all.weather_breakdown[0].average_mood_x100, 433);

        // 7-day window ending Jan 10: Jan 4..Jan 10 -> Jan 4, 8, 9 (3 entries)
        let week = compute_mood_insights(&index, today, Some(7));
        assert_eq!(week.total_rated_entries, 3);
        assert_eq!(week.trend.len(), 3);
        // Streaks stay computed over workspace history or window — checking filtered distribution/avg
        // 5 + 4 + 5 = 14 -> 467 (rounded) or 466
        assert!(week.average_mood_x100 == 466 || week.average_mood_x100 == 467);
    }
}
