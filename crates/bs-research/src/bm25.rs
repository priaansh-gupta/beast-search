#![forbid(unsafe_code)]
//! In-process BM25F heading-chunk passage compression with hierarchical breadcrumbs
//! and adaptive `q`-log odds IDF under a token budget.

use std::collections::{HashMap, HashSet};

use crate::decompose::tokenize_significant;
use crate::types::{CompressedPassage, IdfMode, ResearchDocument, SourceKind};

const BM25_K1: f64 = 1.5;
const BM25_B: f64 = 0.75;
const MAX_CHUNK_CHARS: usize = 1_000;

/// Field weight for document title in BM25F (applied before TF saturation).
pub const FIELD_WEIGHT_TITLE: f64 = 3.0;
/// Field weight for hierarchical heading path in BM25F (applied before TF saturation).
pub const FIELD_WEIGHT_HEADING: f64 = 2.0;
/// Field weight for URL slug tokens in BM25F (applied before TF saturation).
pub const FIELD_WEIGHT_URL_SLUG: f64 = 1.5;
/// Field weight for chunk body text in BM25F (applied before TF saturation).
pub const FIELD_WEIGHT_BODY: f64 = 1.0;

/// Tunable BM25F field weights modeled after entity-graph ranked retrieval (`omnigraph`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bm25FieldWeights {
    /// Weight applied to document title tokens.
    pub title: f64,
    /// Weight applied to hierarchical heading breadcrumb tokens.
    pub heading: f64,
    /// Weight applied to URL path slug tokens.
    pub url_slug: f64,
    /// Weight applied to passage body tokens.
    pub body: f64,
}

impl Default for Bm25FieldWeights {
    fn default() -> Self {
        Self {
            title: FIELD_WEIGHT_TITLE,
            heading: FIELD_WEIGHT_HEADING,
            url_slug: FIELD_WEIGHT_URL_SLUG,
            body: FIELD_WEIGHT_BODY,
        }
    }
}

impl Bm25FieldWeights {
    /// Preset emphasizing entity titles and section headings for entity-graph lookup.
    #[must_use]
    pub const fn entity_graph() -> Self {
        Self {
            title: 3.5,
            heading: 2.5,
            url_slug: 1.5,
            body: 1.0,
        }
    }
}

/// Hapax legomena ratio threshold above which adaptive mode switches to `q`-log odds IDF.
pub const HAPAX_QLOG_THRESHOLD: f64 = 0.65;

/// A heading-delimited chunk annotated with its hierarchical `[H1, H2, H3]` breadcrumb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchicalChunk {
    /// Nearest Markdown heading above this chunk, if any.
    pub heading: Option<String>,
    /// Heading stack `[H1, H2, H3]` active for this chunk.
    pub heading_path: Vec<String>,
    /// Formatted context prefix `[Title | H1 > H2 > H3]` (empty if neither title nor headings exist).
    pub breadcrumb: String,
    /// Raw chunk body text without the breadcrumb prefix.
    pub body: String,
    /// Chunk text prefixed with the breadcrumb when non-empty.
    pub prefixed_text: String,
}

/// Raw heading-delimited chunk extracted from a single document before scoring.
#[derive(Debug, Clone)]
pub struct TextChunk {
    /// 1-based citation index for the owning source.
    pub citation_index: usize,
    /// Owning source URL.
    pub source_url: String,
    /// Normalized source domain.
    pub domain: String,
    /// Nearest Markdown heading above this chunk, if present.
    pub heading: Option<String>,
    /// Hierarchical heading breadcrumb stack `[H1, H2, H3]`.
    pub heading_path: Vec<String>,
    /// Formatted breadcrumb prefix `[Title | H1 > H2 > H3]`.
    pub breadcrumb: String,
    /// Prefixed chunk text content.
    pub text: String,
    /// Source category.
    pub source_kind: SourceKind,
    /// Precomputed BM25F weighted term frequencies (before TF saturation).
    weighted_tf: HashMap<String, f64>,
    /// Weighted pseudo-document length for BM25F length normalization.
    weighted_dl: f64,
    /// Distinct significant tokens across all fields (for DF and hapax estimation).
    unique_terms: HashSet<String>,
}

