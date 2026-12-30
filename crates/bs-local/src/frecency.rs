//! Frecency (frequency * recency decay buckets) ranking helper for local paths.

use crate::fuzzy::FuzzyMatch;
use crate::index::ContentHit;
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

/// Dimensionality of the compact pure-Rust hashed semantic embedding vector.
pub const SEMANTIC_EMBED_DIM: usize = 256;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// Compute the 64-bit FNV-1a hash of `bytes`.
#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Embed `text` into an L2-normalized 256-dim vector via deterministic FNV-1a feature hashing.
///
/// Mirrors the offline fallback embedding contract without adding cross-crate dependencies.
#[must_use]
#[optimize(speed)]
pub fn embed_text_hashed(text: &str) -> [f32; SEMANTIC_EMBED_DIM] {
    let mut vec = [0.0_f32; SEMANTIC_EMBED_DIM];
    let mut token_count = 0usize;
    let mut token = String::new();

    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                token.push(lower);
            }
        } else if !token.is_empty() {
            accumulate_hashed_token(&token, &mut vec);
            token_count += 1;
            token.clear();
        }
    }
    if !token.is_empty() {
        accumulate_hashed_token(&token, &mut vec);
        token_count += 1;
    }

    if token_count == 0 {
        return vec;
    }

    let norm_sq: f32 = vec.iter().map(|v| v * v).sum();
    if norm_sq > 0.0 && norm_sq.is_finite() {
        let inv = 1.0 / norm_sq.sqrt();
        for v in &mut vec {
            *v *= inv;
        }
    }
    vec
}

fn accumulate_hashed_token(token: &str, out: &mut [f32; SEMANTIC_EMBED_DIM]) {
    let h = fnv1a_64(token.as_bytes());
    let idx = (h as usize) % SEMANTIC_EMBED_DIM;
    let sign = if (h >> 63) == 0 { 1.0_f32 } else { -1.0_f32 };
    out[idx] += sign;

    // Secondary hash projection improves separation on short queries with few tokens.
    let h2 = fnv1a_64(&h.to_le_bytes());
    let idx2 = (h2 as usize) % SEMANTIC_EMBED_DIM;
    let sign2 = if (h2 >> 63) == 0 { 0.5_f32 } else { -0.5_f32 };
    out[idx2] += sign2;
}

/// Compute cosine similarity between `a` and `b`, clamped to `[-1.0, 1.0]`.
#[must_use]
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0_f32;
    let mut na = 0.0_f32;
    let mut nb = 0.0_f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na <= 0.0 || nb <= 0.0 || !na.is_finite() || !nb.is_finite() {
        return 0.0;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 0.0 || !denom.is_finite() {
        return 0.0;
    }
    (dot / denom).clamp(-1.0, 1.0)
}

/// Convenience helper computing offline hashed cosine similarity between two strings.
#[must_use]
pub fn semantic_similarity(a: &str, b: &str) -> f32 {
    let va = embed_text_hashed(a);
    let vb = embed_text_hashed(b);
    cosine_similarity(&va, &vb)
}

/// Re-rank fuzzy path hits by adding a bounded offline semantic similarity bonus.
#[must_use]
pub fn rerank_fuzzy_semantic(
    query: &str,
    mut hits: Vec<FuzzyMatch>,
    semantic_weight: f32,
) -> Vec<FuzzyMatch> {
    if hits.is_empty() || semantic_weight <= 0.0 || query.trim().is_empty() {
        return hits;
    }
    let q_vec = embed_text_hashed(query);
    for hit in &mut hits {
        let p_vec = embed_text_hashed(&hit.path.to_string_lossy());
        let sim = cosine_similarity(&q_vec, &p_vec).max(0.0);
        let bonus = (sim * semantic_weight).round() as u32;
        hit.score = hit.score.saturating_add(bonus);
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
    hits
}

/// Re-rank BM25 content hits by adding a weighted offline semantic similarity boost.
#[must_use]
pub fn rerank_content_semantic(
    query: &str,
    mut hits: Vec<ContentHit>,
    semantic_weight: f32,
) -> Vec<ContentHit> {
    if hits.is_empty() || semantic_weight <= 0.0 || query.trim().is_empty() {
        return hits;
    }
    let q_vec = embed_text_hashed(query);
    for hit in &mut hits {
        let text = format!("{} {}", hit.path.to_string_lossy(), hit.snippet);
        let d_vec = embed_text_hashed(&text);
        let sim = cosine_similarity(&q_vec, &d_vec).max(0.0);
        hit.score += sim * semantic_weight;
    }
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.path.cmp(&b.path))
    });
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

    #[test]
    fn semantic_similarity_orders_same_partial_disjoint() {
        let same = semantic_similarity("rust local search index", "rust local search index");
        let partial = semantic_similarity("rust local search index", "rust search engine");
        let disjoint = semantic_similarity("rust local search index", "banana yogurt recipe");

        assert!((same - 1.0).abs() < 1e-5);
        assert!(same > partial);
        assert!(partial > disjoint);
    }

    #[test]
    fn rerank_fuzzy_semantic_promotes_semantically_closer_path() {
        let close = PathBuf::from("crates/local/search_index.rs");
        let far = PathBuf::from("assets/unrelated_banner.png");
        let hits = vec![
            FuzzyMatch {
                path: far.clone(),
                score: 100,
            },
            FuzzyMatch {
                path: close.clone(),
                score: 90,
            },
        ];

        let ranked = rerank_fuzzy_semantic("local search index", hits, 50.0);
        assert_eq!(ranked[0].path, close);
        assert!(ranked[0].score > ranked[1].score);
    }

    #[test]
    fn rerank_content_semantic_promotes_relevant_snippet() {
        let close = ContentHit {
            path: PathBuf::from("docs/search.md"),
            score: 1.0,
            snippet: "offline local search snapshot filter".to_string(),
            modified_unix: None,
        };
        let far = ContentHit {
            path: PathBuf::from("docs/other.md"),
            score: 1.2,
            snippet: "unrelated cooking notes".to_string(),
            modified_unix: None,
        };

        let ranked =
            rerank_content_semantic("local snapshot filter", vec![far, close.clone()], 2.0);
        assert_eq!(ranked[0].path, close.path);
    }
}
