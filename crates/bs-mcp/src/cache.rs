#![forbid(unsafe_code)]
//! Byte-bounded TTL LRU page cache, chunk formatter, and bounded work semaphore.

use std::collections::{HashSet, VecDeque};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bs_core::traits::{ExtractFormat, PruneMode};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use url::Url;

/// Maximum characters returned per `fetch` chunk (`40,000`).
pub const PAGE_CHARACTERS: usize = 40_000;

/// Maximum cached pages retained in memory.
pub const KEPT_PAGES: usize = 16;

/// Maximum total cached page bytes across all entries (`4 MiB`).
pub const MAX_CACHE_BYTES: usize = 4 * 1024 * 1024;

/// Cache time-to-live for fetched pages (`5 minutes`).
pub const PAGE_TTL: Duration = Duration::from_secs(300);

/// Maximum concurrent MCP tool invocations (`BoundedSemaphore(4)`).
pub const WORK_CONCURRENCY: usize = 4;

/// Composite cache key distinguishing extraction variants of the same URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PageCacheKey {
    /// Requested URL.
    pub url: String,
    /// Output format (`markdown`, `text`, `html`).
    pub format: ExtractFormat,
    /// Whether heading outline was prepended.
    pub outline: bool,
    /// Heuristic block pruning mode.
    pub prune: PruneMode,
    /// Whether hyperlink targets were stripped.
    pub no_links: bool,
    /// Optional character truncation budget.
    pub max_chars: Option<usize>,
}

impl PageCacheKey {
    /// Builds a default Markdown cache key for `url` (`PruneMode::None`, no outline/links/max_chars).
    #[must_use]
    pub fn for_url(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            format: ExtractFormat::Markdown,
            outline: false,
            prune: PruneMode::None,
            no_links: false,
            max_chars: None,
        }
    }

    /// Builds a selector-scoped cache key matching `tools_exec`'s `\0css:` namespace.
    #[must_use]
    pub fn for_url_with_selector(url: &str, css_selector: Option<&str>) -> Self {
        let key_url = match css_selector.map(str::trim).filter(|s| !s.is_empty()) {
            Some(sel) => format!("{url}\0css:{sel}"),
            None => url.to_string(),
        };
        Self::for_url(key_url)
    }

    /// Builds an auth-isolated cache key for BYO custom sources incorporating a non-secret
    /// hashed auth-mode/credential fingerprint, response format, and optional `jq`/`css_selector`
    /// filter. Raw secrets are never accepted or embedded in cache keys.
    #[must_use]
    pub fn for_custom_source(
        url: &str,
        auth_fingerprint: &str,
        format: ExtractFormat,
        filter: Option<&str>,
    ) -> Self {
        Self::for_custom_source_request(url, auth_fingerprint, format, filter, "", 0, None)
    }

    /// Builds an auth- and request-isolated cache key for BYO custom sources incorporating
    /// a non-secret hashed auth-mode/credential fingerprint, format, optional `jq`/`css_selector`
    /// filter, `query`, `limit`, and optional rendered `POST` body.
    ///
    /// Raw secrets are never accepted or embedded in cache keys.
    #[must_use]
    pub fn for_custom_source_request(
        url: &str,
        auth_fingerprint: &str,
        format: ExtractFormat,
        filter: Option<&str>,
        query: &str,
        limit: usize,
        post_body: Option<&str>,
    ) -> Self {
        let fp = bs_core::download_verify::sha256_hex(auth_fingerprint.as_bytes());
        let filter_fp = filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|f| bs_core::download_verify::sha256_hex(f.as_bytes()))
            .unwrap_or_default();
        let req_fp = bs_core::download_verify::sha256_hex(
            format!("q:{query}\0l:{limit}\0b:{}", post_body.unwrap_or("")).as_bytes(),
        );
        Self {
            url: format!("{url}\0auth:{fp}\0flt:{filter_fp}\0req:{req_fp}"),
            format,
            outline: false,
            prune: PruneMode::None,
            no_links: false,
            max_chars: None,
        }
    }
}

