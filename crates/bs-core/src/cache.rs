#![forbid(unsafe_code)]
//! Bounded in-memory TTL+LRU/byte-budget cache and atomic bounded on-disk `FileCache`.

use std::{
    collections::{HashMap, VecDeque},
    fs,
    hash::Hash,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Default TTL applied when callers do not specify one (15 minutes).
pub const DEFAULT_FILE_CACHE_TTL: Duration = Duration::from_secs(900);

/// Default maximum number of JSON entries retained on disk by [`FileCache`].
pub const DEFAULT_FILE_CACHE_MAX_ENTRIES: usize = 512;

/// Default maximum aggregate bytes retained on disk by [`FileCache`] (32 MiB).
pub const DEFAULT_FILE_CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// Default retry backoffs on Windows `PermissionDenied` during atomic file replace.
const RENAME_RETRY_BACKOFFS_MS: [u64; 5] = [10, 20, 50, 100, 200];

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Computes a deterministic 128-bit lowercase hex digest from two FNV-1a passes.
///
/// Safe for cache filenames across all OSes (strictly `[0-9a-f]{32}`).
#[must_use]
pub fn hash_key_hex(key: &str) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for &b in key.as_bytes() {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 ^= u64::from(b).wrapping_add(0x9e);
        h2 = h2.wrapping_mul(0x0100_0000_01b3).rotate_left(7);
    }
    format!("{h1:016x}{h2:016x}")
}

struct LruEntry<V> {
    value: V,
    size_bytes: usize,
    inserted_at: Instant,
    seq: u64,
}

struct LruInner<K, V> {
    map: HashMap<K, LruEntry<V>>,
    order: VecDeque<(K, u64)>,
    next_seq: u64,
    total_bytes: usize,
}

impl<K, V> Default for LruInner<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            next_seq: 0,
            total_bytes: 0,
        }
    }
}

/// Thread-safe bounded in-memory cache enforcing max entry count, max total bytes,
/// TTL expiration, and LRU eviction.
///
/// Uses generation-stamped [`VecDeque`] entries for amortized `O(1)` lookup and
/// refresh without scanning the entire queue. Recovers cleanly from poisoned mutexes.
#[derive(Clone)]
pub struct TtlLruCache<K, V> {
    inner: Arc<Mutex<LruInner<K, V>>>,
    max_entries: usize,
    max_bytes: usize,
    ttl: Duration,
}

impl<K, V> std::fmt::Debug for TtlLruCache<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TtlLruCache")
            .field("max_entries", &self.max_entries)
            .field("max_bytes", &self.max_bytes)
            .field("ttl", &self.ttl)
            .finish_non_exhaustive()
    }
}

