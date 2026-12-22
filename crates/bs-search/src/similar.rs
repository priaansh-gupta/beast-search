#![forbid(unsafe_code)]
//! Zero-LLM query expansion for `--similar <url>` fan-out searches.
//!
//! Extracts weighted term-frequency (TF) keywords from a fetched page's title,
//! headings, and URL path slug, then emits compact, deduplicated search queries
//! suitable for finding topically related pages without calling an LLM.

use std::collections::{HashMap, HashSet};

use crate::url_norm::normalized_host;

const TITLE_WEIGHT: f64 = 3.0;
const HEADING_WEIGHT: f64 = 2.0;
const SLUG_WEIGHT: f64 = 2.0;
const MAX_TERMS_PER_QUERY: usize = 5;

const STOP_WORDS: &[&str] = &[
    "a",
    "about",
    "above",
    "after",
    "all",
    "also",
    "am",
    "an",
    "and",
    "any",
    "are",
    "as",
    "at",
    "be",
    "because",
    "been",
    "before",
    "being",
    "below",
    "between",
    "both",
    "but",
    "by",
    "can",
    "com",
    "could",
    "did",
    "do",
    "does",
    "doing",
    "down",
    "during",
    "each",
    "few",
    "for",
    "from",
    "further",
    "get",
    "getting",
    "got",
    "had",
    "has",
    "have",
    "having",
    "he",
    "her",
    "here",
    "hers",
    "herself",
    "him",
    "himself",
    "his",
    "home",
    "how",
    "htm",
    "html",
    "http",
    "https",
    "if",
    "in",
    "index",
    "into",
    "is",
    "it",
    "its",
    "itself",
    "just",
    "me",
    "more",
    "most",
    "my",
    "myself",
    "net",
    "new",
    "no",
    "nor",
    "not",
    "now",
    "of",
    "off",
    "on",
    "once",
    "only",
    "or",
    "org",
    "other",
    "our",
    "ours",
    "ourselves",
    "out",
    "over",
    "own",
    "page",
    "pdf",
    "php",
    "post",
    "read",
    "same",
    "she",
    "should",
    "so",
    "some",
    "such",
    "than",
    "that",
    "the",
    "their",
    "theirs",
    "them",
    "themselves",
    "then",
    "there",
    "these",
    "they",
    "this",
    "those",
    "through",
    "to",
    "too",
    "under",
    "until",
    "up",
    "use",
    "using",
    "very",
    "was",
    "we",
    "were",
    "what",
    "when",
    "where",
    "which",
    "while",
    "who",
    "whom",
    "why",
    "will",
    "with",
    "would",
    "www",
    "you",
    "your",
    "yours",
    "yourself",
    "yourselves",
];

/// Builds up to `max_queries` targeted fan-out search queries from a page's
/// URL slug, title, and headings using pure-Rust TF keyword scoring (zero LLM).
///
/// When `url` parses to a valid HTTP(S) host, the first emitted query appends
/// `-site:<host>` so results surface *other* similar pages before falling back
/// to broader keyword combinations.
///
/// # Examples
///
/// ```
/// use bs_search::build_similar_queries;
///
/// let queries = build_similar_queries(
///     "https://docs.example.org/guides/async-runtime-internals",
///     "Async Runtime Internals in Rust",
///     &["Work-Stealing Scheduler", "Task Polling and Wakers"],
///     3,
/// );
/// assert!(!queries.is_empty());
/// assert!(queries[0].contains("-site:docs.example.org"));
/// ```
#[must_use]
pub fn build_similar_queries<S: AsRef<str>>(
    url: &str,
    title: &str,
    headings: &[S],
    max_queries: usize,
) -> Vec<String> {
    if max_queries == 0 {
        return Vec::new();
    }

    let stop: HashSet<&'static str> = STOP_WORDS.iter().copied().collect();
    let mut scores: HashMap<String, f64> = HashMap::new();
    let mut first_pos: HashMap<String, usize> = HashMap::new();
    let mut heading_scores: HashMap<String, f64> = HashMap::new();
    let mut seq = 0usize;

    accumulate_tokens(
        title,
        TITLE_WEIGHT,
        &stop,
        &mut scores,
        &mut first_pos,
        &mut seq,
    );

    for heading in headings {
        let h = heading.as_ref();
        accumulate_tokens(
            h,
            HEADING_WEIGHT,
            &stop,
            &mut scores,
            &mut first_pos,
            &mut seq,
        );
        let mut dummy_pos = HashMap::new();
        let mut dummy_seq = 0usize;
        accumulate_tokens(
            h,
            1.0,
            &stop,
            &mut heading_scores,
            &mut dummy_pos,
            &mut dummy_seq,
        );
    }

    let slug_text = extract_url_slug_text(url);
    accumulate_tokens(
        &slug_text,
        SLUG_WEIGHT,
        &stop,
        &mut scores,
        &mut first_pos,
        &mut seq,
    );

    if scores.is_empty() {
        return Vec::new();
    }

    let mut ranked: Vec<(String, f64, usize)> = scores
        .into_iter()
        .map(|(term, score)| {
            let pos = first_pos.get(&term).copied().unwrap_or(usize::MAX);
            (term, score, pos)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.2.cmp(&b.2)));

    let top_terms: Vec<&str> = ranked
        .iter()
        .take(MAX_TERMS_PER_QUERY)
        .map(|(t, _, _)| t.as_str())
        .collect();
    let core_query = top_terms.join(" ");

    let host = normalized_host(url);
    let mut candidates: Vec<String> = Vec::new();

    if let Some(ref h) = host {
        candidates.push(format!("{core_query} -site:{h}"));
    }
    candidates.push(core_query.clone());

    if ranked.len() > 3 {
        let secondary: Vec<&str> = ranked
            .iter()
            .skip(2)
            .take(MAX_TERMS_PER_QUERY)
            .map(|(t, _, _)| t.as_str())
            .collect();
        if secondary.len() >= 2 {
            candidates.push(secondary.join(" "));
        }
    }

    if !heading_scores.is_empty() {
        let mut h_ranked: Vec<(String, f64)> = heading_scores.into_iter().collect();
        h_ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let anchor = ranked[0].0.as_str();
        let mut h_terms: Vec<&str> = vec![anchor];
        for (term, _) in &h_ranked {
            if term != anchor && h_terms.len() < MAX_TERMS_PER_QUERY {
                h_terms.push(term.as_str());
            }
        }
        if h_terms.len() >= 2 {
            candidates.push(h_terms.join(" "));
        }
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for q in candidates {
        let key = q.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(q);
            if out.len() >= max_queries {
                break;
            }
        }
    }
    out
}