/// A cached extracted page entry.
#[derive(Debug, Clone)]
pub struct CachedPage {
    /// Composite cache key (`url`, `format`, `outline`, `prune`, `no_links`, `max_chars`).
    pub key: PageCacheKey,
    /// Canonical or requested URL.
    pub url: String,
    /// Page title (empty if absent).
    pub title: String,
    /// Full extracted Markdown or plain text.
    pub text: String,
    /// Deterministic 64-bit FNV-1a hex hash of `text` for stale-snapshot detection on paginated fetches.
    pub snapshot_hash: String,
    /// Monotonic insertion timestamp for TTL eviction.
    cached_at: Instant,
}

/// Computes a deterministic 64-bit FNV-1a lowercase hex hash of `text`
/// for stale-snapshot detection across paginated fetches.
#[must_use]
pub fn compute_snapshot_hash(text: &str) -> String {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = FNV_OFFSET_BASIS;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}

/// Returns `true` when `page.snapshot_hash` matches `expected_hash` (trimmed, case-insensitive).
#[must_use]
pub fn is_snapshot_fresh(page: &CachedPage, expected_hash: &str) -> bool {
    let expected = expected_hash.trim();
    !expected.is_empty() && page.snapshot_hash.eq_ignore_ascii_case(expected)
}

#[derive(Debug, Default)]
struct LruState {
    entries: VecDeque<CachedPage>,
    total_bytes: usize,
}

/// Thread-safe byte-bounded TTL LRU cache for fetched page chunks.
///
/// Retains at most [`KEPT_PAGES`] (`16`) pages and at most [`MAX_CACHE_BYTES`]
/// (`4 MiB`) of text content, expiring entries older than [`PAGE_TTL`] (`5m`).
///
/// # Examples
///
/// ```
/// use bs_mcp::cache::PageCache;
///
/// let cache = PageCache::new();
/// cache.insert("https://example.com/".into(), "Example".into(), "hello".into());
/// let hit = cache.get("https://example.com/").expect("cached entry");
/// assert_eq!(hit.text, "hello");
/// ```
#[derive(Debug, Clone)]
pub struct PageCache {
    inner: Arc<Mutex<LruState>>,
    max_pages: usize,
    max_bytes: usize,
    ttl: Duration,
}

impl Default for PageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PageCache {
    /// Creates a cache with production bounds (`16` pages, `4 MiB`, `5m` TTL).
    #[must_use]
    pub fn new() -> Self {
        Self::with_limits(KEPT_PAGES, MAX_CACHE_BYTES, PAGE_TTL)
    }

