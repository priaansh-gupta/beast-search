//! Sub-millisecond fuzzy path matching powered by `nucleo`.

use crate::security::is_sensitive_path;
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
}
