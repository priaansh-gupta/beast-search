#![forbid(unsafe_code)]
//! Reciprocal Rank Fusion (RRF) and canonical result deduplication.

use std::collections::HashMap;
use std::path::Path;

use bs_core::local_runtime::embed::{
    StaticEmbedTable, cosine_similarity, fallback_embedder, load_static_embed_or_fallback,
};
use bs_core::traits::SearchHit;

use crate::url_norm::canonicalize_url;

/// Weight multiplier applied to additional hits coming from the **same** upstream
/// index family as a prior vote for the same canonical URL.
///
/// Prevents syndicated aliases (e.g., Bing + DDG + Yahoo) from inflating scores 3x
/// relative to genuinely independent index consensus.
pub const SAME_FAMILY_VOTE_WEIGHT: f64 = 0.25;

/// Maps an engine identifier to its underlying independent search-index family.
#[must_use]
pub fn engine_family(engine: &str) -> &'static str {
    match engine.trim().to_ascii_lowercase().as_str() {
        "bing" | "duckduckgo" | "ddg" | "duckduckgo_lite" | "yahoo" | "ecosia" | "qwant" => {
            "bing-family"
        }
        "startpage" | "google" => "google-family",
        "mojeek" => "mojeek",
        "brave" => "brave",
        "wiby" => "wiby",
        "marginalia" => "marginalia",
        "archive_org" => "archive_org",
        "stackexchange" => "stackexchange",
        "wikidata" => "wikidata",
        "openlibrary" => "openlibrary",
        "wikipedia" | "ddg_instant" => "knowledge",
        "searxng" => "searxng",
        _ => "other",
    }
}

/// Fused search hit annotated with independent index-family consensus count.
#[derive(Debug, Clone, PartialEq)]
pub struct FusedHit {
    /// Fused [`SearchHit`].
    pub hit: SearchHit,
    /// Number of distinct independent index families that returned this URL.
    pub found_by_families: u8,
    /// Distinct index family identifiers that contributed to this hit.
    pub families: Vec<&'static str>,
}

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
    families: Vec<&'static str>,
}

/// Fuses multiple ranked engine hit lists using family-aware Reciprocal Rank Fusion (`k = 60`).
///
/// Deduplicates results by canonicalized URL, gives full `weight / (k + rank)` to the
/// first engine in each independent index family ([`engine_family`]), applies
/// [`SAME_FAMILY_VOTE_WEIGHT`] to additional aliases from the same family, and merges
/// the cleanest title and longest informative snippet for each canonical URL.
#[optimize(speed)]
#[must_use]
pub fn fuse_rrf(batches: &[EngineBatch], k: f64) -> Vec<SearchHit> {
    fuse_rrf_with_families(batches, k)
        .into_iter()
        .map(|f| f.hit)
        .collect()
}