    /// Creates a cache with custom page count, byte budget, and TTL bounds.
    #[must_use]
    pub fn with_limits(max_pages: usize, max_bytes: usize, ttl: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(LruState::default())),
            max_pages,
            max_bytes,
            ttl,
        }
    }

    /// Looks up a cached page by bare `url` with default options, returning `None` if missing or expired.
    #[must_use]
    pub fn get(&self, url: &str) -> Option<CachedPage> {
        self.get_entry(&PageCacheKey::for_url(url))
    }

    /// Looks up a cached page by composite [`PageCacheKey`], returning `None` if missing or expired.
    #[must_use]
    pub fn get_entry(&self, key: &PageCacheKey) -> Option<CachedPage> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        evict_expired(&mut guard, now, self.ttl);
        let pos = guard.entries.iter().position(|e| &e.key == key)?;
        let entry = guard.entries.remove(pos)?;
        guard.entries.push_back(entry.clone());
        Some(entry)
    }

    /// Looks up a cached page and verifies `expected_hash` for stale-snapshot detection.
    ///
    /// Returns:
    /// - `Ok(None)` if the entry is missing or expired.
    /// - `Ok(Some(page))` if present and `expected_hash` is `None` or matches `page.snapshot_hash`.
    /// - `Err(actual_hash)` if present with a different snapshot hash (`SNAPSHOT_STALE`).
    pub fn get_entry_checked(
        &self,
        key: &PageCacheKey,
        expected_hash: Option<&str>,
    ) -> Result<Option<CachedPage>, String> {
        let Some(page) = self.get_entry(key) else {
            return Ok(None);
        };
        if let Some(expected) = expected_hash.map(str::trim).filter(|s| !s.is_empty())
            && !is_snapshot_fresh(&page, expected)
        {
            return Err(page.snapshot_hash);
        }
        Ok(Some(page))
    }

    /// Inserts or updates a cached page under bare `url` with default options.
    pub fn insert(&self, url: String, title: String, text: String) {
        let key = PageCacheKey::for_url(url.clone());
        self.insert_entry(key, url, title, text);
    }

    /// Inserts or updates a cached page under composite [`PageCacheKey`], evicting LRU entries to satisfy byte and count caps.
    pub fn insert_entry(&self, key: PageCacheKey, url: String, title: String, text: String) {
        let entry_bytes = entry_size(&url, &title, &text);
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        evict_expired(&mut guard, now, self.ttl);

        if let Some(pos) = guard.entries.iter().position(|e| e.key == key)
            && let Some(old) = guard.entries.remove(pos)
        {
            guard.total_bytes = guard
                .total_bytes
                .saturating_sub(entry_size(&old.url, &old.title, &old.text));
        }

        if self.max_pages == 0 || entry_bytes > self.max_bytes {
            return;
        }

        while guard.entries.len() >= self.max_pages
            || guard.total_bytes.saturating_add(entry_bytes) > self.max_bytes
        {
            let Some(evicted) = guard.entries.pop_front() else {
                break;
            };
            guard.total_bytes = guard.total_bytes.saturating_sub(entry_size(
                &evicted.url,
                &evicted.title,
                &evicted.text,
            ));
        }

        let snapshot_hash = compute_snapshot_hash(&text);
        guard.total_bytes = guard.total_bytes.saturating_add(entry_bytes);
        guard.entries.push_back(CachedPage {
            key,
            url,
            title,
            text,
            snapshot_hash,
            cached_at: now,
        });
    }

    /// Clears all entries from the cache.
    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.entries.clear();
        guard.total_bytes = 0;
    }

    /// Returns `(entry_count, total_bytes)` currently retained in cache.
    #[must_use]
    pub fn stats(&self) -> (usize, usize) {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (guard.entries.len(), guard.total_bytes)
    }
}

fn entry_size(url: &str, title: &str, text: &str) -> usize {
    url.len() + title.len() + text.len()
}

fn evict_expired(state: &mut LruState, now: Instant, ttl: Duration) {
    while let Some(front) = state.entries.front() {
        if now.duration_since(front.cached_at) < ttl {
            break;
        }
        if let Some(expired) = state.entries.pop_front() {
            state.total_bytes = state.total_bytes.saturating_sub(entry_size(
                &expired.url,
                &expired.title,
                &expired.text,
            ));
        }
    }
    // Also scan non-front entries in case MRU ordering differs from insertion time.
    let mut i = 0;
    while i < state.entries.len() {
        if now.duration_since(state.entries[i].cached_at) >= ttl {
            if let Some(expired) = state.entries.remove(i) {
                state.total_bytes = state.total_bytes.saturating_sub(entry_size(
                    &expired.url,
                    &expired.title,
                    &expired.text,
                ));
            }
        } else {
            i += 1;
        }
    }
}

/// Bounded concurrency gate (`BoundedSemaphore(4)`) for MCP tool calls.
#[derive(Debug, Clone)]
pub struct WorkLimiter {
    semaphore: Arc<Semaphore>,
}

impl Default for WorkLimiter {
    fn default() -> Self {
        Self::new(WORK_CONCURRENCY)
    }
}

impl WorkLimiter {
    /// Creates a limiter permitting at most `permits` concurrent tool executions.
    #[must_use]
    pub fn new(permits: usize) -> Self {
        let bounded = NonZeroUsize::new(permits).unwrap_or(NonZeroUsize::MIN);
        Self {
            semaphore: Arc::new(Semaphore::new(bounded.get())),
        }
    }

