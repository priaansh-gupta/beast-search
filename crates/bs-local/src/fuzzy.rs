//! Sub-millisecond fuzzy path matching powered by `nucleo`.

use crate::security::is_sensitive_path;
use crate::walk::FileFilter;
use nucleo::pattern::{CaseMatching, Normalization, Pattern};
use nucleo::{Config, Matcher, Utf32Str};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A fuzzy path match ranked by `nucleo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuzzyMatch {
    /// Matched file path.
    pub path: PathBuf,
    /// `nucleo` fuzzy score (higher is better).
    pub score: u32,
}

/// Fuzzy path ranker backed by `nucleo::Matcher`.
pub struct FuzzyMatcher {
    matcher: Matcher,
}

impl Default for FuzzyMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzyMatcher {
    /// Create a path-configured `nucleo` matcher.
    #[must_use]
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT.match_paths()),
        }
    }

    /// Rank `paths` against `query` using `nucleo`, filtering out sensitive paths
    /// and returning at most `limit` results ordered by descending score then path.
    #[optimize(speed)]
    pub fn rank_paths(&mut self, query: &str, paths: &[PathBuf], limit: usize) -> Vec<FuzzyMatch> {
        let trimmed = query.trim();
        if trimmed.is_empty() || limit == 0 {
            return Vec::new();
        }

        let pattern = Pattern::parse(trimmed, CaseMatching::Smart, Normalization::Smart);
        let mut buf = Vec::new();
        let mut matches = Vec::new();

        for path in paths {
            if is_sensitive_path(path) {
                continue;
            }
            let text = path.to_string_lossy();
            let haystack = Utf32Str::new(text.as_ref(), &mut buf);
            if let Some(score) = pattern.score(haystack, &mut self.matcher) {
                matches.push(FuzzyMatch {
                    path: path.clone(),
                    score,
                });
            }
        }

        matches.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
        matches.truncate(limit);
        matches
    }

    /// Score a single arbitrary text string against `query` (useful for session search).
    pub fn score_text(&mut self, query: &str, text: &str) -> Option<u32> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return None;
        }
        let pattern = Pattern::parse(trimmed, CaseMatching::Smart, Normalization::Smart);
        let mut buf = Vec::new();
        let haystack = Utf32Str::new(text, &mut buf);
        pattern.score(haystack, &mut self.matcher)
    }

    /// Rank `paths` using extended fuzzy query syntax (`'exact`, `^prefix`, `suffix$`,
    /// `!negate`, and `|` OR clauses), excluding sensitive paths.
    #[optimize(speed)]
    pub fn rank_paths_extended(
        &mut self,
        query: &str,
        paths: &[PathBuf],
        limit: usize,
    ) -> Vec<FuzzyMatch> {
        let parsed = ExtendedQuery::parse(query);
        if parsed.is_empty() || limit == 0 {
            return Vec::new();
        }

        let mut matches = Vec::new();
        for path in paths {
            if is_sensitive_path(path) {
                continue;
            }
            let text = path.to_string_lossy();
            if let Some(score) = parsed.score_text(text.as_ref(), self) {
                matches.push(FuzzyMatch {
                    path: path.clone(),
                    score,
                });
            }
        }

        matches.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
        matches.truncate(limit);
        matches
    }

    /// Rank `paths` against `query` after applying `filter` (`--ext`, `--min-size`,
    /// `--max-size`, `--mime`) without modifying [`Self::rank_paths`].
    pub fn rank_paths_filtered(
        &mut self,
        query: &str,
        paths: &[PathBuf],
        limit: usize,
        filter: &FileFilter,
    ) -> Vec<FuzzyMatch> {
        let norm = filter.normalized();
        if norm.is_empty() {
            return self.rank_paths(query, paths, limit);
        }
        let filtered: Vec<PathBuf> = paths
            .iter()
            .filter(|p| norm.matches_path(p))
            .cloned()
            .collect();
        self.rank_paths(query, &filtered, limit)
    }

    /// Rank `paths` with extended fuzzy syntax after applying `filter`.
    pub fn rank_paths_extended_filtered(
        &mut self,
        query: &str,
        paths: &[PathBuf],
        limit: usize,
        filter: &FileFilter,
    ) -> Vec<FuzzyMatch> {
        let norm = filter.normalized();
        if norm.is_empty() {
            return self.rank_paths_extended(query, paths, limit);
        }
        let filtered: Vec<PathBuf> = paths
            .iter()
            .filter(|p| norm.matches_path(p))
            .cloned()
            .collect();
        self.rank_paths_extended(query, &filtered, limit)
    }
}

