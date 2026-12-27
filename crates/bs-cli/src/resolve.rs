#![forbid(unsafe_code)]
//! Target URL normalization and keyword-to-URL resolution helpers.

#[path = "input_heal.rs"]
pub mod input_heal;

use std::sync::atomic::{AtomicBool, Ordering};

use bs_core::error::{BeastError, Result};
use bs_core::traits::SearchProvider;

static SUPPRESS_RESOLVED_BANNERS: AtomicBool = AtomicBool::new(false);

/// Controls whether `[resolved]` stderr banners are suppressed (e.g. for `--json` or `--quiet`).
pub fn set_suppress_resolved_banners(suppress: bool) {
    SUPPRESS_RESOLVED_BANNERS.store(suppress, Ordering::Relaxed);
}

/// Returns `true` when `[resolved]` stderr banners should be suppressed.
#[must_use]
pub fn suppress_resolved_banners() -> bool {
    SUPPRESS_RESOLVED_BANNERS.load(Ordering::Relaxed)
}

fn log_resolved(query: &str, target: &str) {
    if !suppress_resolved_banners() {
        eprintln!("[resolved] \"{query}\" -> {target}");
    }
}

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

/// Returns `true` when `input` specifies a non-`http(s)` URI scheme that must
/// be rejected instead of forwarded to a web search provider (SSRF protection).
fn is_disallowed_uri_scheme(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    if let Some((scheme, _)) = lower.split_once("://") {
        let mut chars = scheme.chars();
        let valid_scheme = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if valid_scheme && !matches!(scheme, "http" | "https") {
            return true;
        }
    }
    const OPAQUE_DISALLOWED: &[&str] = &[
        "file:",
        "data:",
        "javascript:",
        "vbscript:",
        "blob:",
        "about:",
        "chrome:",
        "view-source:",
    ];
    OPAQUE_DISALLOWED.iter().any(|prefix| {
        lower
            .strip_prefix(prefix)
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with(char::is_whitespace))
    })
}

