#![forbid(unsafe_code)]
//! Deterministic zero-LLM multi-angle query decomposition and depth expansion.

use std::collections::{BTreeMap, HashSet};

use crate::types::{AngleQuery, ResearchAngle, ResearchDocument};

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "how", "in", "is", "it", "of",
    "on", "or", "that", "the", "this", "to", "what", "when", "where", "which", "who", "why",
    "with", "vs", "about", "into", "over", "under", "between", "after", "before", "their", "there",
    "these", "those", "have", "has", "had", "was", "were", "will", "would", "can", "could",
    "should", "may", "might", "also", "more", "most", "some", "such", "than", "then", "they",
    "them", "our", "your", "new", "use", "using", "used", "based", "data", "page", "docs", "read",
    "http", "https", "www", "com", "org", "net", "html",
];

/// Decomposes a user topic into 5 deterministic research angles with zero LLM calls:
/// overview, benchmarks/numbers, critiques/risks, specs/papers, and recency.
#[must_use]
pub fn decompose_query(query: &str, reference_year: u16) -> Vec<AngleQuery> {
    let base = normalize_query(query);
    if base.is_empty() {
        return Vec::new();
    }
    vec![
        AngleQuery {
            angle: ResearchAngle::Overview,
            query: format!("{base} overview architecture"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Benchmarks,
            query: format!("{base} benchmark metrics performance numbers"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Critiques,
            query: format!("{base} limitations risks criticism tradeoffs"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Papers,
            query: format!("{base} specification RFC paper study"),
            depth: 1,
        },
        AngleQuery {
            angle: ResearchAngle::Recency,
            query: format!("{base} {reference_year} updates release"),
            depth: 1,
        },
    ]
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
            format!(
                "{} {} {}",
                doc.title,
                doc.snippet,
                &doc.body[..doc.body.len().min(1200)]
            )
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

/// Extracts candidate outbound HTTP(S) URLs from raw Markdown or plain text.
#[must_use]
pub fn extract_outbound_links(text: &str, max_links: usize) -> Vec<String> {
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
}