/// Deterministic fast token count estimator (`ceil(chars / 4)` bounded below by 1).
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    let chars = text.chars().count();
    if chars == 0 { 0 } else { chars.div_ceil(4) }
}

/// Splits a document body (or snippet fallback) into code-fence-safe heading chunks.
#[must_use]
pub fn chunk_markdown_by_heading(text: &str, max_chars: usize) -> Vec<(Option<String>, String)> {
    chunk_markdown_with_hierarchy("", text, max_chars)
        .into_iter()
        .map(|c| (c.heading, c.body))
        .collect()
}

/// Splits Markdown into code-fence-safe chunks while tracking the `[H1, H2, H3]` heading stack
/// and prepending `[Title | H1 > H2 > H3]` hierarchical context breadcrumbs.
#[must_use]
pub fn chunk_markdown_with_hierarchy(
    title: &str,
    text: &str,
    max_chars: usize,
) -> Vec<HierarchicalChunk> {
    let limit = max_chars.max(200);
    let clean_title = title.trim();
    let mut chunks: Vec<HierarchicalChunk> = Vec::new();
    // Track H1..=H3 slots cleanly.
    let mut heading_stack: [Option<String>; 3] = [None, None, None];
    let mut nearest_heading: Option<String> = None;
    let mut buffer = String::new();
    let mut in_fence = false;

    let flush = |chunks: &mut Vec<HierarchicalChunk>,
                 nearest: &Option<String>,
                 stack: &[Option<String>; 3],
                 buf: &mut String| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            let path: Vec<String> = stack.iter().filter_map(Clone::clone).collect();
            let breadcrumb = format_breadcrumb(clean_title, &path);
            let prefixed_text = if breadcrumb.is_empty() {
                trimmed.to_string()
            } else {
                format!("{breadcrumb}\n{trimmed}")
            };
            chunks.push(HierarchicalChunk {
                heading: nearest.clone(),
                heading_path: path,
                breadcrumb,
                body: trimmed.to_string(),
                prefixed_text,
            });
        }
        buf.clear();
    };

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            buffer.push_str(line);
            buffer.push('\n');
            continue;
        }

        if !in_fence && let Some((level, heading_text)) = parse_markdown_heading(trimmed) {
            flush(&mut chunks, &nearest_heading, &heading_stack, &mut buffer);
            if !heading_text.is_empty() {
                nearest_heading = Some(heading_text.clone());
                if level <= 3 {
                    let slot = level - 1;
                    heading_stack[slot] = Some(heading_text);
                    for deeper in &mut heading_stack[(slot + 1)..] {
                        *deeper = None;
                    }
                }
            }
            continue;
        }

        if !in_fence && buffer.len() + line.len() + 1 > limit && !buffer.trim().is_empty() {
            flush(&mut chunks, &nearest_heading, &heading_stack, &mut buffer);
        }

        if !trimmed.is_empty() || !buffer.is_empty() {
            buffer.push_str(line);
            buffer.push('\n');
        }
    }

    flush(&mut chunks, &nearest_heading, &heading_stack, &mut buffer);
    chunks
}

/// Formats a hierarchical context breadcrumb: `[Title | H1 > H2 > H3]`.
#[must_use]
pub fn format_breadcrumb(title: &str, heading_path: &[String]) -> String {
    let t = title.trim();
    let trail = heading_path.join(" > ");
    match (t.is_empty(), trail.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("[{t}]"),
        (true, false) => format!("[{trail}]"),
        (false, false) => format!("[{t} | {trail}]"),
    }
}