    /// Waits for and acquires one execution permit.
    pub async fn acquire(&self) -> OwnedSemaphorePermit {
        self.semaphore
            .clone()
            .acquire_owned()
            .await
            .expect("work semaphore never closed")
    }
}

/// Formats a paginated page chunk (`PAGE_CHARACTERS = 40_000`).
///
/// # Examples
///
/// ```
/// use bs_mcp::cache::format_page_chunk;
///
/// let body = "a".repeat(40_010);
/// let p0 = format_page_chunk("https://one.example/", "One", &body, 0);
/// assert!(p0.starts_with("# One\nhttps://one.example/\n\naaa"));
/// assert!(p0.ends_with("[Characters 0-40000 of 40010. Use offset=40000 to continue]"));
/// let p1 = format_page_chunk("https://one.example/", "One", &body, 40_000);
/// assert_eq!(p1, "aaaaaaaaaa");
/// let p2 = format_page_chunk("https://one.example/", "One", &body, 50_000);
/// assert_eq!(p2, "(offset is past the end of the page)");
/// ```
#[must_use]
pub fn format_page_chunk(url: &str, title: &str, text: &str, offset: usize) -> String {
    let char_len = text.chars().count();
    let start = offset.min(char_len);
    let end = char_len.min(start.saturating_add(PAGE_CHARACTERS));

    let slice = slice_chars(text, start, end);
    let mut part = if slice.is_empty() {
        if start > 0 {
            "(offset is past the end of the page)".to_string()
        } else {
            "(the page has no text)".to_string()
        }
    } else {
        slice.to_string()
    };

    if start == 0 {
        let mut header = String::new();
        if !title.is_empty() {
            header.push_str("# ");
            header.push_str(title);
            header.push('\n');
        }
        header.push_str(url);
        header.push_str("\n\n");
        header.push_str(&part);
        part = header;
    }

    if end < char_len {
        part.push_str(&format!(
            "\n\n[Characters {start}-{end} of {char_len}. Use offset={end} to continue]"
        ));
    }

    part
}

fn slice_chars(text: &str, start_char: usize, end_char: usize) -> &str {
    if start_char >= end_char {
        return "";
    }
    let start_byte = char_to_byte_idx(text, start_char);
    let end_byte = char_to_byte_idx(text, end_char);
    &text[start_byte..end_byte]
}

fn char_to_byte_idx(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(idx, _)| idx)
}

/// Maximum normalized URLs retained in a [`SessionDedup`] set.
pub const MAX_SEEN_URLS: usize = 2_048;

#[derive(Debug, Default)]
struct SessionDedupState {
    order: VecDeque<String>,
    seen: HashSet<String>,
}

/// Thread-safe, bounded per-session URL deduplication helper.
///
/// Tracks normalized URLs in insertion order and evicts the oldest entry when
/// capacity is exceeded so follow-up MCP calls can opt into suppressing
/// already-returned URLs without unbounded memory growth.
#[derive(Debug, Clone)]
pub struct SessionDedup {
    inner: Arc<Mutex<SessionDedupState>>,
    max_urls: usize,
}

impl Default for SessionDedup {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionDedup {
    /// Creates a deduplication set with the default bound ([`MAX_SEEN_URLS`]).
    #[must_use]
    pub fn new() -> Self {
        Self::with_capacity(MAX_SEEN_URLS)
    }

