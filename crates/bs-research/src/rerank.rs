#![forbid(unsafe_code)]
//! Domain-diversity Reciprocal Rank Fusion (RRF), zero-overlap diagnostics,
//! MinHash / 5-shingle Jaccard deduplication, and MMR diversity reranking.

use std::collections::{HashMap, HashSet};

use bs_search::url_norm::{canonicalize_url, normalized_host};

use crate::types::{Comment, ResearchDocument, SourceKind};

/// Number of MinHash permutations used for fast near-duplicate similarity estimation.
pub const MINHASH_PERMUTATIONS: usize = 64;
/// Word shingle width for MinHash / Jaccard near-duplicate detection.
pub const SHINGLE_WIDTH: usize = 5;

/// A ranked batch of candidate documents produced by one `(angle, source)` run.
#[derive(Debug, Clone)]
pub struct RankedBatch {
    /// Fusion weight applied to ranks in this batch.
    pub weight: f64,
    /// Ordered candidate documents (index 0 = rank 1).
    pub docs: Vec<ResearchDocument>,
}

/// Fuses ranked batches using Reciprocal Rank Fusion (`weight / (k + rank)`),
/// deduplicates canonical URLs, merges richer metadata, and enforces the
/// `per_domain` cap so no single domain dominates the research dossier.
#[must_use]
pub fn fuse_with_domain_cap(
    batches: &[RankedBatch],
    k: f64,
    per_domain: usize,
    max_sources: usize,
) -> Vec<ResearchDocument> {
    let (selected, _diagnostics) =
        fuse_with_domain_cap_and_diagnostics(batches, k, per_domain, max_sources);
    selected
}

/// Like [`fuse_with_domain_cap`], but also returns non-fatal fusion diagnostics
/// (including the `1/k` zero-overlap warning when fused lists share no canonical URLs).
#[must_use]
pub fn fuse_with_domain_cap_and_diagnostics(
    batches: &[RankedBatch],
    k: f64,
    per_domain: usize,
    max_sources: usize,
) -> (Vec<ResearchDocument>, Vec<String>) {
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let cap = per_domain.max(1);
    let mut diagnostics = Vec::new();
    if let Some(warn) = rrf_overlap_diagnostic(batches, k) {
        diagnostics.push(warn);
    }

    let mut by_url: HashMap<String, usize> = HashMap::new();
    let mut fused: Vec<(ResearchDocument, usize)> = Vec::new();

    for batch in batches {
        let mut seen_in_batch: HashMap<String, ()> = HashMap::new();
        for (idx, doc) in batch.docs.iter().enumerate() {
            let canonical = normalize_doc_url(&doc.url, doc.source_kind);
            if canonical.is_empty() || seen_in_batch.insert(canonical.clone(), ()).is_some() {
                continue;
            }
            let rank = (idx + 1) as f64;
            let contrib = batch.weight / (k + rank);

            if let Some(&slot) = by_url.get(&canonical) {
                let existing = &mut fused[slot].0;
                existing.rrf_score += contrib;
                merge_doc_metadata(existing, doc, &canonical);
            } else {
                let mut entry = doc.clone();
                entry.url = canonical.clone();
                if entry.domain.is_empty() {
                    entry.domain = derive_domain(&canonical, entry.source_kind);
                }
                entry.rrf_score = contrib;
                let slot = fused.len();
                by_url.insert(canonical, slot);
                fused.push((entry, slot));
            }
        }
    }

    fused.sort_by(|(a, a_idx), (b, b_idx)| {
        b.rrf_score
            .total_cmp(&a.rrf_score)
            .then_with(|| a_idx.cmp(b_idx))
    });

    let mut domain_counts: HashMap<String, usize> = HashMap::new();
    let mut selected = Vec::new();

    for (doc, _) in fused {
        if max_sources > 0 && selected.len() >= max_sources {
            break;
        }
        let dom_key = doc.domain.to_ascii_lowercase();
        let count = domain_counts.entry(dom_key).or_insert(0);
        if *count >= cap {
            continue;
        }
        *count += 1;
        selected.push(doc);
    }

    (selected, diagnostics)
}

