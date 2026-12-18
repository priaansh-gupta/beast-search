#![forbid(unsafe_code)]
//! In-process Okapi BM25 heading-chunk passage compression under a token budget.

use std::collections::HashMap;

use crate::decompose::tokenize_significant;
use crate::types::{CompressedPassage, ResearchDocument, SourceKind};

const BM25_K1: f64 = 1.5;
const BM25_B: f64 = 0.75;
const MAX_CHUNK_CHARS: usize = 1_000;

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
    /// Chunk text content.
    pub text: String,
    /// Source category.
    pub source_kind: SourceKind,
    /// Tokenized terms for BM25 scoring.
    tokens: Vec<String>,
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
    let limit = max_chars.max(200);
    let mut chunks: Vec<(Option<String>, String)> = Vec::new();
    let mut current_heading: Option<String> = None;
    let mut buffer = String::new();
    let mut in_fence = false;

    let flush =
        |chunks: &mut Vec<(Option<String>, String)>, heading: &Option<String>, buf: &mut String| {
            let trimmed = buf.trim();
            if !trimmed.is_empty() {
                chunks.push((heading.clone(), trimmed.to_string()));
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

        if !in_fence && is_markdown_heading(trimmed) {
            flush(&mut chunks, &current_heading, &mut buffer);
            let h = trimmed.trim_start_matches('#').trim().to_string();
            current_heading = (!h.is_empty()).then_some(h);
            continue;
        }

        if !in_fence && buffer.len() + line.len() + 1 > limit && !buffer.trim().is_empty() {
            flush(&mut chunks, &current_heading, &mut buffer);
        }

        if !trimmed.is_empty() || !buffer.is_empty() {
            buffer.push_str(line);
            buffer.push('\n');
        }
    }

    flush(&mut chunks, &current_heading, &mut buffer);
    chunks
}

/// Compresses candidate documents into BM25-ranked heading passages strictly
/// within `budget_tokens`. Returns `(selected_passages, tokens_used)`.
#[must_use]
pub fn compress_passages_bm25(
    query: &str,
    docs: &[ResearchDocument],
    budget_tokens: usize,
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
        for (heading, body) in chunk_markdown_by_heading(source_text, MAX_CHUNK_CHARS) {
            let mut combined = String::new();
            if let Some(h) = &heading {
                combined.push_str(h);
                combined.push(' ');
            }
            combined.push_str(&body);
            let tokens = tokenize_significant(&combined);
            if tokens.is_empty() {
                continue;
            }
            chunks.push(TextChunk {
                citation_index,
                source_url: doc.url.clone(),
                domain: doc.domain.clone(),
                heading,
                text: body,
                source_kind: doc.source_kind,
                tokens,
            });
        }
    }

    if chunks.is_empty() {
        return (Vec::new(), 0);
    }

    let doc_count = chunks.len() as f64;
    let avg_dl = chunks.iter().map(|c| c.tokens.len()).sum::<usize>() as f64 / doc_count;
    let mut df: HashMap<String, usize> = HashMap::new();
    for chunk in &chunks {
        let mut seen = HashMap::<&str, ()>::new();
        for tok in &chunk.tokens {
            if seen.insert(tok.as_str(), ()).is_none() {
                *df.entry(tok.clone()).or_insert(0) += 1;
            }
        }
    }

    let mut scored: Vec<(usize, f64)> = chunks
        .iter()
        .enumerate()
        .map(|(i, chunk)| {
            let bm25 = score_chunk_bm25(&query_tokens, &chunk.tokens, doc_count, avg_dl, &df);
            // Tiny tie-breaker favoring earlier/higher-RRF sources.
            let tie = 1.0 / (1.0 + chunk.citation_index as f64 * 100.0);
            (i, bm25 + tie)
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
            text: chunk.text.clone(),
            bm25_score: score,
            token_estimate: est,
            source_kind: chunk.source_kind,
        });
    }

    (selected, used_tokens)
}

fn score_chunk_bm25(
    query_tokens: &[String],
    doc_tokens: &[String],
    doc_count: f64,
    avg_dl: f64,
    df: &HashMap<String, usize>,
) -> f64 {
    if query_tokens.is_empty() || doc_tokens.is_empty() || avg_dl <= 0.0 {
        return 0.0;
    }
    let mut tf: HashMap<&str, usize> = HashMap::new();
    for tok in doc_tokens {
        *tf.entry(tok.as_str()).or_insert(0) += 1;
    }
    let dl = doc_tokens.len() as f64;
    let mut score = 0.0;

    for qt in query_tokens {
        let freq = *tf.get(qt.as_str()).unwrap_or(&0) as f64;
        if freq == 0.0 {
            continue;
        }
        let n_q = *df.get(qt).unwrap_or(&0) as f64;
        let idf = ((doc_count - n_q + 0.5) / (n_q + 0.5) + 1.0).ln();
        let denom = freq + BM25_K1 * (1.0 - BM25_B + BM25_B * (dl / avg_dl));
        score += idf * (freq * (BM25_K1 + 1.0)) / denom;
    }

    score
}

fn is_markdown_heading(line: &str) -> bool {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ResearchAngle;

    fn mk_doc(url: &str, domain: &str, body: &str) -> ResearchDocument {
        ResearchDocument {
            url: url.to_string(),
            domain: domain.to_string(),
            title: "Doc".to_string(),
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
    fn bm25_compression_respects_token_budget_and_ranks_relevant_first() {
        let doc1 = mk_doc(
            "https://a.example/perf",
            "a.example",
            "# Benchmarks\nRust async runtime achieved 420k req/sec throughput with low tail latency.\n\n# Cooking\nBoil pasta for ten minutes in salted water.",
        );
        let doc2 = mk_doc(
            "https://b.example/other",
            "b.example",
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
}