    /// Creates a deduplication set retaining at most `max_urls` normalized URLs.
    #[must_use]
    pub fn with_capacity(max_urls: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(SessionDedupState::default())),
            max_urls,
        }
    }

    /// Records `url` if absent and returns `true` when newly inserted.
    ///
    /// Returns `false` if `url` is empty, already recorded, or capacity is `0`.
    pub fn record(&self, url: &str) -> bool {
        if self.max_urls == 0 {
            return false;
        }
        let key = normalize_seen_url(url);
        if key.is_empty() {
            return false;
        }
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.seen.contains(&key) {
            return false;
        }
        while guard.order.len() >= self.max_urls {
            if let Some(oldest) = guard.order.pop_front() {
                guard.seen.remove(&oldest);
            }
        }
        guard.order.push_back(key.clone());
        guard.seen.insert(key);
        true
    }

    /// Returns `true` if `url` (after normalization) has already been seen.
    #[must_use]
    pub fn contains(&self, url: &str) -> bool {
        let key = normalize_seen_url(url);
        if key.is_empty() {
            return false;
        }
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.seen.contains(&key)
    }

    /// Filters `urls` to only those not yet seen, recording each new URL.
    #[must_use]
    pub fn filter_new<'a>(&self, urls: &'a [String]) -> Vec<&'a String> {
        urls.iter().filter(|u| self.record(u)).collect()
    }

    /// Returns the number of tracked URLs.
    #[must_use]
    pub fn len(&self) -> usize {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.seen.len()
    }

    /// Returns `true` when no URLs are tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clears all tracked URLs.
    pub fn clear(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.order.clear();
        guard.seen.clear();
    }
}

fn normalize_seen_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(mut parsed) = Url::parse(trimmed) {
        parsed.set_fragment(None);
        return parsed.as_str().trim_end_matches('/').to_string();
    }
    let no_frag = trimmed.split('#').next().unwrap_or(trimmed);
    no_frag.trim_end_matches('/').to_ascii_lowercase()
}