/// Extracts significant tokens from a URL path slug (ignoring scheme, host, query, and extensions).
#[must_use]
pub fn extract_url_slug_tokens(url: &str) -> Vec<String> {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    let path = if let Some(after_scheme) = without_query.split_once("://").map(|(_, rest)| rest) {
        after_scheme.split_once('/').map_or("", |(_, p)| p)
    } else {
        without_query
    };
    tokenize_significant(&path.replace(['/', '-', '_', '.'], " "))
        .into_iter()
        .filter(|t| !matches!(t.as_str(), "html" | "htm" | "md" | "php" | "index" | "aspx"))
        .collect()
}

/// Estimates hapax legomena density (`df == 1` count / total unique terms).
#[must_use]
pub fn estimate_hapax_density(df: &HashMap<String, usize>) -> f64 {
    if df.is_empty() {
        return 0.0;
    }
    let hapax = df.values().filter(|&&count| count == 1).count();
    hapax as f64 / df.len() as f64
}

/// Returns `true` when the query contains code/technical identifier patterns.
#[must_use]
pub fn looks_like_code_query(query: &str) -> bool {
    query.contains("::")
        || query.contains("->")
        || query.contains('_')
        || query.split_whitespace().any(|tok| {
            let chars: Vec<char> = tok.chars().collect();
            chars.len() >= 4
                && chars
                    .windows(2)
                    .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
        })
}

/// Resolves whether to use classic BM25 IDF or Tsallis `q`-log odds IDF.
#[must_use]
pub fn resolve_idf_mode(mode: IdfMode, query: &str, hapax_density: f64) -> IdfMode {
    match mode {
        IdfMode::Standard => IdfMode::Standard,
        IdfMode::QLog => IdfMode::QLog,
        IdfMode::Adaptive => {
            if hapax_density >= HAPAX_QLOG_THRESHOLD || looks_like_code_query(query) {
                IdfMode::QLog
            } else {
                IdfMode::Standard
            }
        }
    }
}

/// Computes positive IDF using either standard Robertson-Spärck Jones BM25 IDF
/// or Tsallis `q`-log odds IDF (`ln_q(x) = (x^(1-q) - 1) / (1 - q)`).
#[must_use]
pub fn compute_idf(doc_count: f64, df: f64, mode: IdfMode, hapax_density: f64) -> f64 {
    let odds_plus_one = ((doc_count - df + 0.5) / (df + 0.5) + 1.0).max(1.0 + f64::EPSILON);
    match mode {
        IdfMode::Standard | IdfMode::Adaptive => odds_plus_one.ln(),
        IdfMode::QLog => {
            // Derive deformation parameter q in [0.75, 0.96] from hapax density.
            let q = (0.96 - 0.21 * hapax_density.clamp(0.0, 1.0)).clamp(0.75, 0.96);
            let one_minus_q = 1.0 - q;
            (odds_plus_one.powf(one_minus_q) - 1.0) / one_minus_q
        }
    }
}

/// Compresses candidate documents into BM25F-ranked hierarchical heading passages
/// strictly within `budget_tokens` using adaptive `q`-log odds IDF.
/// Returns `(selected_passages, tokens_used)`.
#[must_use]
pub fn compress_passages_bm25(
    query: &str,
    docs: &[ResearchDocument],
    budget_tokens: usize,
) -> (Vec<CompressedPassage>, usize) {
    compress_passages_bm25_with_mode(query, docs, budget_tokens, IdfMode::Adaptive)
}

