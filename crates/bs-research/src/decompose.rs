#![forbid(unsafe_code)]
//! Deterministic zero-LLM multi-angle query decomposition and depth expansion.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::types::{AngleQuery, ResearchAngle, ResearchDocument};

/// A zero-LLM Pass-2 expansion suggestion produced by BM25 entity chaining over Pass-1 docs.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityHopSuggestion {
    /// Extracted entity or technical keyword.
    pub entity: String,
    /// BM25-weighted salience score across Pass-1 documents.
    pub score: f64,
    /// Proposed Pass-2 search query combining the original query and `entity`.
    pub query: String,
}

const STOPWORDS: &[&str] = &[
    "a",
    "an",
    "and",
    "are",
    "as",
    "at",
    "be",
    "by",
    "for",
    "from",
    "how",
    "in",
    "is",
    "it",
    "of",
    "on",
    "or",
    "that",
    "the",
    "this",
    "to",
    "what",
    "when",
    "where",
    "which",
    "who",
    "why",
    "with",
    "vs",
    "versus",
    "compare",
    "comparing",
    "comparison",
    "contrast",
    "about",
    "into",
    "over",
    "under",
    "between",
    "after",
    "before",
    "their",
    "there",
    "these",
    "those",
    "have",
    "has",
    "had",
    "was",
    "were",
    "will",
    "would",
    "can",
    "could",
    "should",
    "may",
    "might",
    "also",
    "more",
    "most",
    "some",
    "such",
    "than",
    "then",
    "they",
    "them",
    "our",
    "your",
    "new",
    "use",
    "using",
    "used",
    "based",
    "data",
    "page",
    "docs",
    "read",
    "http",
    "https",
    "www",
    "com",
    "org",
    "net",
    "html",
];

