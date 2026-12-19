#![forbid(unsafe_code)]
//! Target URL normalization and keyword-to-URL resolution helpers.

use bs_core::error::{BeastError, Result};
use bs_core::traits::SearchProvider;

/// Returns `true` when `input` looks like a bare domain (with optional port, path, query, or fragment).
///
/// Examples that return `true`: `qobiq.com`, `docs.rs`, `sub.example.io/path?a=1`.
/// Examples that return `false`: `qobiq`, `stripe billing`, `https://qobiq.com`, `v2.0`.
pub fn is_bare_domain(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains("://") || trimmed.chars().any(char::is_whitespace) {
        return false;
    }

    let authority = trimmed.split(['/', '?', '#']).next().unwrap_or("");
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => return false,
        None => authority,
    };

    if !host.contains('.') || host.starts_with('.') || host.ends_with('.') {
        return false;
    }

    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }

    for label in &labels {
        if label.is_empty()
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return false;
        }
    }

    let tld = labels[labels.len() - 1];
    if tld.starts_with("xn--") {
        tld.len() > 4 && tld.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    } else {
        tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
    }
}

/// Resolves a CLI target input into an `http://` or `https://` URL.
///
/// - Full `http://` / `https://` URLs are returned as-is with zero extra latency.
/// - Bare domains (e.g. `qobiq.com`, `docs.rs`) are normalized to `https://<input>`.
/// - Plain keywords (e.g. `"qobiq"`, `"stripe"`) are resolved via `search_provider.search(input, 1)`,
///   logging `[resolved] "<input>" -> <url>` to `stderr`. Returns an explicit error if 0 hits come back.
pub async fn resolve_target_url(
    input: &str,
    search_provider: &dyn SearchProvider,
) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(BeastError::Config(
            "target URL or keyword must not be empty".to_string(),
        ));
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Ok(trimmed.to_string());
    }

    if is_bare_domain(trimmed) {
        return Ok(format!("https://{trimmed}"));
    }

    let result = search_provider.search(trimmed, 1).await?;
    if let Some(top) = result.hits.first() {
        eprintln!("[resolved] \"{trimmed}\" -> {}", top.url);
        return Ok(top.url.clone());
    }

    Err(BeastError::Config(format!(
        "could not resolve keyword \"{trimmed}\" to a URL (0 search hits)"
    )))
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use bs_core::traits::{SearchHit, SearchResult};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct MockSearch {
        hits: Vec<SearchHit>,
        calls: AtomicUsize,
    }

    impl MockSearch {
        fn with_url(url: &str) -> Self {
            Self {
                hits: vec![SearchHit {
                    title: "Mock".to_string(),
                    url: url.to_string(),
                    snippet: String::new(),
                    engine: "mock".to_string(),
                    score: 1.0,
                }],
                calls: AtomicUsize::new(0),
            }
        }

        fn empty() -> Self {
            Self {
                hits: Vec::new(),
                calls: AtomicUsize::new(0),
            }
        }
    }

    #[async_trait]
    impl SearchProvider for MockSearch {
        fn name(&self) -> &'static str {
            "mock"
        }

        async fn search(&self, query: &str, _limit: usize) -> Result<SearchResult> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(SearchResult {
                query: query.to_string(),
                answers: Vec::new(),
                infoboxes: Vec::new(),
                hits: self.hits.clone(),
                unresponsive_engines: Vec::new(),
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn full_url_passthrough_skips_search() {
        let mock = MockSearch::with_url("https://other.example");
        let resolved = resolve_target_url("https://qobiq.com/pricing", &mock)
            .await
            .unwrap();
        assert_eq!(resolved, "https://qobiq.com/pricing");
        assert_eq!(mock.calls.load(Ordering::SeqCst), 0);

        let http_resolved = resolve_target_url("http://example.com", &mock)
            .await
            .unwrap();
        assert_eq!(http_resolved, "http://example.com");
        assert_eq!(mock.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn bare_domain_normalizes_to_https_without_search() {
        let mock = MockSearch::with_url("https://other.example");
        for (input, expected) in [
            ("qobiq.com", "https://qobiq.com"),
            ("docs.rs", "https://docs.rs"),
            ("docs.rs/tokio/latest", "https://docs.rs/tokio/latest"),
            (
                "sub.example.io:8443/path",
                "https://sub.example.io:8443/path",
            ),
        ] {
            let resolved = resolve_target_url(input, &mock).await.unwrap();
            assert_eq!(resolved, expected, "input={input}");
        }
        assert_eq!(mock.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn keyword_resolves_via_search_provider() {
        let mock = MockSearch::with_url("https://qobiq.com");
        let resolved = resolve_target_url("qobiq", &mock).await.unwrap();
        assert_eq!(resolved, "https://qobiq.com");
        assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn keyword_with_zero_hits_returns_explicit_error() {
        let mock = MockSearch::empty();
        let err = resolve_target_url("nonexistent-brand-xyz", &mock)
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("nonexistent-brand-xyz"), "err={msg}");
        assert!(msg.contains("0 search hits"), "err={msg}");
        assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn bare_domain_rejects_keywords_and_invalid_hosts() {
        assert!(!is_bare_domain("qobiq"));
        assert!(!is_bare_domain("stripe billing"));
        assert!(!is_bare_domain("v2.0"));
        assert!(!is_bare_domain("-bad.com"));
        assert!(!is_bare_domain("bad-.com"));
        assert!(!is_bare_domain(".example.com"));
        assert!(!is_bare_domain("https://example.com"));
        assert!(!is_bare_domain(""));
    }
}
