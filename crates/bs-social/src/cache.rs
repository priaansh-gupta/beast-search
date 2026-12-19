#![forbid(unsafe_code)]
//! Lightweight OS file-based TTL cache for zero-key social and trend responses.
//!
//! Entries are stored as JSON envelopes in a namespaced directory under the OS
//! temp folder (or a caller-supplied directory). Missing, corrupt, or expired
//! cache files gracefully degrade to cache misses (`None`) without failing
//! caller operations.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Default TTL applied when callers do not specify one (15 minutes).
pub const DEFAULT_CACHE_TTL: Duration = Duration::from_secs(900);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEnvelope<T> {
    stored_at_secs: u64,
    ttl_secs: u64,
    payload: T,
}

/// File-backed JSON TTL cache stored in a local OS directory.
#[derive(Debug, Clone)]
pub struct FileCache {
    dir: PathBuf,
}

impl FileCache {
    /// Creates a cache rooted at `<os_temp>/beast-search-cache/<namespace>`.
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
        Self { dir }
    }

    /// Creates a cache rooted at an explicit directory path.
    #[must_use]
    pub fn with_dir(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Returns the backing cache directory.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Returns the default TTL duration (15 minutes).
    #[must_use]
    pub const fn default_ttl() -> Duration {
        DEFAULT_CACHE_TTL
    }

    /// Reads a cached value if it exists, is valid JSON, and has not expired.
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
                // Corrupt cache file: best-effort cleanup and graceful miss.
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

    /// Stores a serializable value with the given TTL using atomic temp-file rename.
    ///
    /// I/O and serialization failures are intentionally ignored so cache errors
    /// never disrupt search execution.
    pub fn set<T: Serialize>(&self, key: &str, value: &T, ttl: Duration) {
        if fs::create_dir_all(&self.dir).is_err() {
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
        let path = self.entry_path(key);
        let tmp_path = self
            .dir
            .join(format!("{}.tmp.{}", hash_key(key), std::process::id()));
        if fs::write(&tmp_path, bytes).is_ok() && fs::rename(&tmp_path, &path).is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
    }

    /// Removes a single entry from the cache if present.
    pub fn remove(&self, key: &str) {
        let _ = fs::remove_file(self.entry_path(key));
    }

    /// Deletes all `.json` cache entries in this cache directory.
    pub fn clear(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", hash_key(key)))
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Computes a deterministic 128-bit hex digest from two independent FNV-1a passes.
fn hash_key(key: &str) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for b in key.as_bytes() {
        h1 ^= u64::from(*b);
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 ^= u64::from(*b).wrapping_add(0x9e);
        h2 = h2.wrapping_mul(0x0100_0000_01b3).rotate_left(7);
    }
    format!("{h1:016x}{h2:016x}")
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
            "bs-social-cache-test-{label}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn cache_roundtrip_and_remove() {
        let dir = unique_temp_dir("roundtrip");
        let cache = FileCache::with_dir(&dir);

        assert_eq!(cache.get::<String>("missing"), None);
        cache.set(
            "k1",
            &vec!["alpha".to_string(), "beta".to_string()],
            Duration::from_secs(60),
        );
        let got: Option<Vec<String>> = cache.get("k1");
        assert_eq!(got, Some(vec!["alpha".to_string(), "beta".to_string()]));

        cache.remove("k1");
        assert_eq!(cache.get::<Vec<String>>("k1"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_handles_corrupt_json_and_missing_dir_gracefully() {
        let dir = unique_temp_dir("corrupt");
        let cache = FileCache::with_dir(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(cache.entry_path("bad"), b"{not-valid-json").expect("write");

        let got: Option<String> = cache.get("bad");
        assert_eq!(got, None);
        assert!(!cache.entry_path("bad").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_expires_entries_after_ttl() {
        let dir = unique_temp_dir("ttl");
        let cache = FileCache::with_dir(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        // Write an envelope stored 120 seconds ago with a 60 second TTL.
        let expired = CacheEnvelope {
            stored_at_secs: now_secs().saturating_sub(120),
            ttl_secs: 60,
            payload: "stale".to_string(),
        };
        let bytes = serde_json::to_vec(&expired).expect("serialize");
        fs::write(cache.entry_path("old"), bytes).expect("write");

        assert_eq!(cache.get::<String>("old"), None);

        // Fresh entry rejected when caller max_ttl is 0 seconds after age >= 1s.
        let slightly_old = CacheEnvelope {
            stored_at_secs: now_secs().saturating_sub(5),
            ttl_secs: 300,
            payload: "warm".to_string(),
        };
        fs::write(
            cache.entry_path("warm"),
            serde_json::to_vec(&slightly_old).expect("serialize"),
        )
        .expect("write");
        assert_eq!(
            cache.get_with_ttl::<String>("warm", Duration::from_secs(2)),
            None
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
