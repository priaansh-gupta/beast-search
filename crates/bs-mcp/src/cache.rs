#![forbid(unsafe_code)]
//! Byte-bounded TTL LRU page cache, chunk formatter, and bounded work semaphore.

use std::collections::{HashSet, VecDeque};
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
    /// Monotonic insertion timestamp for TTL eviction.
    cached_at: Instant,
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

        guard.total_bytes = guard.total_bytes.saturating_add(entry_bytes);
        guard.entries.push_back(CachedPage {
            key,
            url,
            title,
            text,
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
        Self {
            semaphore: Arc::new(Semaphore::new(permits.max(1))),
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