impl<K, V> TtlLruCache<K, V>
where
    K: Eq + Hash + Clone,
    V: Clone,
{
    /// Creates a cache bounded by `max_entries`, `max_bytes`, and `ttl`.
    #[must_use]
    pub fn new(max_entries: usize, max_bytes: usize, ttl: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(LruInner::default())),
            max_entries,
            max_bytes,
            ttl,
        }
    }

    /// Looks up `key`, returning `None` if absent or expired, and refreshes LRU recency.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<V> {
        let mut guard = self.lock();
        let now = Instant::now();
        self.evict_expired_locked(&mut guard, now);
        let seq = next_sequence(&mut guard.next_seq);
        let entry = guard.map.get_mut(key)?;
        entry.seq = seq;
        let val = entry.value.clone();
        guard.order.push_back((key.clone(), seq));
        compact_order_if_bloated(&mut guard, self.max_entries);
        Some(val)
    }

    /// Inserts or replaces `key` with accounted `size_bytes`.
    ///
    /// Entries exceeding `max_bytes` (or when `max_entries == 0`) are ignored.
    pub fn insert(&self, key: K, value: V, size_bytes: usize) {
        let mut guard = self.lock();
        let now = Instant::now();
        self.evict_expired_locked(&mut guard, now);

        if let Some(old) = guard.map.remove(&key) {
            guard.total_bytes = guard.total_bytes.saturating_sub(old.size_bytes);
        }

        if self.max_entries == 0 || size_bytes > self.max_bytes {
            return;
        }

        while guard.map.len() >= self.max_entries
            || guard.total_bytes.saturating_add(size_bytes) > self.max_bytes
        {
            if !evict_one_lru(&mut guard) {
                break;
            }
        }

        let seq = next_sequence(&mut guard.next_seq);
        guard.total_bytes = guard.total_bytes.saturating_add(size_bytes);
        guard.order.push_back((key.clone(), seq));
        guard.map.insert(
            key,
            LruEntry {
                value,
                size_bytes,
                inserted_at: now,
                seq,
            },
        );
        compact_order_if_bloated(&mut guard, self.max_entries);
    }

    /// Removes `key` if present, returning its cached value.
    pub fn remove(&self, key: &K) -> Option<V> {
        let mut guard = self.lock();
        let old = guard.map.remove(key)?;
        guard.total_bytes = guard.total_bytes.saturating_sub(old.size_bytes);
        Some(old.value)
    }

    /// Removes all entries and resets accounted byte usage to zero.
    pub fn clear(&self) {
        let mut guard = self.lock();
        guard.map.clear();
        guard.order.clear();
        guard.total_bytes = 0;
    }

    /// Explicitly removes all expired entries.
    pub fn prune_expired(&self) {
        let mut guard = self.lock();
        self.evict_expired_locked(&mut guard, Instant::now());
    }

    /// Returns `(entry_count, total_bytes)` currently retained.
    #[must_use]
    pub fn stats(&self) -> (usize, usize) {
        let guard = self.lock();
        (guard.map.len(), guard.total_bytes)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, LruInner<K, V>> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn evict_expired_locked(&self, guard: &mut LruInner<K, V>, now: Instant) {
        let ttl = self.ttl;
        let mut freed = 0usize;
        guard.map.retain(|_, entry| {
            let keep = now.duration_since(entry.inserted_at) < ttl;
            if !keep {
                freed = freed.saturating_add(entry.size_bytes);
            }
            keep
        });
        if freed > 0 {
            guard.total_bytes = guard.total_bytes.saturating_sub(freed);
            guard
                .order
                .retain(|(k, s)| guard.map.get(k).is_some_and(|e| e.seq == *s));
        }
    }
}

fn next_sequence(counter: &mut u64) -> u64 {
    *counter = counter.wrapping_add(1);
    *counter
}

fn evict_one_lru<K: Eq + Hash, V>(guard: &mut LruInner<K, V>) -> bool {
    while let Some((k, s)) = guard.order.pop_front() {
        let matches_live = guard.map.get(&k).is_some_and(|e| e.seq == s);
        if matches_live && let Some(old) = guard.map.remove(&k) {
            guard.total_bytes = guard.total_bytes.saturating_sub(old.size_bytes);
            return true;
        }
    }
    false
}

fn compact_order_if_bloated<K: Eq + Hash, V>(guard: &mut LruInner<K, V>, max_entries: usize) {
    let threshold = max_entries.saturating_mul(4).max(64);
    if guard.order.len() > threshold {
        guard
            .order
            .retain(|(k, s)| guard.map.get(k).is_some_and(|e| e.seq == *s));
    }
}

/// Conditional HTTP cache validators (`ETag` / `Last-Modified`) stored alongside
/// a cached entry for `If-None-Match` / `If-Modified-Since` revalidation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionalMeta {
    /// Raw HTTP `ETag` response header value (e.g. `"abc123"` or `W/"abc123"`).
    pub etag: Option<String>,
    /// Raw HTTP `Last-Modified` response header value.
    pub last_modified: Option<String>,
}

impl ConditionalMeta {
    /// Extracts `ETag` and `Last-Modified` validators from HTTP response headers.
    ///
    /// Returns `None` if neither header is present and non-empty.
    #[must_use]
    pub fn from_headers(headers: &[(String, String)]) -> Option<Self> {
        let etag = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("etag"))
            .map(|(_, v)| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let last_modified = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("last-modified"))
            .map(|(_, v)| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if etag.is_none() && last_modified.is_none() {
            None
        } else {
            Some(Self {
                etag,
                last_modified,
            })
        }
    }