fn extract_url_slug_text(raw_url: &str) -> String {
    let Ok(parsed) = url::Url::parse(raw_url.trim()) else {
        return String::new();
    };
    let path = parsed.path();
    let mut buf = String::with_capacity(path.len());
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        // Strip common trailing document extensions like `.html` or `.pdf`.
        let stem = seg
            .rsplit_once('.')
            .filter(|(prefix, ext)| {
                !prefix.is_empty()
                    && matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "html" | "htm" | "php" | "asp" | "aspx" | "pdf" | "md" | "rst"
                    )
            })
            .map_or(seg, |(prefix, _)| prefix);
        if !buf.is_empty() {
            buf.push(' ');
        }
        buf.push_str(stem);
    }
    buf
}

fn accumulate_tokens(
    text: &str,
    weight: f64,
    stop: &HashSet<&'static str>,
    scores: &mut HashMap<String, f64>,
    first_pos: &mut HashMap<String, usize>,
    seq: &mut usize,
) {
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        let token = raw.to_ascii_lowercase();
        if token.len() < 2 {
            continue;
        }
        if token.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if stop.contains(token.as_str()) {
            continue;
        }
        *scores.entry(token.clone()).or_insert(0.0) += weight;
        first_pos.entry(token).or_insert_with(|| {
            let cur = *seq;
            *seq += 1;
            cur
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_weighted_deduplicated_queries_with_site_exclusion() {
        let queries = build_similar_queries(
            "https://blog.example.com/2026/04/rust-async-runtime-internals.html",
            "Rust Async Runtime Internals - Example Blog",
            &[
                "Work Stealing Scheduler Design",
                "Async Task Polling and Wakers",
                "Comparing Runtime Performance",
            ],
            4,
        );

        assert!(!queries.is_empty());
        assert!(queries.len() <= 4);
        assert!(queries[0].ends_with("-site:blog.example.com"));
        assert!(queries[0].contains("async"));
        assert!(queries[0].contains("runtime"));
        assert!(queries[0].contains("rust"));
        assert!(!queries[0].contains("html"));
        assert!(!queries[0].contains("2026"));

        // Second query is the broad version without -site:.
        assert!(!queries[1].contains("-site:"));

        // All emitted queries are unique.
        let unique: HashSet<&str> = queries.iter().map(String::as_str).collect();
        assert_eq!(unique.len(), queries.len());
    }

    #[test]
    fn returns_empty_for_zero_limit_or_stopwords_only() {
        let empty: [&str; 0] = [];
        assert!(build_similar_queries("https://example.com/", "Rust", &empty, 0).is_empty());
        assert!(
            build_similar_queries(
                "https://example.com/index.html",
                "The and of in to",
                &["123 456"],
                3,
            )
            .is_empty()
        );
    }
}