/// Compresses candidate documents into BM25F-ranked hierarchical heading passages
/// strictly within `budget_tokens` using an explicit [`IdfMode`].
#[optimize(speed)]
#[must_use]
pub fn compress_passages_bm25_with_mode(
    query: &str,
    docs: &[ResearchDocument],
    budget_tokens: usize,
    idf_mode: IdfMode,
) -> (Vec<CompressedPassage>, usize) {
    if docs.is_empty() || budget_tokens == 0 {
        return (Vec::new(), 0);
    }

    let query_tokens = tokenize_significant(query);
    let mut chunks = Vec::new();

    for (idx, doc) in docs.iter().enumerate() {
        let citation_index = idx + 1;
        let source_text = if !doc.body.trim().is_empty() {
            doc.body.as_str()
        } else {
            doc.snippet.as_str()
        };
        if source_text.trim().is_empty() {
            continue;
        }
        let title_tokens = tokenize_significant(&doc.title);
        let slug_tokens = extract_url_slug_tokens(&doc.url);

        for hchunk in chunk_markdown_with_hierarchy(&doc.title, source_text, MAX_CHUNK_CHARS) {
            let heading_tokens = tokenize_significant(&hchunk.heading_path.join(" "));
            let body_tokens = tokenize_significant(&hchunk.body);

            let (weighted_tf, weighted_dl, unique_terms) =
                build_bm25f_fields(&title_tokens, &heading_tokens, &slug_tokens, &body_tokens);
            if unique_terms.is_empty() {
                continue;
            }
            chunks.push(TextChunk {
                citation_index,
                source_url: doc.url.clone(),
                domain: doc.domain.clone(),
                heading: hchunk.heading,
                heading_path: hchunk.heading_path,
                breadcrumb: hchunk.breadcrumb,
                text: hchunk.prefixed_text,
                source_kind: doc.source_kind,
                weighted_tf,
                weighted_dl,
                unique_terms,
            });
        }
    }

    if chunks.is_empty() {
        return (Vec::new(), 0);
    }

    let doc_count = chunks.len() as f64;
    let avg_dl = chunks.iter().map(|c| c.weighted_dl).sum::<f64>() / doc_count;
    let mut df: HashMap<String, usize> = HashMap::new();
    for chunk in &chunks {
        for tok in &chunk.unique_terms {
            *df.entry(tok.clone()).or_insert(0) += 1;
        }
    }

    let hapax = estimate_hapax_density(&df);
    let effective_idf = resolve_idf_mode(idf_mode, query, hapax);

    let mut scored: Vec<(usize, f64)> = chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            let bm25f = score_chunk_bm25f(
                &query_tokens,
                chunk,
                doc_count,
                avg_dl,
                &df,
                effective_idf,
                hapax,
            );
            // Tiny tie-breaker favoring earlier/higher-RRF sources.
            let tie = 1.0 / (1.0 + chunk.citation_index as f64 * 100.0);
            (i, bm25f + tie)
        })
        .collect();

    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut selected = Vec::new();
    let mut used_tokens = 0usize;
    let mut per_source_count: HashMap<usize, usize> = HashMap::new();

    // First pass: prefer high-scoring chunks while allowing max 2 chunks per source.
    for &(chunk_idx, score) in &scored {
        if used_tokens >= budget_tokens {
            break;
        }
        let chunk = &chunks[chunk_idx];
        let count = per_source_count
            .get(&chunk.citation_index)
            .copied()
            .unwrap_or(0);
        if count >= 2 {
            continue;
        }
        let est = estimate_tokens(&chunk.text).max(1);
        if used_tokens + est > budget_tokens {
            continue;
        }
        used_tokens += est;
        *per_source_count.entry(chunk.citation_index).or_insert(0) += 1;
        selected.push(CompressedPassage {
            citation_index: chunk.citation_index,
            source_url: chunk.source_url.clone(),
            domain: chunk.domain.clone(),
            heading: chunk.heading.clone(),
            heading_path: chunk.heading_path.clone(),
            breadcrumb: (!chunk.breadcrumb.is_empty()).then(|| chunk.breadcrumb.clone()),
            text: chunk.text.clone(),
            bm25_score: score,
            token_estimate: est,
            source_kind: chunk.source_kind,
        });
    }

    (selected, used_tokens)
}