/// Family-aware RRF fusion returning [`FusedHit`] items with `found_by_families` metadata.
#[optimize(speed)]
#[must_use]
pub fn fuse_rrf_with_families(batches: &[EngineBatch], k: f64) -> Vec<FusedHit> {
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let mut by_url: HashMap<String, usize> = HashMap::new();
    let mut entries: Vec<FusedEntry> = Vec::new();

    for batch in batches {
        let batch_weight = if batch.weight.is_finite() && batch.weight >= 0.0 {
            batch.weight
        } else {
            0.0
        };
        if batch_weight == 0.0 {
            continue;
        }
        let family = engine_family(batch.engine);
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
            let base_contrib = batch_weight / (k + rank);

            if let Some(&slot) = by_url.get(&canonical) {
                let existing = &mut entries[slot];
                let same_family = family != "other" && existing.families.contains(&family);
                let contrib = if same_family {
                    base_contrib * SAME_FAMILY_VOTE_WEIGHT
                } else {
                    if !existing.families.contains(&family) {
                        existing.families.push(family);
                    }
                    base_contrib
                };
                existing.score += contrib;
                if is_better_title(&existing.title, &hit.title, &canonical) {
                    existing.title = hit.title.trim().to_string();
                }
                if is_better_snippet(&existing.snippet, &hit.snippet) {
                    existing.snippet = hit.snippet.trim().to_string();
                }
                if batch_weight > existing.engine_weight {
                    existing.engine = batch.engine.to_string();
                    existing.engine_weight = batch_weight;
                }
            } else {
                let slot = entries.len();
                by_url.insert(canonical.clone(), slot);
                entries.push(FusedEntry {
                    canonical_url: canonical,
                    title: hit.title.trim().to_string(),
                    snippet: hit.snippet.trim().to_string(),
                    engine: batch.engine.to_string(),
                    engine_weight: batch_weight,
                    score: base_contrib,
                    first_seen: slot,
                    families: vec![family],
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
        .map(|e| {
            let found_by_families = u8::try_from(e.families.len()).unwrap_or(u8::MAX);
            FusedHit {
                hit: SearchHit {
                    title: e.title,
                    url: e.canonical_url,
                    snippet: e.snippet,
                    engine: e.engine,
                    score: e.score,
                },
                found_by_families,
                families: e.families,
            }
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

/// Reranks search hits by blending normalized RRF/BM25 score with deterministic
/// offline `static-embed` cosine similarity from
/// [`bs_core::local_runtime::embed::fallback_embedder`].
///
/// `alpha` controls the lexical/RRF weight in `[0.0, 1.0]` (`1.0 - alpha` goes
/// to cosine similarity mapped from `[-1.0, 1.0]` into `[0.0, 1.0]`).
/// When a hit carries no positive finite score, a `1 / (60 + rank)` prior is
/// used so unscored hit lists still blend deterministically.
#[must_use]
pub fn hybrid_rerank_static_embed(query: &str, hits: Vec<SearchHit>, alpha: f64) -> Vec<SearchHit> {
    hybrid_rerank_with_embedder(query, hits, alpha, fallback_embedder())
}

/// Reranks search hits using a caller-supplied [`StaticEmbedTable`] (either a
/// real quantized `static-embed` asset or the deterministic fallback table).
///
/// `alpha` controls the lexical/RRF weight in `[0.0, 1.0]` (`1.0 - alpha` goes
/// to cosine similarity mapped from `[-1.0, 1.0]` into `[0.0, 1.0]`).
#[optimize(speed)]
#[must_use]
pub fn hybrid_rerank_with_embedder(
    query: &str,
    mut hits: Vec<SearchHit>,
    alpha: f64,
    embedder: &StaticEmbedTable,
) -> Vec<SearchHit> {
    if hits.is_empty() {
        return hits;
    }
    let trimmed_query = query.trim();
    if trimmed_query.is_empty() {
        return hits;
    }

    let alpha = if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        0.7
    };
    let query_vec = embedder.embed(trimmed_query);

    let raw_scores: Vec<f64> = hits
        .iter()
        .enumerate()
        .map(|(idx, hit)| {
            if hit.score.is_finite() && hit.score > 0.0 {
                hit.score
            } else {
                1.0 / (60.0 + (idx + 1) as f64)
            }
        })
        .collect();
    let max_raw = raw_scores
        .iter()
        .copied()
        .fold(0.0_f64, f64::max)
        .max(1e-12);

    let mut ranked: Vec<(usize, f64)> = hits
        .iter()
        .enumerate()
        .map(|(idx, hit)| {
            let norm_lex = (raw_scores[idx] / max_raw).clamp(0.0, 1.0);
            let doc_text = if hit.snippet.trim().is_empty() {
                hit.title.clone()
            } else {
                format!("{} {}", hit.title, hit.snippet)
            };
            let doc_vec = embedder.embed(&doc_text);
            let cos = f64::from(cosine_similarity(&query_vec, &doc_vec));
            let sem_norm = ((cos + 1.0) * 0.5).clamp(0.0, 1.0);
            let blended = alpha * norm_lex + (1.0 - alpha) * sem_norm;
            (idx, blended)
        })
        .collect();

    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut out = Vec::with_capacity(hits.len());
    let mut slots: Vec<Option<SearchHit>> = hits.drain(..).map(Some).collect();
    for (idx, score) in ranked {
        if let Some(mut hit) = slots[idx].take() {
            hit.score = score;
            out.push(hit);
        }
    }
    out
}

/// Reranks search hits by loading `static-embed` from `models_dir` via
/// [`load_static_embed_or_fallback`]. Gracefully degrades to the deterministic
/// fallback embedder when model files are absent or invalid.
#[must_use]
pub fn hybrid_rerank_from_models_dir(
    query: &str,
    hits: Vec<SearchHit>,
    alpha: f64,
    models_dir: &Path,
) -> Vec<SearchHit> {
    let embedder = load_static_embed_or_fallback(models_dir);
    hybrid_rerank_with_embedder(query, hits, alpha, embedder.as_ref())
}

/// Performs two-arm Reciprocal Rank Fusion combining a lexical/BM25F hit list
/// with cosine-similarity rankings from an optional [`StaticEmbedTable`].
///
/// Each hit receives `1.0 / (k + lex_rank) + 1.0 / (k + sem_rank)` when
/// `embedder` is `Some` and the query is non-empty. When `embedder` is `None`
/// (e.g., offline or `static-embed` model absent), gracefully falls back to
/// single-arm lexical RRF ordering (`1.0 / (k + lex_rank)`).
#[optimize(speed)]
#[must_use]
pub fn hybrid_rrf_fuse(
    query: &str,
    mut lexical_hits: Vec<SearchHit>,
    embedder: Option<&StaticEmbedTable>,
    k: f64,
) -> Vec<SearchHit> {
    if lexical_hits.is_empty() {
        return lexical_hits;
    }
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let trimmed_query = query.trim();

    let Some(table) = embedder.filter(|_| !trimmed_query.is_empty()) else {
        for (idx, hit) in lexical_hits.iter_mut().enumerate() {
            hit.score = 1.0 / (k + (idx + 1) as f64);
        }
        return lexical_hits;
    };

    let query_vec = table.embed(trimmed_query);
    let mut sem_order: Vec<(usize, f64)> = lexical_hits
        .iter()
        .enumerate()
        .map(|(idx, hit)| {
            let doc_text = if hit.snippet.trim().is_empty() {
                hit.title.as_str()
            } else {
                // Avoid allocating when only title is needed; combine for title+snippet.
                ""
            };
            let cos = if doc_text.is_empty() && !hit.snippet.trim().is_empty() {
                let combined = format!("{} {}", hit.title, hit.snippet);
                let doc_vec = table.embed(&combined);
                f64::from(cosine_similarity(&query_vec, &doc_vec))
            } else {
                let doc_vec = table.embed(hit.title.as_str());
                f64::from(cosine_similarity(&query_vec, &doc_vec))
            };
            (idx, cos)
        })
        .collect();
    sem_order.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut sem_rank = vec![0usize; lexical_hits.len()];
    for (rank0, &(orig_idx, _)) in sem_order.iter().enumerate() {
        sem_rank[orig_idx] = rank0 + 1;
    }

    let mut fused: Vec<(usize, f64)> = (0..lexical_hits.len())
        .map(|idx| {
            let lex_r = (idx + 1) as f64;
            let sem_r = sem_rank[idx] as f64;
            (idx, (1.0 / (k + lex_r)) + (1.0 / (k + sem_r)))
        })
        .collect();
    fused.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut slots: Vec<Option<SearchHit>> = lexical_hits.drain(..).map(Some).collect();
    let mut out = Vec::with_capacity(slots.len());
    for (idx, score) in fused {
        if let Some(mut hit) = slots[idx].take() {
            hit.score = score;
            out.push(hit);
        }
    }
    out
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
                engine: "mojeek",
                weight: 1.0,
                hits: vec![
                    hit("A", "https://a.example/", "short", "mojeek"),
                    hit(
                        "Rust",
                        "https://www.rust-lang.org/?utm_source=mj",
                        "Systems lang",
                        "mojeek",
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

        let fused = fuse_rrf_with_families(&batches, 60.0);
        assert_eq!(fused.len(), 3);
        assert_eq!(fused[0].hit.url, "https://www.rust-lang.org/");
        assert!((fused[0].hit.score - (2.0 / 62.0)).abs() < 1e-12);
        assert_eq!(fused[0].found_by_families, 2);
        assert_eq!(fused[0].hit.snippet, "A language empowering everyone.");
        assert!(rrf_overlap_warning(&batches).is_none());
    }

    #[test]
    fn rrf_collapses_same_family_aliases_below_independent_consensus() {
        let batches = vec![
            EngineBatch {
                engine: "bing",
                weight: 1.0,
                hits: vec![
                    hit("AliasOnly", "https://alias.example/", "bing", "bing"),
                    hit("Indep", "https://indep.example/", "bing", "bing"),
                ],
            },
            EngineBatch {
                engine: "duckduckgo",
                weight: 1.0,
                hits: vec![hit(
                    "AliasOnly",
                    "https://alias.example/",
                    "ddg",
                    "duckduckgo",
                )],
            },
            EngineBatch {
                engine: "yahoo",
                weight: 1.0,
                hits: vec![hit("AliasOnly", "https://alias.example/", "yahoo", "yahoo")],
            },
            EngineBatch {
                engine: "mojeek",
                weight: 1.0,
                hits: vec![hit("Indep", "https://indep.example/", "mojeek", "mojeek")],
            },
        ];

        let fused = fuse_rrf_with_families(&batches, 60.0);
        assert_eq!(fused.len(), 2);
        // 2 independent families (bing + mojeek) MUST strictly outrank 3 bing-family aliases.
        assert_eq!(fused[0].hit.url, "https://indep.example/");
        assert_eq!(fused[0].found_by_families, 2);
        assert_eq!(fused[1].hit.url, "https://alias.example/");
        assert_eq!(fused[1].found_by_families, 1);
        assert_eq!(fused[1].families, vec!["bing-family"]);
        assert!(fused[0].hit.score > fused[1].hit.score);
        let expected_alias = (1.0 + SAME_FAMILY_VOTE_WEIGHT * 2.0) / 61.0;
        assert!((fused[1].hit.score - expected_alias).abs() < 1e-12);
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

    #[test]
    fn hybrid_rerank_static_embed_is_deterministic_and_promotes_semantic_match() {
        let mut h1 = hit(
            "Cooking pasta tips",
            "https://food.example/pasta",
            "Boil salted water for ten minutes.",
            "ddg",
        );
        h1.score = 0.50;
        let mut h2 = hit(
            "Rust async runtime scheduler",
            "https://rust.example/async",
            "Work-stealing async runtime scheduler internals in Rust.",
            "bing",
        );
        h2.score = 0.45;

        let run1 = hybrid_rerank_static_embed(
            "Rust async runtime scheduler",
            vec![h1.clone(), h2.clone()],
            0.35,
        );
        let run2 = hybrid_rerank_static_embed("Rust async runtime scheduler", vec![h1, h2], 0.35);

        assert_eq!(run1.len(), 2);
        assert_eq!(run1[0].url, "https://rust.example/async");
        assert!(run1[0].score > run1[1].score);
        assert_eq!(run1[0].score.to_bits(), run2[0].score.to_bits());
        assert_eq!(run1[1].score.to_bits(), run2[1].score.to_bits());
    }

    #[test]
    fn hybrid_rrf_fuse_graceful_fallback_when_embedder_absent() {
        let hits = vec![
            hit("First lexical", "https://a.example/1", "alpha", "ddg"),
            hit("Second lexical", "https://b.example/2", "beta", "bing"),
        ];
        let fused = hybrid_rrf_fuse("rust async", hits, None, 60.0);
        assert_eq!(fused.len(), 2);
        assert_eq!(fused[0].url, "https://a.example/1");
        assert_eq!(fused[1].url, "https://b.example/2");
        assert!((fused[0].score - (1.0 / 61.0)).abs() < 1e-12);
        assert!((fused[1].score - (1.0 / 62.0)).abs() < 1e-12);
    }

    #[test]
    fn hybrid_rrf_fuse_combines_lexical_and_semantic_ranks() {
        let hits = vec![
            hit(
                "Pasta",
                "https://food.example/pasta",
                "Boil salted water.",
                "ddg",
            ),
            hit(
                "Rust async runtime scheduler",
                "https://rust.example/async",
                "Work-stealing async runtime scheduler internals in Rust.",
                "bing",
            ),
        ];
        let fused = hybrid_rrf_fuse(
            "Rust async runtime scheduler",
            hits,
            Some(fallback_embedder()),
            60.0,
        );
        assert_eq!(fused.len(), 2);
        // Both hits get two RRF arms (lex + sem) and scores are finite and positive.
        assert!(fused[0].score > (1.0 / 61.0));
        assert!(fused[1].score > (1.0 / 62.0));
        assert!((fused[0].score - (1.0 / 61.0 + 1.0 / 62.0)).abs() < 1e-12);
    }

    #[test]
    fn hybrid_rerank_from_models_dir_falls_back_when_dir_missing() {
        let missing = Path::new("nonexistent-w30-models-dir-should-fallback");
        let hits = vec![
            hit("Cooking", "https://food.example/c", "Boil water", "ddg"),
            hit(
                "Rust async",
                "https://rust.example/a",
                "Rust async runtime",
                "bing",
            ),
        ];
        let res = hybrid_rerank_from_models_dir("Rust async runtime", hits, 0.4, missing);
        assert_eq!(res.len(), 2);
        assert!(res[0].score.is_finite());
        assert!(res[0].score >= res[1].score);
    }

    #[test]
    fn rrf_guards_non_finite_and_negative_weights() {
        let batches = vec![
            EngineBatch {
                engine: "mojeek",
                weight: f64::NAN,
                hits: vec![hit("BadNaN", "https://nan.example/", "", "mojeek")],
            },
            EngineBatch {
                engine: "brave",
                weight: f64::INFINITY,
                hits: vec![hit("BadInf", "https://inf.example/", "", "brave")],
            },
            EngineBatch {
                engine: "yahoo",
                weight: -2.0,
                hits: vec![hit("BadNeg", "https://neg.example/", "", "yahoo")],
            },
            EngineBatch {
                engine: "bing",
                weight: 1.0,
                hits: vec![hit("Good", "https://good.example/", "ok", "bing")],
            },
        ];
        let fused = fuse_rrf(&batches, 60.0);
        assert_eq!(fused.len(), 1);
        assert_eq!(fused[0].url, "https://good.example/");
        assert!(fused[0].score.is_finite() && fused[0].score > 0.0);
    }
}
