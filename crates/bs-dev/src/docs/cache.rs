//! Persistent version-keyed [`FileCache`] wrapper with `ETag` revalidation.

use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bs_core::{
    BeastError, FileCache, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};

/// Default TTL for cached documentation HTTP bodies (1 hour).
pub const DEFAULT_DOCS_CACHE_TTL: Duration = Duration::from_secs(3_600);

/// Default TTL for cached latest-version registry metadata (15 minutes).
pub const DEFAULT_VERSION_CACHE_TTL: Duration = Duration::from_secs(900);

/// Persistent cache entry storing response body alongside HTTP validators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedDocEntry {
    /// Cached response body decoded as UTF-8 text.
    pub body: String,
    /// HTTP `Content-Type` header value.
    pub content_type: String,
    /// Optional `ETag` validator for conditional `If-None-Match` requests.
    pub etag: Option<String>,
    /// Optional `Last-Modified` validator header.
    pub last_modified: Option<String>,
    /// Unix epoch timestamp (seconds) when the entry was stored or revalidated.
    pub fetched_at: u64,
}

/// Result of a cached HTTP fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedFetchResult {
    /// Raw UTF-8 body bytes.
    pub body: Vec<u8>,
    /// HTTP `Content-Type` value.
    pub content_type: String,
    /// Whether the body came from local cache (fresh hit or `304 Not Modified`).
    pub cache_hit: bool,
    /// Optional `ETag` associated with this body.
    pub etag: Option<String>,
}

/// Version-keyed persistent documentation cache backed by [`bs_core::FileCache`].
#[derive(Debug, Clone)]
pub struct DocsCache {
    inner: FileCache,
}

impl Default for DocsCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DocsCache {
    /// Opens the default persistent cache namespace (`docs`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: FileCache::new("docs"),
        }
    }

    /// Opens a persistent cache rooted at `dir` (useful for tests or custom cache paths).
    #[must_use]
    pub fn with_dir(dir: impl Into<PathBuf>) -> Self {
        Self {
            inner: FileCache::with_dir(dir),
        }
    }

    /// Builds a deterministic version-keyed cache key.
    #[must_use]
    pub fn version_key(kind: &str, target: &str, version: Option<&str>, url: &str) -> String {
        let ver = version
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("latest");
        format!("docs:{kind}:{target}:{ver}:{url}")
    }

    /// Returns a cached entry if present and unexpired within `max_ttl`.
    #[must_use]
    pub fn get_fresh(&self, key: &str, max_ttl: Duration) -> Option<CachedDocEntry> {
        self.inner.get_with_ttl::<CachedDocEntry>(key, max_ttl)
    }

    /// Returns a cached entry even if older than `max_ttl`, as long as it has not been evicted.
    #[must_use]
    pub fn get_stale(&self, key: &str) -> Option<CachedDocEntry> {
        self.inner.get::<CachedDocEntry>(key)
    }

    /// Stores a [`CachedDocEntry`] using a generous on-disk retention window so `ETag`
    /// validators survive past the soft freshness TTL.
    pub fn set(&self, key: &str, entry: &CachedDocEntry, soft_ttl: Duration) {
        // Keep stale entries up to 7 days on disk so conditional ETag revalidation works.
        let disk_ttl = soft_ttl.max(Duration::from_secs(7 * 24 * 3_600));
        self.inner.set(key, entry, disk_ttl);
    }

    /// Removes a single key from the cache.
    pub fn remove(&self, key: &str) {
        self.inner.remove(key);
    }

    /// Returns a cached serializable value enforcing `max_ttl`.
    #[must_use]
    pub fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        key: &str,
        max_ttl: Duration,
    ) -> Option<T> {
        self.inner.get_with_ttl::<T>(key, max_ttl)
    }

    /// Stores a serializable value with the given `ttl`.
    pub fn set_json<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) {
        self.inner.set(key, value, ttl);
    }
}