fn build_bm25f_fields(
    title_tokens: &[String],
    heading_tokens: &[String],
    slug_tokens: &[String],
    body_tokens: &[String],
) -> (HashMap<String, f64>, f64, HashSet<String>) {
    let mut weighted_tf: HashMap<String, f64> = HashMap::new();
    let mut unique_terms: HashSet<String> = HashSet::new();

    let mut add_field = |tokens: &[String], weight: f64| {
        for tok in tokens {
            *weighted_tf.entry(tok.clone()).or_insert(0.0) += weight;
            unique_terms.insert(tok.clone());
        }
    };

    add_field(title_tokens, FIELD_WEIGHT_TITLE);
    add_field(heading_tokens, FIELD_WEIGHT_HEADING);
    add_field(slug_tokens, FIELD_WEIGHT_URL_SLUG);
    add_field(body_tokens, FIELD_WEIGHT_BODY);

    let weighted_dl = weighted_tf.values().sum::<f64>();
    (weighted_tf, weighted_dl, unique_terms)
}

#[optimize(speed)]
fn score_chunk_bm25f(
    query_tokens: &[String],
    chunk: &TextChunk,
    doc_count: f64,
    avg_dl: f64,
    df: &HashMap<String, usize>,
    idf_mode: IdfMode,
    hapax_density: f64,
) -> f64 {
    if query_tokens.is_empty() || chunk.weighted_dl <= 0.0 || avg_dl <= 0.0 {
        return 0.0;
    }
    let norm = 1.0 - BM25_B + BM25_B * (chunk.weighted_dl / avg_dl);
    let mut score = 0.0;

    for qt in query_tokens {
        let freq = *chunk.weighted_tf.get(qt.as_str()).unwrap_or(&0.0);
        if freq == 0.0 {
            continue;
        }
        let n_q = *df.get(qt).unwrap_or(&0) as f64;
        let idf = compute_idf(doc_count, n_q, idf_mode, hapax_density);
        // BM25F saturates the field-weighted pseudo-TF:
        let sat_tf = (freq * (BM25_K1 + 1.0)) / (freq + BM25_K1 * norm);
        score += idf * sat_tf;
    }

    score
}

/// Builds a deterministic `head-middle-tail` (`40/30/30`) excerpt capped at
/// `max_chars` by reusing [`bs_extract::sample_head_middle_tail`].
#[must_use]
pub fn excerpt_head_middle_tail(text: &str, max_chars: usize) -> String {
    bs_extract::sample_head_middle_tail(text, max_chars)
}

/// Packs already-scored passages across documents strictly within `budget_tokens`
/// without splitting or dropping citation attribution.
///
/// Uses a two-pass rank-aware strategy:
/// 1. Select the highest-ranked passage from each distinct `citation_index` that fits.
/// 2. Fill remaining budget with the highest-ranked remaining passages that fit.
///
/// Returns `(packed_passages_in_rank_order, tokens_used)`.
#[optimize(speed)]
#[must_use]
pub fn pack_passages_budget(
    passages: &[CompressedPassage],
    budget_tokens: usize,
) -> (Vec<CompressedPassage>, usize) {
    if passages.is_empty() || budget_tokens == 0 {
        return (Vec::new(), 0);
    }

    let mut ranked: Vec<(usize, usize)> = passages
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let est = if p.token_estimate > 0 {
                p.token_estimate
            } else {
                estimate_tokens(&p.text).max(1)
            };
            (idx, est)
        })
        .collect();

    ranked.sort_by(|&(ia, _), &(ib, _)| {
        let a = &passages[ia];
        let b = &passages[ib];
        b.bm25_score
            .total_cmp(&a.bm25_score)
            .then_with(|| a.citation_index.cmp(&b.citation_index))
            .then_with(|| ia.cmp(&ib))
    });

    let mut selected_flags = vec![false; passages.len()];
    let mut seen_citations: HashSet<usize> = HashSet::new();
    let mut used_tokens = 0usize;

    // Pass 1: maximize cross-document coverage by taking the top passage per citation first.
    for &(idx, est) in &ranked {
        if used_tokens >= budget_tokens {
            break;
        }
        let cit = passages[idx].citation_index;
        if seen_citations.contains(&cit) || used_tokens + est > budget_tokens {
            continue;
        }
        seen_citations.insert(cit);
        selected_flags[idx] = true;
        used_tokens += est;
    }

    // Pass 2: fill remaining budget in rank order.
    for &(idx, est) in &ranked {
        if used_tokens >= budget_tokens {
            break;
        }
        if selected_flags[idx] || used_tokens + est > budget_tokens {
            continue;
        }
        selected_flags[idx] = true;
        used_tokens += est;
    }

    let packed: Vec<CompressedPassage> = ranked
        .into_iter()
        .filter_map(|(idx, est)| {
            if selected_flags[idx] {
                let mut p = passages[idx].clone();
                p.token_estimate = est;
                Some(p)
            } else {
                None
            }
        })
        .collect();

    (packed, used_tokens)
}