/// Checks whether non-empty fused batches have zero canonical URL overlap.
///
/// With zero overlap, RRF degenerates to `1/(k + rank)` interleaving where ranking
/// is driven purely by batch weight and the smoothing constant `k`.
#[must_use]
pub fn rrf_overlap_diagnostic(batches: &[RankedBatch], k: f64) -> Option<String> {
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let mut non_empty_batches = 0usize;
    let mut url_batch_count: HashMap<String, usize> = HashMap::new();

    for batch in batches {
        let mut local_urls: HashSet<String> = HashSet::new();
        for doc in &batch.docs {
            let norm = normalize_doc_url(&doc.url, doc.source_kind);
            if !norm.is_empty() {
                local_urls.insert(norm);
            }
        }
        if !local_urls.is_empty() {
            non_empty_batches += 1;
            for url in local_urls {
                *url_batch_count.entry(url).or_insert(0) += 1;
            }
        }
    }

    if non_empty_batches < 2 {
        return None;
    }
    let overlapping = url_batch_count.values().filter(|&&c| c >= 2).count();
    if overlapping == 0 {
        let top_gap = (1.0 / (k + 1.0)) - (1.0 / (k + 2.0));
        return Some(format!(
            "rrf zero-overlap: {non_empty_batches} result lists share 0 canonical URLs; fusion degrades to 1/k interleaving (k={k:.0}, rank1-2 delta={top_gap:.5})"
        ));
    }
    None
}

/// Computes normalized 5-shingle hash set from text (word 5-shingles, falling back to
/// character 5-shingles for very short texts).
#[must_use]
pub fn shingle_hashes_5(text: &str) -> HashSet<u64> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let mut set = HashSet::new();
    if words.len() >= SHINGLE_WIDTH {
        for win in words.windows(SHINGLE_WIDTH) {
            let joined = win.join(" ");
            set.insert(fnv1a_64(joined.as_bytes()));
        }
    } else {
        let compact = words.join(" ");
        let chars: Vec<char> = compact.chars().collect();
        if chars.len() >= SHINGLE_WIDTH {
            for win in chars.windows(SHINGLE_WIDTH) {
                let s: String = win.iter().collect();
                set.insert(fnv1a_64(s.as_bytes()));
            }
        } else if !compact.is_empty() {
            set.insert(fnv1a_64(compact.as_bytes()));
        }
    }
    set
}