/// Fetches `url` through `fetcher` using `cache` with `ETag` (`If-None-Match`) revalidation.
pub async fn fetch_cached(
    fetcher: &dyn Fetcher,
    cache: &DocsCache,
    cache_key: &str,
    url: &str,
    refresh: bool,
    cache_only: bool,
    ttl: Duration,
) -> Result<CachedFetchResult> {
    let existing = cache.get_stale(cache_key);
    let now = now_secs();

    if !refresh
        && let Some(ref entry) = existing
        && (cache_only || now.saturating_sub(entry.fetched_at) <= ttl.as_secs())
        && (!url.contains("registry.npmjs.org")
            || serde_json::from_str::<serde_json::Value>(&entry.body).is_ok())
    {
        return Ok(CachedFetchResult {
            body: entry.body.as_bytes().to_vec(),
            content_type: entry.content_type.clone(),
            cache_hit: true,
            etag: entry.etag.clone(),
        });
    }

    if cache_only {
        return Err(BeastError::ExtractionFailed(format!(
            "cache miss in cache_only mode for {url}"
        )));
    }

    let mut headers = vec![("User-Agent".to_string(), bs_core::USER_AGENT.to_string())];
    if let Some(ref entry) = existing
        && let Some(ref etag) = entry.etag
        && !etag.trim().is_empty()
    {
        headers.push(("If-None-Match".to_string(), etag.clone()));
    }

    let max_bytes = if url.contains("registry.npmjs.org") {
        16 * 1024 * 1024
    } else {
        FetchRequest::default().max_bytes
    };
    let req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes,
        headers,
        ..Default::default()
    };

    let resp = fetcher.fetch(req).await?;

    if resp.status == 304
        && let Some(mut entry) = existing
    {
        entry.fetched_at = now;
        if let Some(new_etag) = find_header(&resp.headers, "etag") {
            entry.etag = Some(new_etag);
        }
        cache.set(cache_key, &entry, ttl);
        return Ok(CachedFetchResult {
            body: entry.body.as_bytes().to_vec(),
            content_type: entry.content_type,
            cache_hit: true,
            etag: entry.etag,
        });
    }

    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }

    let etag = find_header(&resp.headers, "etag");
    let last_modified = find_header(&resp.headers, "last-modified");
    let body_text = String::from_utf8_lossy(&resp.body).into_owned();
    let entry = CachedDocEntry {
        body: body_text,
        content_type: resp.content_type.clone(),
        etag: etag.clone(),
        last_modified,
        fetched_at: now,
    };
    cache.set(cache_key, &entry, ttl);

    Ok(CachedFetchResult {
        body: resp.body.to_vec(),
        content_type: resp.content_type,
        cache_hit: false,
        etag,
    })
}

pub(crate) fn find_header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct EtagMockFetcher {
        calls: AtomicUsize,
        etag: &'static str,
        body: &'static str,
    }

    #[async_trait]
    impl Fetcher for EtagMockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let inm = find_header(&req.headers, "if-none-match");
            if inm.as_deref() == Some(self.etag) {
                return Ok(FetchResponse {
                    url: req.url,
                    status: 304,
                    content_type: String::new(),
                    charset: None,
                    headers: vec![("ETag".to_string(), self.etag.to_string())],
                    body: Bytes::new(),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            }
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/markdown".to_string(),
                charset: Some("utf-8".to_string()),
                headers: vec![("ETag".to_string(), self.etag.to_string())],
                body: Bytes::from_static(self.body.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn cache_roundtrip_and_etag_revalidation() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DocsCache::with_dir(dir.path());
        let key = DocsCache::version_key(
            "page",
            "tokio",
            Some("1.40.0"),
            "https://example.dev/doc.md",
        );
        let fetcher = EtagMockFetcher {
            calls: AtomicUsize::new(0),
            etag: "\"v1\"",
            body: "# Tokio Docs",
        };

        // Cold fetch stores entry with ETag.
        let first = fetch_cached(
            &fetcher,
            &cache,
            &key,
            "https://example.dev/doc.md",
            false,
            false,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(!first.cache_hit);
        assert_eq!(first.etag.as_deref(), Some("\"v1\""));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        // Fresh cache hit skips network.
        let second = fetch_cached(
            &fetcher,
            &cache,
            &key,
            "https://example.dev/doc.md",
            false,
            false,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(second.cache_hit);
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        // Forced refresh sends If-None-Match and handles 304.
        let third = fetch_cached(
            &fetcher,
            &cache,
            &key,
            "https://example.dev/doc.md",
            true,
            false,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(third.cache_hit);
        assert_eq!(String::from_utf8_lossy(&third.body), "# Tokio Docs");
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn cache_only_errors_on_miss_and_returns_on_hit() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DocsCache::with_dir(dir.path());
        let key = DocsCache::version_key("page", "demo", None, "https://example.dev/miss.md");
        let fetcher = EtagMockFetcher {
            calls: AtomicUsize::new(0),
            etag: "\"v2\"",
            body: "# Demo",
        };

        assert!(
            fetch_cached(
                &fetcher,
                &cache,
                &key,
                "https://example.dev/miss.md",
                false,
                true,
                Duration::from_secs(60),
            )
            .await
            .is_err()
        );
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);

        cache.set(
            &key,
            &CachedDocEntry {
                body: "# Cached Demo".to_string(),
                content_type: "text/markdown".to_string(),
                etag: Some("\"v2\"".to_string()),
                last_modified: None,
                fetched_at: 0,
            },
            Duration::from_secs(60),
        );

        let hit = fetch_cached(
            &fetcher,
            &cache,
            &key,
            "https://example.dev/miss.md",
            false,
            true,
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        assert!(hit.cache_hit);
        assert_eq!(String::from_utf8_lossy(&hit.body), "# Cached Demo");
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);
    }
}
