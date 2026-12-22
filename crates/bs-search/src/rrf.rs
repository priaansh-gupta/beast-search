#![forbid(unsafe_code)]
//! Reciprocal Rank Fusion (RRF) and canonical result deduplication.

use std::collections::HashMap;

use bs_core::traits::SearchHit;

use crate::url_norm::canonicalize_url;

/// A single engine's ranked search results together with its fusion weight.
#[derive(Debug, Clone)]
pub struct EngineBatch {
    /// Engine identifier (e.g., `"duckduckgo"`, `"bing"`).
    pub engine: &'static str,
    /// Relative fusion weight (`1.0` baseline).
    pub weight: f64,
    /// Ordered hits produced by this engine (index 0 = rank 1).
    pub hits: Vec<SearchHit>,
}

#[derive(Debug)]
struct FusedEntry {
    canonical_url: String,
    title: String,
    snippet: String,
    engine: String,
    engine_weight: f64,
    score: f64,
    first_seen: usize,
}

/// Fuses multiple ranked engine hit lists using Reciprocal Rank Fusion (`k = 60`).
///
/// Deduplicates results by canonicalized URL, sums `weight / (k + rank)` across
/// contributing engines (1-based rank), and merges the cleanest title and longest
/// informative snippet for each canonical URL.
#[must_use]
pub fn fuse_rrf(batches: &[EngineBatch], k: f64) -> Vec<SearchHit> {
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let mut by_url: HashMap<String, usize> = HashMap::new();
    let mut entries: Vec<FusedEntry> = Vec::new();

    for batch in batches {
        let mut seen_in_engine = HashMap::<String, ()>::new();
        for (idx, hit) in batch.hits.iter().enumerate() {
            let Some(canonical) = canonicalize_url(&hit.url) else {
                continue;
            };
            // Only count the highest rank for a canonical URL within one engine.
            if seen_in_engine.insert(canonical.clone(), ()).is_some() {
                continue;
            }
            let rank = (idx + 1) as f64;
            let contrib = batch.weight / (k + rank);

            if let Some(&slot) = by_url.get(&canonical) {
                let existing = &mut entries[slot];
                existing.score += contrib;
                if is_better_title(&existing.title, &hit.title, &canonical) {
                    existing.title = hit.title.trim().to_string();
                }
                if is_better_snippet(&existing.snippet, &hit.snippet) {
                    existing.snippet = hit.snippet.trim().to_string();
                }
                if batch.weight > existing.engine_weight {
                    existing.engine = batch.engine.to_string();
                    existing.engine_weight = batch.weight;
                }
            } else {
                let slot = entries.len();
                by_url.insert(canonical.clone(), slot);
                entries.push(FusedEntry {
                    canonical_url: canonical,
                    title: hit.title.trim().to_string(),
                    snippet: hit.snippet.trim().to_string(),
                    engine: batch.engine.to_string(),
                    engine_weight: batch.weight,
                    score: contrib,
                    first_seen: slot,
                });
            }
        }
    }

    entries.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.first_seen.cmp(&b.first_seen))
    });

    entries
        .into_iter()
        .map(|e| SearchHit {
            title: e.title,
            url: e.canonical_url,
            snippet: e.snippet,
            engine: e.engine,
            score: e.score,
        })
        .collect()
}

/// Returns `true` when two or more distinct engine batches share at least one
/// canonical URL (i.e., RRF fusion has real cross-engine consensus).
#[must_use]
pub(crate) fn has_rrf_consensus(batches: &[EngineBatch]) -> bool {
    if batches.len() < 2 {
        return false;
    }
    let mut url_first_engine: HashMap<String, usize> = HashMap::new();
    for (batch_idx, batch) in batches.iter().enumerate() {
        for hit in &batch.hits {
            let Some(canonical) = canonicalize_url(&hit.url) else {
                continue;
            };
            if let Some(&prev_idx) = url_first_engine.get(&canonical) {
                if prev_idx != batch_idx {
                    return true;
                }
            } else {
                url_first_engine.insert(canonical, batch_idx);
            }
        }
    }
    false
}