    /// Returns `true` when neither `etag` nor `last_modified` is populated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.etag.is_none() && self.last_modified.is_none()
    }

    /// Builds conditional HTTP request headers (`If-None-Match`, `If-Modified-Since`).
    #[must_use]
    pub fn request_headers(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::with_capacity(2);
        if let Some(etag) = &self.etag
            && !etag.trim().is_empty()
        {
            out.push(("if-none-match", etag.trim().to_string()));
        }
        if let Some(lm) = &self.last_modified
            && !lm.trim().is_empty()
        {
            out.push(("if-modified-since", lm.trim().to_string()));
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEnvelope<T> {
    stored_at_secs: u64,
    ttl_secs: u64,
    payload: T,
}

/// Bounded file-backed JSON TTL cache with atomic unique temp-file writes and
/// automatic eviction on entry-count, aggregate byte, and TTL limits.
#[derive(Debug, Clone)]
pub struct FileCache {
    dir: PathBuf,
    max_entries: usize,
    max_bytes: usize,
}

impl FileCache {
    /// Creates a cache rooted at `<os_temp>/beast-search-cache/<namespace>` with default bounds.
    #[must_use]
    pub fn new(namespace: &str) -> Self {
        let safe_ns: String = namespace
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let dir = std::env::temp_dir()
            .join("beast-search-cache")
            .join(if safe_ns.is_empty() {
                "default"
            } else {
                &safe_ns
            });
        Self::with_limits(
            dir,
            DEFAULT_FILE_CACHE_MAX_ENTRIES,
            DEFAULT_FILE_CACHE_MAX_BYTES,
        )
    }

    /// Creates a cache rooted at `dir` with default count and byte bounds.
    #[must_use]
    pub fn with_dir(dir: impl Into<PathBuf>) -> Self {
        Self::with_limits(
            dir,
            DEFAULT_FILE_CACHE_MAX_ENTRIES,
            DEFAULT_FILE_CACHE_MAX_BYTES,
        )
    }

    /// Creates a cache rooted at `dir` enforcing `max_entries` and `max_bytes`.
    #[must_use]
    pub fn with_limits(dir: impl Into<PathBuf>, max_entries: usize, max_bytes: usize) -> Self {
        Self {
            dir: dir.into(),
            max_entries,
            max_bytes,
        }
    }

    /// Returns the backing cache directory.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Returns the configured maximum number of `.json` entries.
    #[must_use]
    pub const fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Returns the configured maximum aggregate bytes across `.json` entries.
    #[must_use]
    pub const fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Returns the default TTL duration (15 minutes).
    #[must_use]
    pub const fn default_ttl() -> Duration {
        DEFAULT_FILE_CACHE_TTL
    }

    /// Reads a cached value if present, valid JSON, and unexpired.
    #[must_use]
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.get_internal(key, None)
    }

    /// Reads a cached value enforcing both the stored TTL and `max_ttl`.
    #[must_use]
    pub fn get_with_ttl<T: DeserializeOwned>(&self, key: &str, max_ttl: Duration) -> Option<T> {
        self.get_internal(key, Some(max_ttl))
    }

    fn get_internal<T: DeserializeOwned>(&self, key: &str, max_ttl: Option<Duration>) -> Option<T> {
        let path = self.entry_path(key);
        let bytes = fs::read(&path).ok()?;
        let env: CacheEnvelope<T> = match serde_json::from_slice(&bytes) {
            Ok(env) => env,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return None;
            }
        };
        let now = now_secs();
        let effective_ttl = match max_ttl {
            Some(max) => env.ttl_secs.min(max.as_secs()),
            None => env.ttl_secs,
        };
        if now < env.stored_at_secs || now.saturating_sub(env.stored_at_secs) > effective_ttl {
            let _ = fs::remove_file(&path);
            return None;
        }
        Some(env.payload)
    }

    /// Stores a serializable value with atomic unique temp-file write + rename.
    ///
    /// Cleans up temp files on any failure, skips payloads larger than `max_bytes`,
    /// and evicts stale/oldest entries to stay within `max_entries` and `max_bytes`.
    pub fn set<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) {
        if self.max_entries == 0 || self.max_bytes == 0 {
            return;
        }
        let env = CacheEnvelope {
            stored_at_secs: now_secs(),
            ttl_secs: ttl.as_secs(),
            payload: value,
        };
        let Ok(bytes) = serde_json::to_vec(&env) else {
            return;
        };
        if bytes.len() > self.max_bytes {
            return;
        }
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }

        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = self.entry_path(key);
        let tmp_path = self.dir.join(format!(
            "{}.tmp.{}.{seq}",
            hash_key_hex(key),
            std::process::id()
        ));

        if fs::write(&tmp_path, &bytes).is_err() {
            let _ = fs::remove_file(&tmp_path);
            return;
        }
        if !rename_with_retry(&tmp_path, &path) {
            let _ = fs::remove_file(&tmp_path);
            return;
        }
        let _ = self.prune();
    }

    /// Removes a single entry from the cache if present.
    pub fn remove(&self, key: &str) {
        let _ = fs::remove_file(self.entry_path(key));
    }

    /// Reads conditional HTTP validator metadata (`ETag` / `Last-Modified`) for `key`.
    #[must_use]
    pub fn get_conditional_meta(&self, key: &str) -> Option<ConditionalMeta> {
        let path = self.meta_path(key);
        let bytes = fs::read(&path).ok()?;
        let env: CacheEnvelope<ConditionalMeta> = match serde_json::from_slice(&bytes) {
            Ok(env) => env,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return None;
            }
        };
        let now = now_secs();
        if now < env.stored_at_secs || now.saturating_sub(env.stored_at_secs) > env.ttl_secs {
            let _ = fs::remove_file(&path);
            return None;
        }
        (!env.payload.is_empty()).then_some(env.payload)
    }

    /// Stores conditional HTTP validator metadata (`ETag` / `Last-Modified`) in a
    /// `<hash>.meta.json` sidecar file managed automatically by [`Self::prune`] and [`Self::clear`].
    pub fn set_conditional_meta(&self, key: &str, meta: &ConditionalMeta, ttl: Duration) {
        if meta.is_empty() || self.max_entries == 0 || self.max_bytes == 0 {
            return;
        }
        let env = CacheEnvelope {
            stored_at_secs: now_secs(),
            ttl_secs: ttl.as_secs(),
            payload: meta,
        };
        let Ok(bytes) = serde_json::to_vec(&env) else {
            return;
        };
        if bytes.len() > self.max_bytes {
            return;
        }
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = self.meta_path(key);
        let tmp_path = self.dir.join(format!(
            "{}.meta.tmp.{}.{seq}",
            hash_key_hex(key),
            std::process::id()
        ));
        if fs::write(&tmp_path, &bytes).is_err() {
            let _ = fs::remove_file(&tmp_path);
            return;
        }
        if !rename_with_retry(&tmp_path, &path) {
            let _ = fs::remove_file(&tmp_path);
            return;
        }
        let _ = self.prune();
    }

    /// Removes conditional HTTP validator metadata for `key` if present.
    pub fn remove_conditional_meta(&self, key: &str) {
        let _ = fs::remove_file(self.meta_path(key));
    }

    /// Deletes all `.json` cache entries and orphaned `.tmp.*` files in this directory.
    pub fn clear(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_json_entry(&path) || is_tmp_entry(&path) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Removes orphaned temp files, expired/corrupt `.json` entries, and oldest
    /// entries exceeding `max_entries` or `max_bytes`. Returns count removed.
    pub fn prune(&self) -> usize {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return 0;
        };
        let now = now_secs();
        let mut removed = 0usize;
        let mut live: Vec<(PathBuf, u64, u64)> = Vec::new();
        let mut total_bytes = 0u64;

        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());

            if is_tmp_entry(&path) {
                if now.saturating_sub(mtime) >= ORPHAN_TMP_MAX_AGE_SECS
                    && fs::remove_file(&path).is_ok()
                {
                    removed += 1;
                }
                continue;
            }
            if !is_json_entry(&path) {
                continue;
            }
            let expired = read_envelope_expiry(&path)
                .is_none_or(|(stored, ttl)| now < stored || now.saturating_sub(stored) > ttl);
            if expired {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
                continue;
            }
            let size = meta.len();
            total_bytes = total_bytes.saturating_add(size);
            live.push((path, mtime, size));
        }

        if live.len() <= self.max_entries && total_bytes <= self.max_bytes as u64 {
            return removed;
        }

        // Oldest first so least-recently-written entries are evicted first.
        live.sort_by_key(|(_, mtime, _)| *mtime);
        let mut remaining = live.len();
        for (path, _, size) in live {
            if remaining <= self.max_entries && total_bytes <= self.max_bytes as u64 {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                removed += 1;
                remaining = remaining.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(size);
            }
        }
        removed
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", hash_key_hex(key)))
    }

    fn meta_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.meta.json", hash_key_hex(key)))
    }
}