/// Computes exact Jaccard similarity over 5-shingles (`|A ∩ B| / |A ∪ B|`).
#[must_use]
pub fn exact_jaccard_5shingle(a: &str, b: &str) -> f64 {
    let sa = shingle_hashes_5(a);
    let sb = shingle_hashes_5(b);
    if sa.is_empty() && sb.is_empty() {
        return 0.0;
    }
    let inter = sa.intersection(&sb).count();
    let union = sa.union(&sb).count();
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

/// Computes a deterministic 64-hash MinHash signature over 5-shingles.
#[optimize(speed)]
#[must_use]
pub fn minhash_signature(text: &str) -> [u64; MINHASH_PERMUTATIONS] {
    let shingles = shingle_hashes_5(text);
    let mut sig = [u64::MAX; MINHASH_PERMUTATIONS];
    if shingles.is_empty() {
        return sig;
    }
    for (i, slot) in sig.iter_mut().enumerate() {
        let seed = splitmix64((i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15));
        let mut best = u64::MAX;
        for &h in &shingles {
            let permuted = splitmix64(h ^ seed);
            if permuted < best {
                best = permuted;
            }
        }
        *slot = best;
    }
    sig
}

/// Estimates Jaccard similarity from two MinHash signatures.
#[must_use]
pub fn minhash_similarity(a: &[u64; MINHASH_PERMUTATIONS], b: &[u64; MINHASH_PERMUTATIONS]) -> f64 {
    let matches = a
        .iter()
        .zip(b.iter())
        .filter(|&(x, y)| x != &u64::MAX && x == y)
        .count();
    matches as f64 / MINHASH_PERMUTATIONS as f64
}

/// Reranks candidate documents using Maximal Marginal Relevance
/// (`λ * Rel(d) - (1 - λ) * max Sim(d, s)`) while dropping syndicated near-duplicates
/// whose MinHash / 5-shingle Jaccard similarity meets or exceeds `dup_threshold`.
#[must_use]
pub fn rerank_mmr(
    docs: Vec<ResearchDocument>,
    lambda: f64,
    dup_threshold: f64,
    max_sources: usize,
) -> (Vec<ResearchDocument>, usize) {
    if docs.is_empty() {
        return (Vec::new(), 0);
    }
    let lam = if lambda.is_finite() {
        lambda.clamp(0.0, 1.0)
    } else {
        0.7
    };
    let thresh = if dup_threshold.is_finite() {
        dup_threshold.clamp(0.0, 1.0)
    } else {
        0.85
    };
    let limit = if max_sources == 0 {
        docs.len()
    } else {
        max_sources.min(docs.len())
    };

    let max_rel = docs
        .iter()
        .map(|d| {
            if d.rrf_score.is_finite() {
                d.rrf_score
            } else {
                0.0
            }
        })
        .fold(0.0_f64, f64::max)
        .max(1e-12);

    let texts: Vec<String> = docs.iter().map(doc_dedup_text).collect();
    let sigs: Vec<[u64; MINHASH_PERMUTATIONS]> =
        texts.iter().map(|t| minhash_signature(t)).collect();

    let mut remaining: Vec<usize> = (0..docs.len()).collect();
    let mut selected_indices: Vec<usize> = Vec::with_capacity(limit);
    let mut dropped_dups = 0usize;

    while !remaining.is_empty() && selected_indices.len() < limit {
        let mut best_pos = 0usize;
        let mut best_mmr = f64::NEG_INFINITY;
        let mut drop_positions = Vec::new();

        for (pos, &cand_idx) in remaining.iter().enumerate() {
            let mut max_sim = 0.0_f64;
            let mut is_dup = false;
            for &sel_idx in &selected_indices {
                let est = minhash_similarity(&sigs[cand_idx], &sigs[sel_idx]);
                // Confirm borderline MinHash hits with exact 5-shingle Jaccard to prevent false drops.
                let sim = if est >= (thresh - 0.15).max(0.0) {
                    exact_jaccard_5shingle(&texts[cand_idx], &texts[sel_idx])
                } else {
                    est
                };
                if sim >= thresh && thresh > 0.0 {
                    is_dup = true;
                    break;
                }
                if sim > max_sim {
                    max_sim = sim;
                }
            }
            if is_dup {
                drop_positions.push(pos);
                continue;
            }
            let raw_rel = if docs[cand_idx].rrf_score.is_finite() {
                docs[cand_idx].rrf_score
            } else {
                0.0
            };
            let rel = (raw_rel / max_rel).clamp(0.0, 1.0);
            let mmr = lam * rel - (1.0 - lam) * max_sim;
            if mmr.is_finite() && mmr > best_mmr {
                best_mmr = mmr;
                best_pos = pos;
            }
        }

        if !drop_positions.is_empty() {
            for pos in drop_positions.into_iter().rev() {
                remaining.remove(pos);
                dropped_dups += 1;
            }
            continue;
        }

        let chosen = remaining.remove(best_pos);
        selected_indices.push(chosen);
    }

    let ordered = selected_indices
        .into_iter()
        .map(|i| docs[i].clone())
        .collect();
    (ordered, dropped_dups)
}

fn doc_dedup_text(doc: &ResearchDocument) -> String {
    if !doc.body.trim().is_empty() {
        let end = doc.body.floor_char_boundary(2000);
        format!("{} {}", doc.title, &doc.body[..end])
    } else {
        format!("{} {}", doc.title, doc.snippet)
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Mixes two 64-bit hash lanes using Rust `1.101.0` checked `funnel_shl`/`funnel_shr`.
#[inline]
#[must_use]
pub const fn funnel_mix_u64(hi: u64, lo: u64, shift: u32) -> u64 {
    let s = shift % u64::BITS;
    hi.funnel_shl(lo, s) ^ hi.funnel_shr(lo, s)
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Normalizes a document URL while preserving `file://` local URIs.
#[must_use]
pub fn normalize_doc_url(raw: &str, kind: SourceKind) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if kind == SourceKind::Local || trimmed.starts_with("file://") {
        return trimmed.replace('\\', "/");
    }
    canonicalize_url(trimmed).unwrap_or_else(|| trimmed.to_string())
}

/// Extracts a normalized domain name for diversity capping.
#[must_use]
pub fn derive_domain(url: &str, kind: SourceKind) -> String {
    if kind == SourceKind::Local || url.starts_with("file://") {
        return "local".to_string();
    }
    normalized_host(url).unwrap_or_else(|| "unknown".to_string())
}

fn merge_doc_metadata(target: &mut ResearchDocument, candidate: &ResearchDocument, url: &str) {
    if (target.title.trim().is_empty() || target.title.trim() == url)
        && !candidate.title.trim().is_empty()
    {
        target.title = candidate.title.trim().to_string();
    }
    if candidate.snippet.trim().len() > target.snippet.trim().len() {
        target.snippet = candidate.snippet.trim().to_string();
    }
    if candidate.body.len() > target.body.len() {
        target.body = candidate.body.clone();
    }
    if target.published_year.is_none() && candidate.published_year.is_some() {
        target.published_year = candidate.published_year;
    }
    if target.published_date.is_none() && candidate.published_date.is_some() {
        target.published_date = candidate.published_date.clone();
    }
    if candidate.depth < target.depth {
        target.depth = candidate.depth;
    }
    for link in &candidate.outbound_links {
        if !target.outbound_links.contains(link) {
            target.outbound_links.push(link.clone());
        }
    }
}

/// Hub and authority scores produced by iterative HITS link analysis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitsScore {
    /// Score reflecting how strongly this document links to high-authority documents.
    pub hub: f64,
    /// Score reflecting how strongly this document is linked by high-hub documents.
    pub authority: f64,
}

/// Computes iterative HITS hub/authority scores over the internal link graph
/// induced by `ResearchDocument::outbound_links`.
///
/// Self-loops and links pointing outside `docs` are ignored. Scores are L2-normalized
/// on every iteration. If the induced graph has zero edges, returns uniform normalized
/// scores (`1 / sqrt(n)`).
#[optimize(speed)]
#[must_use]
pub fn compute_hits_scores(docs: &[ResearchDocument], iterations: usize) -> Vec<HitsScore> {
    let n = docs.len();
    if n == 0 {
        return Vec::new();
    }

    let mut url_to_idx: HashMap<String, usize> = HashMap::with_capacity(n);
    for (idx, doc) in docs.iter().enumerate() {
        let canonical = normalize_doc_url(&doc.url, doc.source_kind);
        if !canonical.is_empty() {
            url_to_idx.entry(canonical).or_insert(idx);
        }
    }

    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut seen_edges: HashSet<(usize, usize)> = HashSet::new();
    for (src_idx, doc) in docs.iter().enumerate() {
        for link in &doc.outbound_links {
            let norm = normalize_doc_url(link, SourceKind::Web);
            if let Some(&dst_idx) = url_to_idx.get(&norm)
                && src_idx != dst_idx
                && seen_edges.insert((src_idx, dst_idx))
            {
                edges.push((src_idx, dst_idx));
            }
        }
    }

    if edges.is_empty() {
        let uniform = 1.0 / (n as f64).sqrt();
        return vec![
            HitsScore {
                hub: uniform,
                authority: uniform,
            };
            n
        ];
    }

    let iters = iterations.clamp(1, 100);
    let mut hub = vec![1.0_f64; n];
    let mut auth = vec![1.0_f64; n];
    let mut next_hub = vec![0.0_f64; n];
    let mut next_auth = vec![0.0_f64; n];

    for _ in 0..iters {
        next_auth.fill(0.0);
        for &(u, v) in &edges {
            next_auth[v] += hub[u];
        }
        l2_normalize_slice(&mut next_auth);

        next_hub.fill(0.0);
        for &(u, v) in &edges {
            next_hub[u] += next_auth[v];
        }
        l2_normalize_slice(&mut next_hub);

        std::mem::swap(&mut auth, &mut next_auth);
        std::mem::swap(&mut hub, &mut next_hub);
    }

    hub.into_iter()
        .zip(auth)
        .map(|(h, a)| HitsScore {
            hub: h,
            authority: a,
        })
        .collect()
}

fn l2_normalize_slice(values: &mut [f64]) {
    let norm = values.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 0.0 && norm.is_finite() {
        let inv = 1.0 / norm;
        for v in values.iter_mut() {
            *v *= inv;
        }
    }
}

/// Deduplicates typed [`Comment`] entries while preserving first-seen order.
///
/// Drops empty/whitespace-only comment bodies. Uses trimmed comment `id` as the
/// dedup key when present; otherwise falls back to case-folded whitespace-collapsed
/// comment body text.
#[must_use]
pub fn dedup_comments(comments: Vec<Comment>) -> Vec<Comment> {
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_bodies: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(comments.len());

    for comment in comments {
        let trimmed_body = comment.body.trim();
        if trimmed_body.is_empty() {
            continue;
        }
        let norm_id = comment
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        if let Some(id_key) = norm_id {
            if !seen_ids.insert(id_key) {
                continue;
            }
        } else {
            let body_key = collapse_lower(trimmed_body);
            if !seen_bodies.insert(body_key) {
                continue;
            }
        }
        out.push(comment);
    }

    out
}

/// Computes total character length of `doc.body` plus deduplicated non-empty comments.
#[must_use]
pub fn total_body_and_comments_len(doc: &ResearchDocument, comments: &[Comment]) -> usize {
    let deduped = dedup_comments(comments.to_vec());
    let comments_chars: usize = deduped.iter().map(|c| c.body.trim().chars().count()).sum();
    doc.body.trim().chars().count() + comments_chars
}

/// Selects the primary candidate with the longest combined `body + deduplicated comments`
/// character length, breaking ties by `rrf_score` descending then earliest index.
#[must_use]
pub fn select_longest_body_with_comments(
    candidates: &[(ResearchDocument, Vec<Comment>)],
) -> Option<&(ResearchDocument, Vec<Comment>)> {
    candidates
        .iter()
        .enumerate()
        .max_by(|(ia, (da, ca)), (ib, (db, cb))| {
            let la = total_body_and_comments_len(da, ca);
            let lb = total_body_and_comments_len(db, cb);
            la.cmp(&lb)
                .then_with(|| da.rrf_score.total_cmp(&db.rrf_score))
                .then_with(|| ib.cmp(ia))
        })
        .map(|(_, item)| item)
}

fn collapse_lower(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        for ch in word.chars() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ResearchAngle;

    fn mk_doc(url: &str, domain: &str, title: &str, snippet: &str) -> ResearchDocument {
        ResearchDocument {
            url: url.to_string(),
            domain: domain.to_string(),
            title: title.to_string(),
            snippet: snippet.to_string(),
            body: String::new(),
            source_kind: SourceKind::Web,
            engine: "test".to_string(),
            published_year: None,
            published_date: None,
            rrf_score: 0.0,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        }
    }

    #[test]
    fn enforces_per_domain_diversity_cap() {
        let batch = RankedBatch {
            weight: 1.0,
            docs: vec![
                mk_doc("https://same.example/1", "same.example", "One", "a"),
                mk_doc("https://same.example/2", "same.example", "Two", "b"),
                mk_doc("https://same.example/3", "same.example", "Three", "c"),
                mk_doc("https://other.example/1", "other.example", "Other", "d"),
            ],
        };
        let out = fuse_with_domain_cap(&[batch], 60.0, 2, 10);
        assert_eq!(out.len(), 3);
        assert_eq!(out.iter().filter(|d| d.domain == "same.example").count(), 2);
        assert_eq!(
            out.iter().filter(|d| d.domain == "other.example").count(),
            1
        );
    }

    #[test]
    fn deduplicates_canonical_urls_and_promotes_consensus() {
        let b1 = RankedBatch {
            weight: 1.0,
            docs: vec![
                mk_doc("https://a.example/page", "a.example", "A", "short"),
                mk_doc(
                    "https://www.rust-lang.org/?utm_source=x",
                    "rust-lang.org",
                    "Rust",
                    "Systems",
                ),
            ],
        };
        let b2 = RankedBatch {
            weight: 1.0,
            docs: vec![
                mk_doc("https://b.example/page", "b.example", "B", "b"),
                mk_doc(
                    "https://www.rust-lang.org",
                    "rust-lang.org",
                    "Rust Language",
                    "Safe fast systems language.",
                ),
            ],
        };
        let (out, diags) = fuse_with_domain_cap_and_diagnostics(&[b1, b2], 60.0, 2, 10);
        assert_eq!(out.len(), 3);
        assert!(diags.is_empty());
        assert_eq!(out[0].url, "https://www.rust-lang.org/");
        assert!((out[0].rrf_score - (2.0 / 62.0)).abs() < 1e-12);
        assert_eq!(out[0].snippet, "Safe fast systems language.");
    }

    #[test]
    fn emits_zero_overlap_rrf_diagnostic_warning() {
        let b1 = RankedBatch {
            weight: 1.0,
            docs: vec![mk_doc("https://a.example/1", "a.example", "A", "alpha")],
        };
        let b2 = RankedBatch {
            weight: 1.0,
            docs: vec![mk_doc("https://b.example/2", "b.example", "B", "beta")],
        };
        let (_out, diags) = fuse_with_domain_cap_and_diagnostics(&[b1, b2], 60.0, 2, 10);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].contains("rrf zero-overlap"));
        assert!(diags[0].contains("1/k"));
    }

    #[test]
    fn minhash_mmr_drops_syndicated_duplicates_and_prefers_diversity() {
        let syndicated = "Rust async runtime achieves low tail latency and predictable throughput across distributed production clusters.";
        let mut d1 = mk_doc(
            "https://primary.example/1",
            "primary.example",
            "Rust Async",
            syndicated,
        );
        d1.rrf_score = 0.90;
        let mut d2 = mk_doc(
            "https://syndicate.example/repost",
            "syndicate.example",
            "Rust Async",
            syndicated,
        );
        d2.rrf_score = 0.85;
        let mut d3 = mk_doc(
            "https://security.example/audit",
            "security.example",
            "Memory Safety Audit",
            "Formal verification highlights borrow checker guarantees and zero-cost abstraction audits.",
        );
        d3.rrf_score = 0.70;

        let sig1 = minhash_signature(syndicated);
        let sig2 = minhash_signature(syndicated);
        assert!((minhash_similarity(&sig1, &sig2) - 1.0).abs() < 1e-9);
        assert!(exact_jaccard_5shingle(syndicated, syndicated) > 0.99);

        let (selected, dropped) = rerank_mmr(vec![d1, d2, d3], 0.7, 0.85, 5);
        assert_eq!(dropped, 1);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].url, "https://primary.example/1");
        assert_eq!(selected[1].url, "https://security.example/audit");
    }

    #[test]
    fn compute_hits_scores_separates_hubs_and_authorities() {
        let mut hub = mk_doc("https://hub.example/", "hub.example", "Hub", "links out");
        hub.outbound_links = vec![
            "https://auth1.example/".to_string(),
            "https://auth2.example/".to_string(),
        ];
        let auth1 = mk_doc("https://auth1.example/", "auth1.example", "A1", "target");
        let auth2 = mk_doc("https://auth2.example/", "auth2.example", "A2", "target");

        let scores = compute_hits_scores(&[hub, auth1, auth2], 15);
        assert_eq!(scores.len(), 3);
        assert!(scores[0].hub > 0.99);
        assert_eq!(scores[0].authority, 0.0);
        assert_eq!(scores[1].hub, 0.0);
        assert!(scores[1].authority > 0.5);
        assert!(scores[2].authority > 0.5);
        assert!((scores[1].authority - scores[2].authority).abs() < 1e-9);

        // Disconnected graph returns finite uniform scores.
        let iso = compute_hits_scores(
            &[
                mk_doc("https://x.example/", "x.example", "X", ""),
                mk_doc("https://y.example/", "y.example", "Y", ""),
            ],
            5,
        );
        assert!((iso[0].hub - iso[1].hub).abs() < 1e-9);
        assert!(iso[0].authority.is_finite());
    }

    #[test]
    fn dedup_comments_and_select_longest_body_with_comments() {
        let comments = vec![
            Comment {
                id: Some("c1".to_string()),
                author: Some("alice".to_string()),
                body: "First insight".to_string(),
            },
            Comment {
                id: Some("C1".to_string()),
                author: Some("alice".to_string()),
                body: "Duplicate by id".to_string(),
            },
            Comment {
                id: None,
                author: Some("bob".to_string()),
                body: "  Shared   body text ".to_string(),
            },
            Comment {
                id: None,
                author: Some("carol".to_string()),
                body: "shared body text".to_string(),
            },
            Comment {
                id: None,
                author: None,
                body: "   ".to_string(),
            },
        ];
        let deduped = dedup_comments(comments.clone());
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].id.as_deref(), Some("c1"));
        assert_eq!(deduped[1].author.as_deref(), Some("bob"));

        let mut short_doc = mk_doc("https://short.example/", "short.example", "Short", "x");
        short_doc.body = "short".to_string();
        let mut long_doc = mk_doc("https://long.example/", "long.example", "Long", "y");
        long_doc.body = "longer body content".to_string();

        let candidates = vec![(short_doc, comments), (long_doc, Vec::new())];
        let best = select_longest_body_with_comments(&candidates).expect("non-empty");
        // "short" (5) + "First insight" (13) + "Shared   body text" (18) = 36 > "longer body content" (19)
        assert_eq!(best.0.url, "https://short.example/");
    }

    #[test]
    fn funnel_mix_u64_is_deterministic_and_handles_shift_boundaries() {
        let a = 0x1234_5678_9abc_def0_u64;
        let b = 0xfedc_ba98_7654_3210_u64;
        assert_eq!(funnel_mix_u64(a, b, 0), a ^ b);
        assert_eq!(funnel_mix_u64(a, b, 64), funnel_mix_u64(a, b, 0));
        assert_ne!(funnel_mix_u64(a, b, 13), funnel_mix_u64(a, b, 17));
    }

    #[test]
    fn rerank_mmr_handles_multibyte_body_and_nan_scores() {
        let mut d1 = mk_doc("https://a.example/1", "a.example", "Alpha", "one");
        d1.body = "🦀".repeat(600); // 2400 bytes, crosses byte 2000 mid-char
        d1.rrf_score = f64::NAN;
        let mut d2 = mk_doc("https://b.example/2", "b.example", "Beta", "two");
        d2.rrf_score = 0.8;

        let (selected, _dropped) = rerank_mmr(vec![d1, d2], f64::NAN, f64::NAN, 5);
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].url, "https://b.example/2");
        assert_eq!(selected[1].url, "https://a.example/1");
    }
}