/// Returns an explicit diagnostic warning when two or more non-empty engine
/// batches share zero canonical URLs, meaning fused scores degrade to pure
/// `1/(k+rank)` rank-order weighting with no cross-engine consensus signal.
///
/// Returns `None` when fewer than two batches contain valid URLs, or when at
/// least one canonical URL appears in two or more distinct engines.
#[must_use]
pub fn rrf_overlap_warning(batches: &[EngineBatch]) -> Option<String> {
    let mut url_first_engine: HashMap<String, usize> = HashMap::new();
    let mut non_empty_engines: Vec<&'static str> = Vec::new();

    for (batch_idx, batch) in batches.iter().enumerate() {
        let mut batch_has_valid = false;
        for hit in &batch.hits {
            let Some(canonical) = canonicalize_url(&hit.url) else {
                continue;
            };
            batch_has_valid = true;
            if let Some(&prev_idx) = url_first_engine.get(&canonical) {
                if prev_idx != batch_idx {
                    return None;
                }
            } else {
                url_first_engine.insert(canonical, batch_idx);
            }
        }
        if batch_has_valid {
            non_empty_engines.push(batch.engine);
        }
    }

    if non_empty_engines.len() < 2 {
        return None;
    }

    Some(format!(
        "RRF zero-overlap warning: {} engines ({}) share 0 canonical URLs; \
         fused scores reflect pure weight/(k+rank) ordering with no cross-engine consensus",
        non_empty_engines.len(),
        non_empty_engines.join(", ")
    ))
}

fn is_better_title(current: &str, candidate: &str, canonical_url: &str) -> bool {
    let cur = current.trim();
    let cand = candidate.trim();
    if cand.is_empty() {
        return false;
    }
    if cur.is_empty() || cur == canonical_url {
        return true;
    }
    cand != canonical_url && cand.len() > cur.len() && cur.len() < 12
}

fn is_better_snippet(current: &str, candidate: &str) -> bool {
    let cur = current.trim();
    let cand = candidate.trim();
    !cand.is_empty() && cand.len() > cur.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(title: &str, url: &str, snippet: &str, engine: &str) -> SearchHit {
        SearchHit {
            title: title.to_string(),
            url: url.to_string(),
            snippet: snippet.to_string(),
            engine: engine.to_string(),
            score: 0.0,
        }
    }

    #[test]
    fn rrf_promotes_consensus_and_dedups_utm() {
        let batches = vec![
            EngineBatch {
                engine: "duckduckgo",
                weight: 1.0,
                hits: vec![
                    hit("A", "https://a.example/", "short", "duckduckgo"),
                    hit(
                        "Rust",
                        "https://www.rust-lang.org/?utm_source=ddg",
                        "Systems lang",
                        "duckduckgo",
                    ),
                ],
            },
            EngineBatch {
                engine: "bing",
                weight: 1.0,
                hits: vec![
                    hit("B", "https://b.example/", "b", "bing"),
                    hit(
                        "Rust Programming Language",
                        "https://www.rust-lang.org",
                        "A language empowering everyone.",
                        "bing",
                    ),
                ],
            },
        ];

        let fused = fuse_rrf(&batches, 60.0);
        assert_eq!(fused.len(), 3);
        assert_eq!(fused[0].url, "https://www.rust-lang.org/");
        assert!((fused[0].score - (2.0 / 62.0)).abs() < 1e-12);
        assert_eq!(fused[0].snippet, "A language empowering everyone.");
        assert!(rrf_overlap_warning(&batches).is_none());
    }

    #[test]
    fn rrf_overlap_warning_flags_disjoint_engines_only() {
        let disjoint = vec![
            EngineBatch {
                engine: "duckduckgo",
                weight: 1.0,
                hits: vec![
                    hit("A1", "https://a.example/1", "", "duckduckgo"),
                    // Duplicate within same engine must NOT count as cross-engine overlap.
                    hit(
                        "A1 dup",
                        "https://a.example/1?utm_source=x",
                        "",
                        "duckduckgo",
                    ),
                ],
            },
            EngineBatch {
                engine: "bing",
                weight: 1.0,
                hits: vec![hit("B1", "https://b.example/1", "", "bing")],
            },
        ];
        let warning = rrf_overlap_warning(&disjoint).expect("expected zero-overlap warning");
        assert!(warning.contains("duckduckgo"));
        assert!(warning.contains("bing"));
        assert!(warning.contains("0 canonical URLs"));
        assert!(warning.contains("weight/(k+rank)"));

        // Single non-empty engine (other empty) should not warn.
        let single = vec![
            EngineBatch {
                engine: "duckduckgo",
                weight: 1.0,
                hits: vec![hit("A1", "https://a.example/1", "", "duckduckgo")],
            },
            EngineBatch {
                engine: "bing",
                weight: 1.0,
                hits: Vec::new(),
            },
        ];
        assert!(rrf_overlap_warning(&single).is_none());
    }
}