/// Returns sorted, deduplicated 1-based `citation_index` references strictly
/// scoped to the passages inside a single rendered block (`regulated-rag`).
#[must_use]
pub fn block_source_refs(passages: &[CompressedPassage]) -> Vec<usize> {
    let mut refs: Vec<usize> = passages.iter().map(|p| p.citation_index).collect();
    refs.sort_unstable();
    refs.dedup();
    refs
}

/// Packs passages within `budget_tokens` via [`pack_passages_budget`]. When no
/// single passage fits whole inside the budget and `max_excerpt_chars > 0`,
/// falls back to a `head-middle-tail` (`40/30/30`) excerpt of the top-ranked
/// passage truncated cleanly to fit `budget_tokens`.
#[must_use]
pub fn pack_passages_with_excerpt_fallback(
    passages: &[CompressedPassage],
    budget_tokens: usize,
    max_excerpt_chars: usize,
) -> (Vec<CompressedPassage>, usize) {
    let (packed, used) = pack_passages_budget(passages, budget_tokens);
    if !packed.is_empty() || passages.is_empty() || budget_tokens == 0 || max_excerpt_chars == 0 {
        return (packed, used);
    }

    let best = passages
        .iter()
        .enumerate()
        .max_by(|(ia, a), (ib, b)| {
            a.bm25_score
                .total_cmp(&b.bm25_score)
                .then_with(|| b.citation_index.cmp(&a.citation_index))
                .then_with(|| ib.cmp(ia))
        })
        .map(|(_, p)| p);

    let Some(top) = best else {
        return (Vec::new(), 0);
    };

    let char_cap = max_excerpt_chars.min(budget_tokens.saturating_mul(4));
    let excerpt = excerpt_head_middle_tail(&top.text, char_cap);
    let est = estimate_tokens(&excerpt).max(1);
    if est > budget_tokens {
        return (Vec::new(), 0);
    }
    let mut p = top.clone();
    p.text = excerpt;
    p.token_estimate = est;
    (vec![p], est)
}