#[derive(Deserialize)]
struct ExpiryHeader {
    stored_at_secs: u64,
    ttl_secs: u64,
}

fn read_envelope_expiry(path: &Path) -> Option<(u64, u64)> {
    let bytes = fs::read(path).ok()?;
    let hdr: ExpiryHeader = serde_json::from_slice(&bytes).ok()?;
    Some((hdr.stored_at_secs, hdr.ttl_secs))
}

fn is_json_entry(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("json")
}

fn is_tmp_entry(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.contains(".tmp."))
}

fn rename_with_retry(src: &Path, dst: &Path) -> bool {
    if fs::rename(src, dst).is_ok() {
        return true;
    }
    for delay_ms in RENAME_RETRY_BACKOFFS_MS {
        std::thread::sleep(Duration::from_millis(delay_ms));
        match fs::rename(src, dst) {
            Ok(()) => return true,
            Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => continue,
            Err(_) => return false,
        }
    }
    // Never delete `dst` before confirming `src` moved cleanly; on persistent lock,
    // leave the existing cache entry intact and let caller clean up `src`.
    false
}

/// Orphaned temporary files older than this threshold are removed during prune.
const ORPHAN_TMP_MAX_AGE_SECS: u64 = 300;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "bs-core-cache-test-{label}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn ttl_lru_enforces_count_bytes_and_recency() {
        let cache = TtlLruCache::new(2, 10, Duration::from_secs(60));
        cache.insert("a", "1111", 4);
        cache.insert("b", "2222", 4);
        assert_eq!(cache.stats(), (2, 8));

        // Touch "a" so "b" becomes LRU.
        assert_eq!(cache.get(&"a"), Some("1111"));
        cache.insert("c", "3333", 4);
        assert_eq!(cache.get(&"a"), Some("1111"));
        assert_eq!(cache.get(&"b"), None);
        assert_eq!(cache.get(&"c"), Some("3333"));

        // Oversized entry rejected without wiping live entries.
        cache.insert("huge", "xxxxxxxxxxxx", 12);
        assert_eq!(cache.stats(), (2, 8));
    }

    #[test]
    fn file_cache_enforces_max_entries_and_bytes() {
        let dir = unique_temp_dir("bounds");
        let cache = FileCache::with_limits(&dir, 3, 2048);

        for i in 0..8 {
            cache.set(
                &format!("k{i}"),
                &format!("val-{i}"),
                Duration::from_secs(60),
            );
        }

        let json_count = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| is_json_entry(&e.path()))
            .count();
        assert!(json_count <= 3, "expected <= 3 entries, got {json_count}");

        // Payload exceeding max_bytes is skipped cleanly without leaving tmp files.
        let giant = "x".repeat(4096);
        cache.set("giant", &giant, Duration::from_secs(60));
        assert_eq!(cache.get::<String>("giant"), None);
        let tmp_count = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| is_tmp_entry(&e.path()))
            .count();
        assert_eq!(tmp_count, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_cache_roundtrip_and_corrupt_cleanup() {
        let dir = unique_temp_dir("corrupt");
        let cache = FileCache::with_dir(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(cache.entry_path("bad"), b"{corrupt").unwrap();
        assert_eq!(cache.get::<String>("bad"), None);
        assert!(!cache.entry_path("bad").exists());

        cache.set("ok", &vec!["a", "b"], Duration::from_secs(60));
        assert_eq!(
            cache.get::<Vec<String>>("ok"),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn conditional_meta_sidecar_roundtrip_and_headers() {
        let dir = unique_temp_dir("cond-meta");
        let cache = FileCache::with_dir(&dir);
        let resp_headers = vec![
            ("Content-Type".to_string(), "text/html".to_string()),
            ("ETag".to_string(), "W/\"abc-123\"".to_string()),
            (
                "Last-Modified".to_string(),
                "Wed, 21 Oct 2026 07:28:00 GMT".to_string(),
            ),
        ];
        let meta = ConditionalMeta::from_headers(&resp_headers).unwrap();
        cache.set_conditional_meta("https://example.com/doc", &meta, Duration::from_secs(60));

        let loaded = cache
            .get_conditional_meta("https://example.com/doc")
            .expect("meta roundtrip");
        assert_eq!(loaded, meta);
        assert_eq!(
            loaded.request_headers(),
            vec![
                ("if-none-match", "W/\"abc-123\"".to_string()),
                (
                    "if-modified-since",
                    "Wed, 21 Oct 2026 07:28:00 GMT".to_string()
                ),
            ]
        );

        assert_eq!(ConditionalMeta::from_headers(&[]), None);
        cache.remove_conditional_meta("https://example.com/doc");
        assert_eq!(cache.get_conditional_meta("https://example.com/doc"), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