/// Suppresses already-seen hit URLs from plain-text `search` tool output.
///
/// Newly observed hit URLs are recorded in `dedup`. Kept hit entries are
/// sequentially re-numbered starting from `1.`. Non-hit blocks (answers,
/// infoboxes) are preserved unchanged.
#[must_use]
pub fn filter_seen_urls_in_search_text(raw: &str, dedup: &SessionDedup) -> String {
    if raw.trim().is_empty() {
        return raw.to_string();
    }
    let mut kept = Vec::new();
    let mut saw_any_hit = false;
    let mut next_rank = 1usize;

    for block in raw.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let url_line = lines.get(1).map(|l| l.trim());
        let is_hit = lines.first().is_some_and(|l| {
            let trimmed = l.trim_start();
            trimmed
                .split_once(". ")
                .is_some_and(|(num, _)| !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()))
        }) && url_line
            .is_some_and(|u| u.starts_with("http://") || u.starts_with("https://"));

        if is_hit {
            saw_any_hit = true;
            let url = url_line.unwrap_or("");
            if !dedup.record(url) {
                continue;
            }
            let first = lines[0].trim_start();
            let rest_heading = first.split_once(". ").map_or(first, |(_, heading)| heading);
            let mut rebuilt = format!("{next_rank}. {rest_heading}");
            for line in &lines[1..] {
                rebuilt.push('\n');
                rebuilt.push_str(line);
            }
            kept.push(rebuilt);
            next_rank += 1;
        } else {
            kept.push(block.to_string());
        }
    }

    if saw_any_hit && next_rank == 1 && kept.is_empty() {
        "No new unseen results found".to_string()
    } else if kept.is_empty() {
        raw.to_string()
    } else {
        kept.join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_hash_detects_fresh_and_stale_paginated_entries() {
        let cache = PageCache::new();
        let url = "https://example.com/doc".to_string();
        let key = PageCacheKey::for_url(url.clone());
        let v1_hash = compute_snapshot_hash("page version one");
        assert_eq!(v1_hash.len(), 16);
        assert_eq!(v1_hash, compute_snapshot_hash("page version one"));
        assert_ne!(v1_hash, compute_snapshot_hash("page version two"));

        cache.insert_entry(
            key.clone(),
            url.clone(),
            "Doc".to_string(),
            "page version one".to_string(),
        );
        let hit = cache
            .get_entry_checked(&key, Some(&v1_hash))
            .expect("fresh")
            .expect("present");
        assert_eq!(hit.snapshot_hash, v1_hash);
        assert!(is_snapshot_fresh(&hit, &v1_hash.to_ascii_uppercase()));

        cache.insert_entry(
            key.clone(),
            url,
            "Doc".to_string(),
            "page version two".to_string(),
        );
        let stale = cache.get_entry_checked(&key, Some(&v1_hash));
        assert!(
            matches!(stale, Err(ref actual) if actual == &compute_snapshot_hash("page version two"))
        );
        assert!(
            cache
                .get_entry_checked(&key, None)
                .expect("no hash check")
                .is_some()
        );
    }

    #[test]
    fn selector_scoped_cache_key_and_utf8_char_offset_pagination() {
        let cache = PageCache::new();
        let full_key = PageCacheKey::for_url_with_selector("https://example.com/doc", None);
        let sel_key =
            PageCacheKey::for_url_with_selector("https://example.com/doc", Some("article"));
        assert_ne!(full_key, sel_key);

        let body = format!("{}尾", "a".repeat(PAGE_CHARACTERS));
        cache.insert_entry(
            sel_key.clone(),
            "https://example.com/doc".into(),
            "Doc".into(),
            body,
        );

        assert!(cache.get_entry(&full_key).is_none());
        let hit = cache.get_entry(&sel_key).expect("selector entry cached");
        let p0 = format_page_chunk(&hit.url, &hit.title, &hit.text, 0);
        assert!(p0.contains(&format!(
            "[Characters 0-{PAGE_CHARACTERS} of {}. Use offset={PAGE_CHARACTERS} to continue]",
            PAGE_CHARACTERS + 1
        )));
        let p1 = format_page_chunk(&hit.url, &hit.title, &hit.text, PAGE_CHARACTERS);
        assert_eq!(p1, "尾");
    }

    #[test]
    fn custom_source_cache_key_isolates_auth_format_and_filter() {
        let k1 = PageCacheKey::for_custom_source(
            "https://api.example.com/data",
            "bearer:hash_a",
            ExtractFormat::Text,
            Some(".items[]"),
        );
        let k2 = PageCacheKey::for_custom_source(
            "https://api.example.com/data",
            "bearer:hash_b",
            ExtractFormat::Text,
            Some(".items[]"),
        );
        let k3 = PageCacheKey::for_custom_source(
            "https://api.example.com/data",
            "bearer:hash_a",
            ExtractFormat::Markdown,
            Some(".items[]"),
        );
        let k4 = PageCacheKey::for_custom_source(
            "https://api.example.com/data",
            "bearer:hash_a",
            ExtractFormat::Text,
            Some(".results[]"),
        );
        assert_ne!(k1, k2);
        assert_ne!(k1, k3);
        assert_ne!(k1, k4);
        assert!(!k1.url.contains("hash_a"));

        // Different query, limit, or POST body must not collide in cache.
        let r1 = PageCacheKey::for_custom_source_request(
            "https://api.example.com/search",
            "bearer:hash_a",
            ExtractFormat::Text,
            None,
            "rust",
            5,
            Some(r#"{"q":"rust","limit":5}"#),
        );
        let r2 = PageCacheKey::for_custom_source_request(
            "https://api.example.com/search",
            "bearer:hash_a",
            ExtractFormat::Text,
            None,
            "python",
            5,
            Some(r#"{"q":"python","limit":5}"#),
        );
        let r3 = PageCacheKey::for_custom_source_request(
            "https://api.example.com/search",
            "bearer:hash_a",
            ExtractFormat::Text,
            None,
            "rust",
            10,
            Some(r#"{"q":"rust","limit":10}"#),
        );
        let r4 = PageCacheKey::for_custom_source_request(
            "https://api.example.com/search",
            "bearer:hash_a",
            ExtractFormat::Text,
            None,
            "rust",
            5,
            Some(r#"{"q":"rust","extra":true}"#),
        );
        assert_ne!(r1, r2);
        assert_ne!(r1, r3);
        assert_ne!(r1, r4);
        assert!(!r1.url.contains("rust"));
    }
}