fn parse_markdown_heading(line: &str) -> Option<(usize, String)> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        let text = line[hashes..].trim().to_string();
        Some((hashes, text))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ResearchAngle;

    fn mk_doc(url: &str, domain: &str, title: &str, body: &str) -> ResearchDocument {
        ResearchDocument {
            url: url.to_string(),
            domain: domain.to_string(),
            title: title.to_string(),
            snippet: String::new(),
            body: body.to_string(),
            source_kind: SourceKind::Web,
            engine: "test".to_string(),
            published_year: Some(2026),
            published_date: Some("2026-01-01".to_string()),
            rrf_score: 0.1,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        }
    }

    #[test]
    fn chunks_preserve_heading_and_code_fences() {
        let md =
            "# Intro\nHello world.\n\n## Code\n```rust\n# not a heading\nfn main() {}\n```\nDone.";
        let chunks = chunk_markdown_by_heading(md, 1000);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].0.as_deref(), Some("Intro"));
        assert_eq!(chunks[1].0.as_deref(), Some("Code"));
        assert!(chunks[1].1.contains("# not a heading"));
    }

    #[test]
    fn hierarchical_breadcrumbs_track_h1_h2_h3_stack() {
        let md = "# Engine\nTop.\n## Search\nMid.\n### BM25F\nLeaf.\n## Cache\nReset H3.";
        let chunks = chunk_markdown_with_hierarchy("Beast Guide", md, 1000);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].breadcrumb, "[Beast Guide | Engine]");
        assert_eq!(chunks[1].breadcrumb, "[Beast Guide | Engine > Search]");
        assert_eq!(
            chunks[2].breadcrumb,
            "[Beast Guide | Engine > Search > BM25F]"
        );
        assert!(
            chunks[2]
                .prefixed_text
                .starts_with("[Beast Guide | Engine > Search > BM25F]\n")
        );
        assert_eq!(chunks[3].breadcrumb, "[Beast Guide | Engine > Cache]");
        assert_eq!(chunks[3].heading_path, vec!["Engine", "Cache"]);
    }

    #[test]
    fn bm25f_prefers_title_heading_and_slug_matches_over_body_only() {
        let body_only = mk_doc(
            "https://example.org/general-notes",
            "example.org",
            "General Notes",
            "# Misc\nDiscusses quicksort briefly among unrelated database topics and networking notes.",
        );
        let field_rich = mk_doc(
            "https://example.org/quicksort-guide",
            "example.org",
            "Quicksort Partitioning",
            "# Quicksort\nOverview of partitioning schemes and pivot choices.",
        );
        let (passages, _) = compress_passages_bm25("quicksort", &[body_only, field_rich], 200);
        assert!(passages.len() >= 2);
        assert_eq!(passages[0].citation_index, 2);
        assert!(passages[0].bm25_score > passages[1].bm25_score);
        assert_eq!(
            passages[0].breadcrumb.as_deref(),
            Some("[Quicksort Partitioning | Quicksort]")
        );
    }

    #[test]
    fn q_log_idf_activates_on_code_queries_and_high_hapax() {
        let mut df = HashMap::new();
        df.insert("alpha".to_string(), 1);
        df.insert("beta".to_string(), 1);
        df.insert("gamma".to_string(), 1);
        df.insert("common".to_string(), 4);
        let hapax = estimate_hapax_density(&df);
        assert!((hapax - 0.75).abs() < 1e-9);
        assert_eq!(
            resolve_idf_mode(IdfMode::Adaptive, "async runtime", hapax),
            IdfMode::QLog
        );
        assert_eq!(
            resolve_idf_mode(IdfMode::Adaptive, "tokio::sync::Mutex", 0.1),
            IdfMode::QLog
        );
        assert_eq!(
            resolve_idf_mode(IdfMode::Adaptive, "rust async", 0.2),
            IdfMode::Standard
        );

        let std_idf = compute_idf(100.0, 1.0, IdfMode::Standard, hapax);
        let q_idf = compute_idf(100.0, 1.0, IdfMode::QLog, hapax);
        assert!(q_idf > std_idf);
        assert!(q_idf.is_finite());
    }

    #[test]
    fn bm25_compression_respects_token_budget_and_ranks_relevant_first() {
        let doc1 = mk_doc(
            "https://a.example/perf",
            "a.example",
            "Doc",
            "# Benchmarks\nRust async runtime achieved 420k req/sec throughput with low tail latency.\n\n# Cooking\nBoil pasta for ten minutes in salted water.",
        );
        let doc2 = mk_doc(
            "https://b.example/other",
            "b.example",
            "Doc",
            "# Gardening\nTomatoes prefer full sun and well-drained soil across summer months.",
        );
        let budget = 40;
        let (passages, used) =
            compress_passages_bm25("rust async throughput latency", &[doc1, doc2], budget);
        assert!(!passages.is_empty());
        assert!(used <= budget);
        assert_eq!(passages[0].heading.as_deref(), Some("Benchmarks"));
        assert_eq!(passages[0].citation_index, 1);
    }

    #[test]
    fn pack_passages_budget_is_rank_aware_cross_doc_and_preserves_citations() {
        let mk_passage =
            |citation_index: usize, score: f64, tokens: usize, text: &str| CompressedPassage {
                citation_index,
                source_url: format!("https://example.org/{citation_index}"),
                domain: "example.org".to_string(),
                heading: Some("H".to_string()),
                heading_path: vec!["H".to_string()],
                breadcrumb: None,
                text: text.to_string(),
                bm25_score: score,
                token_estimate: tokens,
                source_kind: SourceKind::Web,
            };

        let input = vec![
            mk_passage(1, 5.0, 20, "doc 1 top"),
            mk_passage(1, 4.5, 20, "doc 1 second"),
            mk_passage(2, 4.0, 20, "doc 2 top"),
            mk_passage(3, 3.0, 25, "doc 3 too big"),
        ];

        let (packed, used) = pack_passages_budget(&input, 45);
        assert_eq!(used, 40);
        assert_eq!(packed.len(), 2);
        // Cross-doc pass picks top passage from citation 1 and citation 2 rather than two from citation 1.
        assert_eq!(packed[0].citation_index, 1);
        assert_eq!(packed[0].text, "doc 1 top");
        assert_eq!(packed[1].citation_index, 2);
        assert_eq!(packed[1].text, "doc 2 top");
    }

    #[test]
    fn excerpt_head_middle_tail_reuses_bs_extract_40_30_30() {
        let mut text = String::new();
        text.push_str(&"H".repeat(200));
        text.push_str(&"M".repeat(200));
        text.push_str(&"T".repeat(200));

        let excerpt = excerpt_head_middle_tail(&text, 110);
        assert_eq!(excerpt.chars().count(), 110);
        let parts: Vec<&str> = excerpt.split("\n...\n").collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].chars().count(), 40);
        assert_eq!(parts[1].chars().count(), 30);
        assert_eq!(parts[2].chars().count(), 30);
    }

    #[test]
    fn block_source_refs_are_sorted_unique_and_block_scoped() {
        let mk_p = |cit: usize, text: &str| CompressedPassage {
            citation_index: cit,
            source_url: format!("https://example.org/{cit}"),
            domain: "example.org".to_string(),
            heading: None,
            heading_path: Vec::new(),
            breadcrumb: None,
            text: text.to_string(),
            bm25_score: 1.0,
            token_estimate: 5,
            source_kind: SourceKind::Web,
        };
        let block_a = vec![mk_p(3, "a"), mk_p(1, "b"), mk_p(3, "c")];
        let block_b = vec![mk_p(2, "d")];
        assert_eq!(block_source_refs(&block_a), vec![1, 3]);
        assert_eq!(block_source_refs(&block_b), vec![2]);
        assert!(block_source_refs(&[]).is_empty());
    }

    #[test]
    fn pack_passages_with_excerpt_fallback_shrinks_oversized_top_passage() {
        let big = CompressedPassage {
            citation_index: 2,
            source_url: "https://example.org/2".to_string(),
            domain: "example.org".to_string(),
            heading: Some("Big".to_string()),
            heading_path: vec!["Big".to_string()],
            breadcrumb: None,
            text: "A".repeat(400),
            bm25_score: 9.0,
            token_estimate: 100,
            source_kind: SourceKind::Web,
        };
        let (packed, used) = pack_passages_with_excerpt_fallback(&[big], 25, 100);
        assert_eq!(packed.len(), 1);
        assert!(used <= 25);
        assert_eq!(packed[0].citation_index, 2);
        assert!(packed[0].text.contains("..."));
    }
}