/// Matching mode for a single term inside an [`ExtendedQuery`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueryTermKind {
    /// Standard subsequence fuzzy match.
    Fuzzy,
    /// Exact contiguous substring match (`'term`).
    Exact,
    /// Prefix match (`^term`).
    Prefix,
    /// Suffix match (`term$`).
    Suffix,
}

/// A parsed single term inside an AND clause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryTerm {
    /// Match mode (`Fuzzy`, `Exact`, `Prefix`, or `Suffix`).
    pub kind: QueryTermKind,
    /// Term text with syntax sigils stripped.
    pub value: String,
    /// When `true`, the term must NOT match (`!term`).
    pub negated: bool,
}

/// A conjunction (AND) of [`QueryTerm`]s.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct QueryClause {
    /// Terms that must all be satisfied for this clause to match.
    pub terms: Vec<QueryTerm>,
}

/// Parsed extended fuzzy query consisting of OR-separated [`QueryClause`]s.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ExtendedQuery {
    /// Disjunctive (`|`) clauses; matching any clause satisfies the query.
    pub clauses: Vec<QueryClause>,
}

impl ExtendedQuery {
    /// Parse extended fuzzy syntax (`'exact`, `^prefix`, `suffix$`, `!negate`, `|` OR).
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let mut clauses = Vec::new();
        for segment in raw.split('|') {
            let mut terms = Vec::new();
            for token in segment.split_whitespace() {
                if let Some(term) = parse_term(token) {
                    terms.push(term);
                }
            }
            if !terms.is_empty() {
                clauses.push(QueryClause { terms });
            }
        }
        Self { clauses }
    }

    /// Returns `true` if no clauses were parsed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.clauses.is_empty()
    }

    /// Match `text` against the parsed query, returning the highest clause score
    /// when at least one OR clause matches.
    pub fn score_text(&self, text: &str, matcher: &mut FuzzyMatcher) -> Option<u32> {
        let mut best: Option<u32> = None;
        for clause in &self.clauses {
            if let Some(score) = score_clause(clause, text, matcher) {
                best = Some(best.map_or(score, |prev| prev.max(score)));
            }
        }
        best
    }

    /// Boolean convenience wrapper over [`Self::score_text`].
    pub fn matches(&self, text: &str, matcher: &mut FuzzyMatcher) -> bool {
        self.score_text(text, matcher).is_some()
    }
}

fn parse_term(token: &str) -> Option<QueryTerm> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (negated, rest) = if let Some(stripped) = trimmed.strip_prefix('!') {
        (true, stripped)
    } else {
        (false, trimmed)
    };
    if rest.is_empty() {
        return None;
    }

    let (kind, value) = if let Some(stripped) = rest.strip_prefix('\'') {
        (QueryTermKind::Exact, stripped)
    } else if let Some(stripped) = rest.strip_prefix('^') {
        (QueryTermKind::Prefix, stripped)
    } else if let Some(stripped) = rest.strip_suffix('$') {
        (QueryTermKind::Suffix, stripped)
    } else {
        (QueryTermKind::Fuzzy, rest)
    };

    if value.is_empty() {
        return None;
    }

    Some(QueryTerm {
        kind,
        value: value.to_string(),
        negated,
    })
}

