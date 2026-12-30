//! Bounded URL frontier (`VecDeque`) with optional `redb` disk spill and idempotent checkpointing.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
    sync::Arc,
};

use bs_core::error::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use crate::frontier_store::{QueuedItem, RedbFrontierStore};

/// Single crawl work item tracked in the frontier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontierEntry {
    /// Target URL to fetch.
    pub url: String,
    /// Canonicalized URL string.
    pub canonical_url: String,
    /// SHA-256 digest of `canonical_url` used for deduplication and export idempotency.
    pub idempotency_key: [u8; 32],
    /// Link distance from `start_urls`.
    pub depth: usize,
    /// Number of blocked-request retries attempted so far.
    pub retry_count: usize,
    /// Whether deduplication should be bypassed (used for blocked-request retries).
    pub dont_filter: bool,
}

/// Canonicalizes an `http`/`https` URL for deduplication and idempotency hashing.
///
/// Normalizes scheme/host casing, removes default ports, strips `#fragment` unless
/// `keep_fragment` is `true`, and sorts query parameters lexicographically.
#[must_use]
pub fn canonicalize_url(raw: &str, keep_fragment: bool) -> Option<String> {
    bs_core::url_norm::canonicalize_url(raw, keep_fragment)
}

/// Computes the 32-byte SHA-256 digest of `canonical_url`.
#[must_use]
pub fn url_hash(canonical_url: &str) -> [u8; 32] {
    let digest = Sha256::digest(canonical_url.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Formats a 32-byte SHA-256 digest as lowercase hexadecimal.
#[must_use]
pub fn url_hash_hex(hash: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in hash {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

struct MemoryFrontierState {
    queue: VecDeque<QueuedItem>,
    seen: HashSet<[u8; 32]>,
    seen_order: VecDeque<[u8; 32]>,
    exported: HashSet<[u8; 32]>,
    exported_order: VecDeque<[u8; 32]>,
    inflight: HashMap<[u8; 32], FrontierEntry>,
    highest_loaded_seq: u64,
}

/// Read-only snapshot of frontier queue and tracking counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FrontierPeekStats {
    /// Pending URLs waiting to be popped.
    pub queued: usize,
    /// Distinct URL hashes recorded for deduplication.
    pub seen: usize,
    /// Entries currently marked in flight.
    pub inflight: usize,
    /// Entries recorded as durably exported.
    pub exported: usize,
}

/// Bounded URL frontier backed by a capped `VecDeque` and optional `redb` ACID storage.
pub struct Frontier {
    max_in_memory_urls: usize,
    max_in_memory_seen: usize,
    keep_fragments: bool,
    resumed: bool,
    state: Mutex<MemoryFrontierState>,
    store: Option<Arc<RedbFrontierStore>>,
}

impl Frontier {
    /// Opens a bounded frontier (`max_in_memory_urls` cap, optional `crawldir` `redb` persistence).
    pub fn open(
        max_in_memory_urls: usize,
        keep_fragments: bool,
        crawldir: Option<&Path>,
    ) -> Result<Self> {
        let cap = max_in_memory_urls.max(1);
        let (store, resumed, initial_queue, highest_seq) = if let Some(dir) = crawldir {
            let (s, resumed) = RedbFrontierStore::open(dir)?;
            let batch = s.load_batch(0, cap)?;
            let max_seq = batch.last().and_then(|q| q.seq).unwrap_or(0);
            (Some(Arc::new(s)), resumed, VecDeque::from(batch), max_seq)
        } else {
            (None, false, VecDeque::with_capacity(cap.min(1024)), 0)
        };

        Ok(Self {
            max_in_memory_urls: cap,
            max_in_memory_seen: cap.saturating_mul(4).max(20_000),
            keep_fragments,
            resumed,
            state: Mutex::new(MemoryFrontierState {
                queue: initial_queue,
                seen: HashSet::new(),
                seen_order: VecDeque::new(),
                exported: HashSet::new(),
                exported_order: VecDeque::new(),
                inflight: HashMap::new(),
                highest_loaded_seq: highest_seq,
            }),
            store,
        })
    }

    /// Returns `true` if this frontier resumed unfinished state from `crawldir`.
    #[must_use]
    pub const fn resumed(&self) -> bool {
        self.resumed
    }

    /// Returns the current number of entries held inside the in-memory `VecDeque`.
    pub async fn in_memory_queue_len(&self) -> usize {
        self.state.lock().await.queue.len()
    }

    /// Enqueues a batch of `(url, depth, retry_count, dont_filter)` candidates.
    ///
    /// Returns `(enqueued_count, duplicates_filtered_count)`.
    pub async fn enqueue_batch(
        &self,
        candidates: impl IntoIterator<Item = (String, usize, usize, bool)>,
    ) -> Result<(usize, usize)> {
        let mut prepared = Vec::new();
        for (raw_url, depth, retry_count, dont_filter) in candidates {
            let Some(canonical_url) = canonicalize_url(&raw_url, self.keep_fragments) else {
                continue;
            };
            if depth > 0 && !dont_filter && bs_core::url_norm::is_crawl_trap(&canonical_url) {
                continue;
            }
            let idempotency_key = url_hash(&canonical_url);
            prepared.push(FrontierEntry {
                url: raw_url,
                canonical_url,
                idempotency_key,
                depth,
                retry_count,
                dont_filter,
            });
        }

        if prepared.is_empty() {
            return Ok((0, 0));
        }

        let mut guard = self.state.lock().await;
        if let Some(store) = &self.store {
            let (persisted, duplicates) = store.enqueue_batch(prepared)?;
            let count = persisted.len();
            for item in persisted {
                if guard.queue.len() < self.max_in_memory_urls {
                    if let Some(seq) = item.seq {
                        guard.highest_loaded_seq = guard.highest_loaded_seq.max(seq);
                    }
                    guard.queue.push_back(item);
                }
            }
            return Ok((count, duplicates));
        }

        let mut enqueued = 0_usize;
        let mut duplicates = 0_usize;
        for entry in prepared {
            if !entry.dont_filter && guard.seen.contains(&entry.idempotency_key) {
                duplicates += 1;
                continue;
            }
            if guard.queue.len() >= self.max_in_memory_urls {
                continue;
            }
            if guard.seen.insert(entry.idempotency_key) {
                guard.seen_order.push_back(entry.idempotency_key);
                if guard.seen_order.len() > self.max_in_memory_seen
                    && let Some(evicted) = guard.seen_order.pop_front()
                {
                    guard.seen.remove(&evicted);
                }
            }
            guard.queue.push_back(QueuedItem { seq: None, entry });
            enqueued += 1;
        }
        Ok((enqueued, duplicates))
    }

    /// Pops the next queued [`FrontierEntry`] for fetching, refilling from `redb` if needed.
    pub async fn pop_next(&self) -> Result<Option<FrontierEntry>> {
        let mut guard = self.state.lock().await;
        if guard.queue.is_empty()
            && let Some(store) = &self.store
        {
            let batch = store.load_batch(guard.highest_loaded_seq, self.max_in_memory_urls)?;
            for item in batch {
                if let Some(seq) = item.seq {
                    guard.highest_loaded_seq = guard.highest_loaded_seq.max(seq);
                }
                guard.queue.push_back(item);
            }
        }

        let Some(item) = guard.queue.pop_front() else {
            return Ok(None);
        };

        if let Some(store) = &self.store
            && let Some(seq) = item.seq
        {
            store.mark_inflight(seq, &item.entry)?;
        } else {
            guard
                .inflight
                .insert(item.entry.idempotency_key, item.entry.clone());
        }
        Ok(Some(item.entry))
    }

    /// Returns `true` if neither the in-memory `VecDeque` nor `redb` holds pending URLs.
    pub async fn is_empty(&self) -> Result<bool> {
        let guard = self.state.lock().await;
        if !guard.queue.is_empty() {
            return Ok(false);
        }
        if let Some(store) = &self.store {
            return Ok(store.queue_len()? == 0);
        }
        Ok(true)
    }

    /// Returns `true` if `idempotency_key` has already been exported.
    pub async fn is_exported(&self, idempotency_key: &[u8; 32]) -> Result<bool> {
        if let Some(store) = &self.store {
            return store.is_exported(idempotency_key);
        }
        Ok(self.state.lock().await.exported.contains(idempotency_key))
    }

    /// Lock-free inspection of the next queued [`FrontierEntry`] without
    /// popping it or acquiring a `redb` write transaction.
    pub async fn peek_next(&self) -> Result<Option<FrontierEntry>> {
        if let Some(store) = &self.store {
            return store.peek_next();
        }
        Ok(self
            .state
            .lock()
            .await
            .queue
            .front()
            .map(|i| i.entry.clone()))
    }

    /// Lock-free snapshot of frontier counts (`queued`, `seen`, `inflight`,
    /// `exported`) without mutating state or acquiring a `redb` write lock.
    pub async fn peek_stats(&self) -> Result<FrontierPeekStats> {
        if let Some(store) = &self.store {
            let (queued, seen, inflight, exported) = store.peek_counts()?;
            return Ok(FrontierPeekStats {
                queued,
                seen,
                inflight,
                exported,
            });
        }
        let guard = self.state.lock().await;
        Ok(FrontierPeekStats {
            queued: guard.queue.len(),
            seen: guard.seen.len(),
            inflight: guard.inflight.len(),
            exported: guard.exported.len(),
        })
    }

    /// Marks an entry finished and atomically claims its export idempotency key.
    ///
    /// Returns `true` if `record_export` is `true` and this key had not yet been exported.
    pub async fn finish_entry(
        &self,
        idempotency_key: &[u8; 32],
        record_export: bool,
    ) -> Result<bool> {
        if let Some(store) = &self.store {
            return store.finish_entry(idempotency_key, record_export);
        }
        let mut guard = self.state.lock().await;
        guard.inflight.remove(idempotency_key);
        if !record_export {
            return Ok(false);
        }
        if !guard.exported.insert(*idempotency_key) {
            return Ok(false);
        }
        guard.exported_order.push_back(*idempotency_key);
        if guard.exported_order.len() > self.max_in_memory_seen
            && let Some(evicted) = guard.exported_order.pop_front()
        {
            guard.exported.remove(&evicted);
        }
        Ok(true)
    }

    /// Flushes durable checkpoint metadata to disk (`completed = false` on pause, `true` on finish).
    pub async fn checkpoint(&self, mark_completed: bool) -> Result<()> {
        if let Some(store) = &self.store {
            store.flush_sync(mark_completed)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn enqueue_batch_skips_crawl_traps_for_discovered_urls() {
        let frontier = Frontier::open(100, false, None).expect("open memory frontier");
        let (enqueued, dups) = frontier
            .enqueue_batch([
                ("https://example.com/docs".to_string(), 0, 0, false),
                (
                    "https://example.com/items?page=999".to_string(),
                    1,
                    0,
                    false,
                ),
                ("https://example.com/a/b/a/b/a/b".to_string(), 1, 0, false),
                (
                    "https://example.com/events?year=2026&month=05".to_string(),
                    1,
                    0,
                    false,
                ),
                (
                    "https://example.com/docs/getting-started".to_string(),
                    1,
                    0,
                    false,
                ),
            ])
            .await
            .expect("enqueue succeeds");

        assert_eq!(enqueued, 2);
        assert_eq!(dups, 0);
        assert_eq!(frontier.in_memory_queue_len().await, 2);
    }

    #[tokio::test]
    async fn peek_next_and_peek_stats_do_not_mutate_redb_or_memory_frontier() {
        let dir = tempfile::tempdir().expect("tempdir");
        let frontier = Frontier::open(100, false, Some(dir.path())).expect("open redb frontier");
        frontier
            .enqueue_batch([
                ("https://example.com/one".to_string(), 0, 0, false),
                ("https://example.com/two".to_string(), 0, 0, false),
            ])
            .await
            .expect("enqueue");

        let peeked = frontier
            .peek_next()
            .await
            .expect("peek_next")
            .expect("item");
        assert_eq!(peeked.url, "https://example.com/one");

        let stats = frontier.peek_stats().await.expect("peek_stats");
        assert_eq!(
            stats,
            FrontierPeekStats {
                queued: 2,
                seen: 2,
                inflight: 0,
                exported: 0,
            }
        );

        // Calling peek_next again returns the same head item (non-destructive).
        let popped = frontier.pop_next().await.expect("pop_next").expect("item");
        assert_eq!(popped.url, peeked.url);
    }
}