/// Resolves a CLI target input into an `http://` or `https://` URL.
///
/// - Full `http://` / `https://` URLs are returned as-is with zero extra latency.
/// - Explicit non-`http(s)` URI schemes (`file://`, `ftp://`, `gopher://`, `data:`,
///   `javascript:`, etc.) are rejected with [`BeastError::InvalidUrl`].
/// - Bare domains (e.g. `qobiq.com`, `docs.rs`) are normalized to `https://<input>`.
/// - Plain keywords (e.g. `"qobiq"`, `"stripe"`) are resolved via `search_provider.search(input, 1)`,
///   logging `[resolved] "<input>" -> <url>` to `stderr`. Returns an explicit error if 0 hits come back.
pub async fn resolve_target_url(
    input: &str,
    search_provider: &dyn SearchProvider,
) -> Result<String> {
    let cleaned = input_heal::clean_input(input);
    let trimmed = cleaned.as_str();
    if trimmed.is_empty() {
        return Err(BeastError::Config(
            "target URL or keyword must not be empty".to_string(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(trimmed.to_string());
    }

    if is_disallowed_uri_scheme(trimmed) {
        return Err(BeastError::InvalidUrl(format!(
            "only http:// and https:// URLs are allowed (SSRF protection): {trimmed}"
        )));
    }

    if is_bare_domain(trimmed) {
        return Ok(format!("https://{trimmed}"));
    }

    let result = search_provider.search(trimmed, 1).await?;
    if let Some(top) = result.hits.first() {
        log_resolved(trimmed, &top.url);
        return Ok(top.url.clone());
    }

    Err(BeastError::Config(format!(
        "could not resolve keyword \"{trimmed}\" to a URL (0 search hits)"
    )))
}

/// Returns `true` when `input` looks like a GitHub `owner/repo` slug.
#[must_use]
pub fn is_github_slug(input: &str) -> bool {
    let trimmed = input.trim().trim_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("://")
        || trimmed.contains('\\')
        || trimmed.chars().any(char::is_whitespace)
    {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() != 2 {
        return false;
    }
    parts.iter().all(|p| {
        !p.is_empty()
            && !p.starts_with('.')
            && !p.ends_with('.')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    })
}

/// Extracts `owner/repo` from a GitHub URL, or returns `None`.
#[must_use]
pub fn extract_github_slug(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .or_else(|| trimmed.strip_prefix("https://www.github.com/"))
        .or_else(|| trimmed.strip_prefix("http://www.github.com/"))?;
    let mut parts = rest.split(['/', '?', '#']).filter(|p| !p.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    let candidate = format!("{owner}/{repo}");
    is_github_slug(&candidate).then_some(candidate)
}

/// Resolves a `git` target (`owner/repo`, GitHub URL, local path, or plain keyword).
///
/// Plain keywords trigger `search_provider.search("site:github.com <keyword>", 5)` and pick
/// the first valid GitHub repository URL/slug, logging `[resolved]` to `stderr`.
pub async fn resolve_git_target(
    input: &str,
    search_provider: &dyn SearchProvider,
) -> Result<String> {
    let cleaned = input_heal::clean_input(input);
    let trimmed = cleaned.as_str();
    if trimmed.is_empty() {
        return Err(BeastError::Config(
            "git target must not be empty".to_string(),
        ));
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || std::path::Path::new(trimmed).exists()
        || is_github_slug(trimmed)
    {
        return Ok(trimmed.to_string());
    }
    if trimmed == "." || trimmed == ".." || trimmed.starts_with("./") || trimmed.starts_with(".\\")
    {
        return Ok(trimmed.to_string());
    }

    let query = format!("site:github.com {trimmed}");
    let result = search_provider.search(&query, 5).await?;
    for hit in &result.hits {
        if let Some(slug) = extract_github_slug(&hit.url) {
            log_resolved(trimmed, &slug);
            return Ok(slug);
        }
    }
    Err(BeastError::Config(format!(
        "could not resolve git keyword \"{trimmed}\" to a GitHub repository (0 matching hits)"
    )))
}

/// Resolves a `docs` target (URL, RFC id, single library token, or multi-word keyword).
///
/// Multi-word keywords with no explicit ecosystem trigger a search for the top documentation URL.
pub async fn resolve_docs_target(
    input: &str,
    search_provider: &dyn SearchProvider,
) -> Result<String> {
    let cleaned = input_heal::clean_input(input);
    let trimmed = cleaned.as_str();
    if trimmed.is_empty() {
        return Err(BeastError::Config(
            "docs target must not be empty".to_string(),
        ));
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || is_bare_domain(trimmed)
        || !trimmed.chars().any(char::is_whitespace)
    {
        return Ok(trimmed.to_string());
    }
    let query = format!("{trimmed} documentation");
    let result = search_provider.search(&query, 1).await?;
    if let Some(top) = result.hits.first() {
        log_resolved(trimmed, &top.url);
        return Ok(top.url.clone());
    }
    Ok(trimmed.to_string())
}

/// Resolves a `reddit` target (URL, permalink, `r/sub`, or plain keyword).
///
/// When `thread_or_post` is true and `input` is a plain keyword (not a URL/permalink),
/// searches `site:reddit.com/r/ <keyword>` and returns the top matching thread URL.
pub async fn resolve_reddit_target(
    input: &str,
    thread_or_post: bool,
    search_provider: &dyn SearchProvider,
) -> Result<String> {
    let cleaned = input_heal::clean_input(input);
    let trimmed = cleaned.as_str();
    if trimmed.is_empty() {
        return Err(BeastError::Config(
            "reddit target must not be empty".to_string(),
        ));
    }
    if !thread_or_post
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("/r/")
        || trimmed.starts_with("r/")
    {
        return Ok(trimmed.to_string());
    }
    let query = format!("site:reddit.com {trimmed} comments");
    let result = search_provider.search(&query, 5).await?;
    for hit in &result.hits {
        if hit.url.contains("reddit.com/r/") && hit.url.contains("/comments/") {
            log_resolved(trimmed, &hit.url);
            return Ok(hit.url.clone());
        }
    }
    if let Some(top) = result.hits.first() {
        log_resolved(trimmed, &top.url);
        return Ok(top.url.clone());
    }
    Ok(trimmed.to_string())
}

/// Normalizes an `x` target (URL, bare `x.com/...`, `@handle`, or plain keyword).
#[must_use]
pub fn normalize_x_target(input: &str) -> String {
    let cleaned = input_heal::clean_input(input);
    let trimmed = cleaned.as_str();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_string();
    }
    if trimmed.starts_with("x.com/") || trimmed.starts_with("twitter.com/") {
        return format!("https://{trimmed}");
    }
    if let Some(handle) = trimmed.strip_prefix('@')
        && !handle.is_empty()
        && !handle.chars().any(char::is_whitespace)
    {
        return format!("https://x.com/{handle}");
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    #[test]
    fn suppress_resolved_banners_toggles_cleanly() {
        let prev = super::suppress_resolved_banners();
        super::set_suppress_resolved_banners(true);
        assert!(super::suppress_resolved_banners());
        super::set_suppress_resolved_banners(false);
        assert!(!super::suppress_resolved_banners());
        super::set_suppress_resolved_banners(prev);
    }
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

    #[tokio::test]
    async fn disallowed_uri_schemes_rejected_without_search() {
        let mock = MockSearch::with_url("https://linuxize.com/post/etc-passwd-file");
        for bad in [
            "file:///etc/passwd",
            "FILE:///etc/passwd",
            "file:/etc/passwd",
            "ftp://example.com/resource",
            "gopher://127.0.0.1:70/",
            "data:text/html,<script>alert(1)</script>",
            "javascript:alert(1)",
            "vbscript:msgbox(1)",
            "blob:https://example.com/550e8400",
            "about:blank",
            "view-source:https://example.com",
            "custom+scheme://host/path",
        ] {
            let err = resolve_target_url(bad, &mock).await.unwrap_err();
            assert!(
                matches!(err, BeastError::InvalidUrl(_)),
                "expected InvalidUrl for {bad}, got: {err}"
            );
            assert!(
                err.to_string().contains("not an http(s) URL"),
                "unexpected error message for {bad}: {err}"
            );
        }
        assert_eq!(mock.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn uppercase_http_passthrough_and_colon_keywords_allowed() {
        let mock = MockSearch::with_url("https://example.com/search-hit");
        let resolved = resolve_target_url("HTTP://example.com/a", &mock)
            .await
            .unwrap();
        assert_eq!(resolved, "HTTP://example.com/a");
        assert_eq!(mock.calls.load(Ordering::SeqCst), 0);

        let kw = resolve_target_url("data: how to parse json", &mock)
            .await
            .unwrap();
        assert_eq!(kw, "https://example.com/search-hit");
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

    #[test]
    fn normalize_x_target_maps_at_handle_to_profile_url() {
        assert_eq!(normalize_x_target("@rustlang"), "https://x.com/rustlang");
        assert_eq!(
            normalize_x_target("https://x.com/rustlang"),
            "https://x.com/rustlang"
        );
        assert_eq!(normalize_x_target("rust async"), "rust async");
    }
}