#[optimize(speed)]
fn score_clause(clause: &QueryClause, text: &str, matcher: &mut FuzzyMatcher) -> Option<u32> {
    let mut total_score = 0_u32;
    let mut matched_any = false;
    let has_uppercase_cache = text.to_lowercase();

    for term in &clause.terms {
        let case_sensitive = term.value.chars().any(char::is_uppercase);
        let term_score = match term.kind {
            QueryTermKind::Exact => {
                let matched = if case_sensitive {
                    text.contains(&term.value)
                } else {
                    has_uppercase_cache.contains(&term.value.to_lowercase())
                };
                matched.then_some(100 + (term.value.len() as u32).saturating_mul(2))
            }
            QueryTermKind::Prefix => {
                let matched = if case_sensitive {
                    text.starts_with(&term.value)
                } else {
                    has_uppercase_cache.starts_with(&term.value.to_lowercase())
                };
                matched.then_some(120 + (term.value.len() as u32).saturating_mul(2))
            }
            QueryTermKind::Suffix => {
                let matched = if case_sensitive {
                    text.ends_with(&term.value)
                } else {
                    has_uppercase_cache.ends_with(&term.value.to_lowercase())
                };
                matched.then_some(120 + (term.value.len() as u32).saturating_mul(2))
            }
            QueryTermKind::Fuzzy => {
                if term.negated {
                    let needle = if case_sensitive {
                        text.contains(&term.value)
                    } else {
                        has_uppercase_cache.contains(&term.value.to_lowercase())
                    };
                    needle.then_some(1)
                } else {
                    matcher.score_text(&term.value, text)
                }
            }
        };

        if term.negated {
            if term_score.is_some() {
                return None;
            }
        } else {
            let s = term_score?;
            total_score = total_score.saturating_add(s);
            matched_any = true;
        }
    }

    if matched_any {
        Some(total_score)
    } else if !clause.terms.is_empty() {
        // Pure negation clause (e.g. `!target`) passes with baseline score.
        Some(1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_matcher_ranks_exact_and_subsequence_paths_and_excludes_sensitive() {
        let mut matcher = FuzzyMatcher::new();
        let paths = vec![
            PathBuf::from("crates/bs-local/src/fuzzy.rs"),
            PathBuf::from("crates/bs-local/src/lib.rs"),
            PathBuf::from("crates/bs-local/.env.local"),
            PathBuf::from("crates/bs-core/src/fetcher.rs"),
        ];

        let hits = matcher.rank_paths("fuzzy", &paths, 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, PathBuf::from("crates/bs-local/src/fuzzy.rs"));

        let env_hits = matcher.rank_paths("env", &paths, 10);
        assert!(
            env_hits.is_empty(),
            "sensitive .env.local must never be returned"
        );
    }

    #[test]
    fn extended_query_supports_exact_prefix_suffix_negate_and_or() {
        let mut matcher = FuzzyMatcher::new();
        let paths = vec![
            PathBuf::from("crates/bs-local/src/fuzzy.rs"),
            PathBuf::from("crates/bs-local/src/frecency.rs"),
            PathBuf::from("crates/bs-local/src/usage.rs"),
            PathBuf::from("crates/bs-jobs/src/rank.rs"),
            PathBuf::from("crates/bs-local/README.md"),
            PathBuf::from("crates/bs-local/.env"),
        ];

        let exact = matcher.rank_paths_extended("'bs-local/src", &paths, 10);
        assert_eq!(exact.len(), 3);

        let prefix = matcher.rank_paths_extended("^crates/bs-jobs", &paths, 10);
        assert_eq!(prefix.len(), 1);
        assert_eq!(prefix[0].path, PathBuf::from("crates/bs-jobs/src/rank.rs"));

        let suffix = matcher.rank_paths_extended(".md$", &paths, 10);
        assert_eq!(suffix.len(), 1);
        assert_eq!(suffix[0].path, PathBuf::from("crates/bs-local/README.md"));

        let negated = matcher.rank_paths_extended(".rs$ !frecency !usage", &paths, 10);
        assert_eq!(negated.len(), 2);
        assert!(
            negated
                .iter()
                .all(|m| !m.path.to_string_lossy().contains("frecency"))
        );
        assert!(
            negated
                .iter()
                .all(|m| !m.path.to_string_lossy().contains("usage"))
        );

        let or_hits = matcher.rank_paths_extended("^crates/bs-jobs | .md$", &paths, 10);
        assert_eq!(or_hits.len(), 2);

        let env_hits = matcher.rank_paths_extended(".env$", &paths, 10);
        assert!(env_hits.is_empty(), "sensitive .env must remain excluded");
    }

    #[test]
    fn extended_query_parser_captures_term_kinds() {
        let q = ExtendedQuery::parse("^src 'fuzzy .rs$ !test | README.md$");
        assert_eq!(q.clauses.len(), 2);
        assert_eq!(q.clauses[0].terms.len(), 4);
        assert_eq!(q.clauses[0].terms[0].kind, QueryTermKind::Prefix);
        assert_eq!(q.clauses[0].terms[1].kind, QueryTermKind::Exact);
        assert_eq!(q.clauses[0].terms[2].kind, QueryTermKind::Suffix);
        assert!(q.clauses[0].terms[3].negated);
        assert_eq!(q.clauses[1].terms[0].kind, QueryTermKind::Suffix);
    }

    #[test]
    fn rank_paths_filtered_respects_ext_and_size() {
        let dir = tempfile::tempdir().unwrap();
        let small_rs = dir.path().join("alpha.rs");
        let big_rs = dir.path().join("alpha_big.rs");
        let md = dir.path().join("alpha.md");
        std::fs::write(&small_rs, "x").unwrap();
        std::fs::write(&big_rs, "fn alpha() { println!(\"hello\"); }").unwrap();
        std::fs::write(&md, "# alpha doc").unwrap();

        let paths = vec![small_rs, big_rs.clone(), md];
        let filter = FileFilter {
            extensions: vec!["rs".to_string()],
            min_size: Some(10),
            ..Default::default()
        };

        let mut matcher = FuzzyMatcher::new();
        let hits = matcher.rank_paths_filtered("alpha", &paths, 10, &filter);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, big_rs);
    }
}