/// Decomposes a user topic into 5 deterministic research angles with zero LLM calls:
/// overview, benchmarks/numbers, critiques/risks, specs/papers, and recency.
#[must_use]
pub fn decompose_query(query: &str, reference_year: u16) -> Vec<AngleQuery> {
    let base = normalize_query(query);
    if base.is_empty() {
        return Vec::new();
    }
    let core = strip_leading_comparison_verbs(&base);
    vec![
        AngleQuery {
            angle: ResearchAngle::Overview,
            query: format!("{core} overview architecture"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Benchmarks,
            query: format!("{core} benchmark metrics performance numbers"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Critiques,
            query: format!("{core} limitations risks criticism tradeoffs"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Papers,
            query: format!("{core} specification RFC paper study"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Recency,
            query: format!("{core} {reference_year} updates release"),
            depth: 1,
        },
    ]
}

fn strip_leading_comparison_verbs(base: &str) -> &str {
    let mut rest = base.trim();
    loop {
        let lower = rest.to_ascii_lowercase();
        let next = if lower.starts_with("comparison of ") {
            Some(&rest[14..])
        } else if lower.starts_with("compare ") {
            Some(&rest[8..])
        } else if lower.starts_with("comparing ") {
            Some(&rest[10..])
        } else if lower.starts_with("contrast ") {
            Some(&rest[9..])
        } else {
            None
        };
        match next.map(str::trim) {
            Some(trimmed) if !trimmed.is_empty() => rest = trimmed,
            _ => break,
        }
    }
    rest
}

/// Generates deterministic follow-up queries for recursive depth `>= 2`
/// by extracting salient entities and technical terms from top-ranked documents.
#[must_use]
pub fn expand_queries_from_docs(
    original_query: &str,
    docs: &[ResearchDocument],
    seen_queries: &HashSet<String>,
    depth: u8,
    max_new: usize,
) -> Vec<AngleQuery> {
    if max_new == 0 || docs.is_empty() {
        return Vec::new();
    }

    let base = normalize_query(original_query);
    let base_tokens: HashSet<String> = tokenize_significant(&base).into_iter().collect();
    let mut term_scores: BTreeMap<String, usize> = BTreeMap::new();

    for (rank, doc) in docs.iter().take(10).enumerate() {
        let weight = 10usize.saturating_sub(rank).max(1);
        let text = if doc.body.is_empty() {
            format!("{} {}", doc.title, doc.snippet)
        } else {
            let end = doc.body.floor_char_boundary(1200);
            format!("{} {} {}", doc.title, doc.snippet, &doc.body[..end])
        };
        let mut seen_in_doc = HashSet::new();
        for term in extract_salient_terms(&text) {
            let lower = term.to_ascii_lowercase();
            if base_tokens.contains(&lower)
                || lower.len() < 4
                || STOPWORDS.contains(&lower.as_str())
            {
                continue;
            }
            if seen_in_doc.insert(lower.clone()) {
                *term_scores.entry(lower).or_insert(0) += weight;
            }
        }
    }

    let mut ranked_terms: Vec<(String, usize)> = term_scores.into_iter().collect();
    ranked_terms.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut expanded = Vec::new();
    let mut local_seen = seen_queries.clone();

    for (term, _score) in ranked_terms {
        if expanded.len() >= max_new {
            break;
        }
        let candidate = format!("{base} {term}");
        let key = candidate.to_ascii_lowercase();
        if local_seen.insert(key) {
            expanded.push(AngleQuery {
                angle: ResearchAngle::Expansion,
                query: candidate,
                depth,
            });
        }
    }

    expanded
}

/// Extracts top Pass-1 entities/keywords using lightweight BM25 weighting (zero LLM)
/// to chain into Pass-2 query suggestions.
#[must_use]
pub fn extract_top_entities_bm25(
    original_query: &str,
    docs: &[ResearchDocument],
    max_entities: usize,
) -> Vec<EntityHopSuggestion> {
    if max_entities == 0 || docs.is_empty() {
        return Vec::new();
    }
    let base = normalize_query(original_query);
    let base_tokens: HashSet<String> = tokenize_significant(&base).into_iter().collect();
    let sample: Vec<&ResearchDocument> = docs.iter().take(12).collect();
    let n_docs = sample.len() as f64;

    let mut per_doc_tf: Vec<HashMap<String, f64>> = Vec::with_capacity(sample.len());
    let mut df: HashMap<String, usize> = HashMap::new();
    let mut display_form: BTreeMap<String, String> = BTreeMap::new();

    for doc in &sample {
        let mut tf: HashMap<String, f64> = HashMap::new();
        let body_slice = if doc.body.is_empty() {
            ""
        } else {
            let end = doc.body.floor_char_boundary(1_500);
            &doc.body[..end]
        };

        let mut add_terms = |text: &str, field_boost: f64| {
            for raw in extract_salient_terms(text) {
                let lower = raw.to_ascii_lowercase();
                if base_tokens.contains(&lower)
                    || lower.len() < 4
                    || STOPWORDS.contains(&lower.as_str())
                {
                    continue;
                }
                display_form.entry(lower.clone()).or_insert(raw);
                *tf.entry(lower).or_insert(0.0) += field_boost;
            }
        };

        add_terms(&doc.title, 2.5);
        add_terms(&doc.snippet, 1.5);
        add_terms(body_slice, 1.0);

        for term in tf.keys() {
            *df.entry(term.clone()).or_insert(0) += 1;
        }
        per_doc_tf.push(tf);
    }

    let avg_dl = per_doc_tf
        .iter()
        .map(|m| m.values().sum::<f64>())
        .sum::<f64>()
        / n_docs.max(1.0);
    if avg_dl <= 0.0 {
        return Vec::new();
    }

    let k1 = 1.2;
    let b = 0.75;
    let mut total_score: BTreeMap<String, f64> = BTreeMap::new();
    for (rank, tf) in per_doc_tf.iter().enumerate() {
        let dl: f64 = tf.values().sum();
        let rank_boost = 1.0 + 1.0 / (rank as f64 + 2.0);
        for (term, &freq) in tf {
            let n_q = *df.get(term).unwrap_or(&0) as f64;
            let idf = ((n_docs - n_q + 0.5) / (n_q + 0.5) + 1.0).ln();
            let norm = k1 * (1.0 - b + b * (dl / avg_dl));
            let bm25 = idf * (freq * (k1 + 1.0)) / (freq + norm);
            *total_score.entry(term.clone()).or_insert(0.0) += bm25 * rank_boost;
        }
    }

    let mut ranked: Vec<(String, f64)> = total_score.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    ranked
        .into_iter()
        .take(max_entities)
        .map(|(lower, score)| {
            let entity = display_form.get(&lower).cloned().unwrap_or(lower.clone());
            let query = format!("{base} {lower}");
            EntityHopSuggestion {
                entity,
                score,
                query,
            }
        })
        .collect()
}

/// Extracts candidate outbound HTTP(S) URLs from raw Markdown or plain text.
#[must_use]
pub fn extract_outbound_links(text: &str, max_links: usize) -> Vec<String> {
    if max_links == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut rest = text;

    while let Some(pos) = rest.find("http://").or_else(|| rest.find("https://")) {
        let after = &rest[pos..];
        let end = after
            .find(|c: char| {
                c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\'' | ',' | ';' | '`')
            })
            .unwrap_or(after.len());
        let candidate = after[..end].trim_end_matches('.');
        if candidate.len() > 10 && seen.insert(candidate.to_string()) {
            out.push(candidate.to_string());
            if out.len() >= max_links {
                break;
            }
        }
        rest = &after[end..];
    }

    out
}

/// Normalizes whitespace and strips stray outer punctuation from a query string.
#[must_use]
pub fn normalize_query(query: &str) -> String {
    query
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | '!' | '?')))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tokenizes text into lowercase significant alphanumeric terms (stopwords removed).
#[must_use]
pub fn tokenize_significant(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
        .map(|t| {
            t.trim_matches(|c: char| c == '-' || c == '_')
                .to_ascii_lowercase()
        })
        .filter(|t| t.len() >= 2 && !STOPWORDS.contains(&t.as_str()))
        .collect()
}

fn extract_salient_terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for token in text.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_') {
        let clean = token.trim_matches(|c: char| c == '-' || c == '_');
        if clean.len() < 4 || clean.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // Prefer acronyms, CamelCase/capitalized entities, hyphenated compounds, or longer technical tokens.
        let is_acronyms_or_cap = clean.chars().next().is_some_and(char::is_uppercase)
            && clean.chars().skip(1).any(char::is_alphanumeric);
        let is_compound = clean.contains('-') || clean.contains('_');
        let is_technical = clean.len() >= 7;
        if is_acronyms_or_cap || is_compound || is_technical {
            out.push(clean.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SourceKind;

    #[test]
    fn decomposes_into_five_deterministic_angles() {
        let angles = decompose_query("  WebAssembly WASI runtime? ", 2026);
        assert_eq!(angles.len(), 5);
        assert_eq!(angles[0].angle, ResearchAngle::Overview);
        assert_eq!(angles[1].angle, ResearchAngle::Benchmarks);
        assert_eq!(angles[2].angle, ResearchAngle::Critiques);
        assert_eq!(angles[3].angle, ResearchAngle::Papers);
        assert_eq!(angles[4].angle, ResearchAngle::Recency);
        assert!(angles[4].query.contains("2026"));
        assert!(
            angles
                .iter()
                .all(|a| a.depth == 1 && !a.query.contains('?'))
        );
    }

    #[test]
    fn expands_queries_from_top_docs_without_duplicates() {
        let doc = ResearchDocument {
            url: "https://example.org/wasi".to_string(),
            domain: "example.org".to_string(),
            title: "ComponentModel and Wasmtime".to_string(),
            snippet: "Benchmarking sandboxing and ComponentModel overhead.".to_string(),
            body: String::new(),
            source_kind: SourceKind::Web,
            engine: "duckduckgo".to_string(),
            published_year: Some(2025),
            published_date: Some("2025".to_string()),
            rrf_score: 0.5,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        };
        let seen = HashSet::new();
        let expanded = expand_queries_from_docs("WASI", &[doc], &seen, 2, 2);
        assert_eq!(expanded.len(), 2);
        assert!(
            expanded
                .iter()
                .all(|a| a.angle == ResearchAngle::Expansion && a.depth == 2)
        );
        assert!(expanded.iter().any(|a| a.query.contains("componentmodel")));
    }

    #[test]
    fn extracts_two_hop_bm25_entity_suggestions() {
        let docs = vec![
            ResearchDocument {
                url: "https://a.example/1".to_string(),
                domain: "a.example".to_string(),
                title: "Wasmtime ComponentModel Runtime".to_string(),
                snippet: "Evaluating Wasmtime sandboxing overhead and Cranelift compilation."
                    .to_string(),
                body: "Cranelift codegen reduces startup latency in Wasmtime deployments."
                    .to_string(),
                source_kind: SourceKind::Web,
                engine: "test".to_string(),
                published_year: Some(2026),
                published_date: Some("2026-02-01".to_string()),
                rrf_score: 0.9,
                depth: 1,
                origin_angle: ResearchAngle::Overview,
                outbound_links: Vec::new(),
            },
            ResearchDocument {
                url: "https://b.example/2".to_string(),
                domain: "b.example".to_string(),
                title: "Cranelift Performance Study".to_string(),
                snippet: "Comparing Cranelift and LLVM backends for WebAssembly.".to_string(),
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "test".to_string(),
                published_year: Some(2026),
                published_date: Some("2026-03-01".to_string()),
                rrf_score: 0.8,
                depth: 1,
                origin_angle: ResearchAngle::Benchmarks,
                outbound_links: Vec::new(),
            },
        ];
        let hops = extract_top_entities_bm25("WebAssembly", &docs, 3);
        assert_eq!(hops.len(), 3);
        assert!(hops.iter().all(|h| h.score > 0.0));
        assert!(
            hops.iter()
                .any(|h| h.query.contains("cranelift") || h.query.contains("wasmtime"))
        );
    }

    #[test]
    fn extracts_outbound_links_cleanly() {
        let md = "See [spec](https://wasi.dev/docs/), and also https://arxiv.org/abs/2401.00001.";
        let links = extract_outbound_links(md, 5);
        assert_eq!(
            links,
            vec![
                "https://wasi.dev/docs/".to_string(),
                "https://arxiv.org/abs/2401.00001".to_string()
            ]
        );
    }

    #[test]
    fn decompose_strips_leading_comparison_verbs_and_handles_multibyte_body() {
        let angles = decompose_query("compare rust async runtimes tokio vs smol", 2026);
        assert_eq!(angles.len(), 5);
        for a in &angles {
            assert!(!a.query.starts_with("compare "), "got: {}", a.query);
            assert!(a.query.contains("rust async runtimes tokio vs smol"));
        }
        assert_eq!(strip_leading_comparison_verbs("compare"), "compare");
        assert!(
            !tokenize_significant("compare comparison versus tokio")
                .contains(&"compare".to_string())
        );

        let doc = ResearchDocument {
            url: "https://example.org/utf8".to_string(),
            domain: "example.org".to_string(),
            title: "Async Runtimes".to_string(),
            snippet: "Tokio and Smol".to_string(),
            body: "🦀".repeat(500), // 2000 bytes, crosses 1200 & 1500 mid-char
            source_kind: SourceKind::Web,
            engine: "test".to_string(),
            published_year: Some(2026),
            published_date: Some("2026".to_string()),
            rrf_score: 0.5,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        };
        let _ =
            expand_queries_from_docs("tokio", std::slice::from_ref(&doc), &HashSet::new(), 2, 2);
        let _ = extract_top_entities_bm25("tokio", &[doc], 2);
    }
}
