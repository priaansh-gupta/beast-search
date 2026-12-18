#![forbid(unsafe_code)]
//! Domain-diversity Reciprocal Rank Fusion (RRF) reranking for `bs-research`.

use std::collections::HashMap;

use bs_search::url_norm::{canonicalize_url, normalized_host};

use crate::types::{ResearchDocument, SourceKind};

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
    let k = if k.is_finite() && k > 0.0 { k } else { 60.0 };
    let cap = per_domain.max(1);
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

    selected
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
        let out = fuse_with_domain_cap(&[b1, b2], 60.0, 2, 10);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].url, "https://www.rust-lang.org/");
        assert!((out[0].rrf_score - (2.0 / 62.0)).abs() < 1e-12);
        assert_eq!(out[0].snippet, "Safe fast systems language.");
    }
}
