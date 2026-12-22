//! Frecency (frequency * recency decay buckets) ranking helper for local paths.

use crate::fuzzy::FuzzyMatch;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Seconds in one hour.
pub const SECS_PER_HOUR: u64 = 3_600;
/// Seconds in one day.
pub const SECS_PER_DAY: u64 = 86_400;
/// Seconds in one week.
pub const SECS_PER_WEEK: u64 = 7 * SECS_PER_DAY;
/// Seconds in thirty days.
pub const SECS_PER_MONTH: u64 = 30 * SECS_PER_DAY;

/// Historical access record for a local path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrecencyEntry {
    /// Path that was accessed.
    pub path: PathBuf,
    /// Total access count recorded for `path`.
    pub count: u64,
    /// Unix timestamp (seconds) of the most recent access.
    pub last_access_secs: u64,
}

/// Return the recency decay bucket multiplier for an access age in seconds.
#[must_use]
pub const fn frecency_decay_weight(age_secs: u64) -> f64 {
    if age_secs <= SECS_PER_HOUR {
        4.0
    } else if age_secs <= SECS_PER_DAY {
        2.0
    } else if age_secs <= SECS_PER_WEEK {
        1.0
    } else if age_secs <= SECS_PER_MONTH {
        0.5
    } else {
        0.25
    }
}

/// Compute the frecency score (`count * decay_bucket`) at `now_secs`.
#[must_use]
pub fn frecency_score(count: u64, last_access_secs: u64, now_secs: u64) -> f64 {
    if count == 0 {
        return 0.0;
    }
    let age = now_secs.saturating_sub(last_access_secs);
    (count as f64) * frecency_decay_weight(age)
}

/// Re-rank fuzzy matches by adding a bounded frecency bonus and sorting descending.
#[must_use]
pub fn rank_with_frecency(
    mut hits: Vec<FuzzyMatch>,
    entries: &[FrecencyEntry],
    now_secs: u64,
) -> Vec<FuzzyMatch> {
    if entries.is_empty() || hits.is_empty() {
        return hits;
    }

    let scores: HashMap<&PathBuf, f64> = entries
        .iter()
        .map(|entry| {
            (
                &entry.path,
                frecency_score(entry.count, entry.last_access_secs, now_secs),
            )
        })
        .collect();

    for hit in &mut hits {
        if let Some(&fscore) = scores.get(&hit.path) {
            let bonus = (fscore.round() as u32).min(10_000);
            hit.score = hit.score.saturating_add(bonus);
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_buckets_step_down_monotonically() {
        assert_eq!(frecency_decay_weight(60), 4.0);
        assert_eq!(frecency_decay_weight(SECS_PER_HOUR + 1), 2.0);
        assert_eq!(frecency_decay_weight(SECS_PER_DAY + 1), 1.0);
        assert_eq!(frecency_decay_weight(SECS_PER_WEEK + 1), 0.5);
        assert_eq!(frecency_decay_weight(SECS_PER_MONTH + 1), 0.25);
    }

    #[test]
    fn frecency_boosts_recent_frequent_paths_over_stale_ones() {
        let now = 10_000_000_u64;
        let recent_path = PathBuf::from("src/hot.rs");
        let stale_path = PathBuf::from("src/cold.rs");

        let hits = vec![
            FuzzyMatch {
                path: stale_path.clone(),
                score: 100,
            },
            FuzzyMatch {
                path: recent_path.clone(),
                score: 95,
            },
        ];

        let entries = vec![
            FrecencyEntry {
                path: stale_path.clone(),
                count: 5,
                last_access_secs: now - SECS_PER_MONTH * 2,
            },
            FrecencyEntry {
                path: recent_path.clone(),
                count: 5,
                last_access_secs: now - 300,
            },
        ];

        let ranked = rank_with_frecency(hits, &entries, now);
        assert_eq!(ranked[0].path, recent_path);
        assert_eq!(ranked[0].score, 115); // 95 + 5*4
        assert_eq!(ranked[1].path, stale_path);
        assert_eq!(ranked[1].score, 101); // 100 + round(5*0.25=1.25)=1
    }

    #[test]
    fn zero_count_returns_zero_frecency() {
        assert_eq!(frecency_score(0, 1000, 1000), 0.0);
    }
}
