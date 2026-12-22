#![forbid(unsafe_code)]
//! Per-engine token bucket rate limiting, circuit breakers, and singleflight query coalescing.

use std::{collections::HashMap, future::Future, sync::Arc, time::Duration};

use bs_core::{BeastError, Result, TokenBucket, traits::SearchResult};
use tokio::{
    sync::{Mutex, watch},
    time::Instant,
};

/// Per-engine rate limiter and progressive circuit breaker state.
#[derive(Debug)]
pub struct EngineHealth {
    cooldown: Duration,
    buckets: Mutex<HashMap<&'static str, TokenBucket>>,
    breakers: Mutex<HashMap<&'static str, (Instant, String, u32)>>,
}

const TRANSIENT_BACKOFF_SECS: [u64; 3] = [5, 15, 60];

fn is_hard_block_reason(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains("captcha") || lower.contains("anubis") || lower.contains("429")
}

fn bucket_params_for(engine: &'static str) -> (f64, f64) {
    match engine {
        "duckduckgo" | "duckduckgo_lite" | "mojeek" | "startpage" => (2.0, 1.0),
        _ => (8.0, 4.0),
    }
}

impl EngineHealth {
    /// Creates an [`EngineHealth`] tracker with maximum `cooldown` circuit-breaker duration.
    #[must_use]
    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown,
            buckets: Mutex::new(HashMap::new()),
            breakers: Mutex::new(HashMap::new()),
        }
    }

    /// Checks whether `engine` is currently in cooldown, returning the failure reason if so.
    ///
    /// When the cooldown expires, returns `None` to allow a half-open probe while
    /// retaining the consecutive failure streak until [`Self::record_success`] is called.
    pub async fn check_breaker(&self, engine: &'static str) -> Option<String> {
        let now = Instant::now();
        let guard = self.breakers.lock().await;
        if let Some((until, reason, _streak)) = guard.get(engine)
            && now < *until
        {
            return Some(reason.clone());
        }
        None
    }

    /// Trips the circuit breaker for `engine` using progressive backoff (`5s -> 15s -> 60s`)
    /// on transient blocks (`HTTP 202`, `503`), and full `self.cooldown` immediately on
    /// hard blocks (`CAPTCHA`, `anubis`, `HTTP 429`).
    pub async fn trip_breaker(&self, engine: &'static str, reason: impl Into<String>) {
        if self.cooldown.is_zero() {
            return;
        }
        let reason = reason.into();
        let hard = is_hard_block_reason(&reason);
        let mut guard = self.breakers.lock().await;
        let prev_streak = guard.get(engine).map_or(0, |(_, _, s)| *s);
        let next_streak = prev_streak.saturating_add(1);
        let backoff = if hard {
            self.cooldown
        } else {
            let idx =
                (next_streak.saturating_sub(1) as usize).min(TRANSIENT_BACKOFF_SECS.len() - 1);
            Duration::from_secs(TRANSIENT_BACKOFF_SECS[idx]).min(self.cooldown)
        };
        let until = Instant::now() + backoff;
        guard.insert(engine, (until, reason, next_streak));
    }

    /// Resets the circuit-breaker failure streak for `engine` after a non-empty HTTP 200.
    pub async fn record_success(&self, engine: &'static str) {
        let mut guard = self.breakers.lock().await;
        guard.remove(engine);
    }

    /// Acquires a token from `engine`'s [`TokenBucket`], waiting at most `deadline`.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Timeout`] if `deadline` elapses before a token is available.
    pub async fn acquire_token(&self, engine: &'static str, deadline: Instant) -> Result<()> {
        let (burst, refill) = bucket_params_for(engine);
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(BeastError::Timeout);
            }
            let wait = {
                let mut guard = self.buckets.lock().await;
                let bucket = guard
                    .entry(engine)
                    .or_insert_with(|| TokenBucket::new(burst, refill));
                bucket.try_acquire_at(now)
            };
            match wait {
                None => return Ok(()),
                Some(dur) => {
                    if now + dur > deadline {
                        return Err(BeastError::Timeout);
                    }
                    tokio::time::sleep(dur).await;
                }
            }
        }
    }
}

type SharedSearch = Arc<Result<SearchResult>>;
type SearchInFlight = HashMap<(String, usize), watch::Receiver<Option<SharedSearch>>>;

/// Singleflight coalescer deduplicating concurrent identical meta-search queries.
#[derive(Debug, Default)]
pub struct SearchCoalescer {
    in_flight: std::sync::Mutex<SearchInFlight>,
}

impl SearchCoalescer {
    /// Creates an empty [`SearchCoalescer`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            in_flight: std::sync::Mutex::new(HashMap::new()),
        }
    }

    /// Executes `work` once per concurrent `(query, limit)` key, sharing the result.
    ///
    /// # Errors
    ///
    /// Propagates the leader's [`BeastError`] to all coalesced callers.
    pub async fn run<F, Fut>(&self, query: &str, limit: usize, work: F) -> Result<SearchResult>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<SearchResult>>,
    {
        let key = (query.to_string(), limit);
        let (tx, mut rx, is_leader) = {
            let mut guard = self
                .in_flight
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing_rx) = guard.get(&key) {
                (None, existing_rx.clone(), false)
            } else {
                let (tx, rx) = watch::channel(None);
                guard.insert(key.clone(), rx.clone());
                (Some(tx), rx, true)
            }
        };

        if !is_leader {
            loop {
                if let Some(shared) = rx.borrow_and_update().as_ref() {
                    return unpack_search(shared);
                }
                if rx.changed().await.is_err() {
                    return Err(BeastError::SearchFailed(
                        "coalesced search request cancelled".to_string(),
                    ));
                }
            }
        }

        let Some(tx) = tx else {
            return Err(BeastError::SearchFailed(
                "coalesced search leader missing sender".to_string(),
            ));
        };
        let mut guard = SearchGuard {
            in_flight: &self.in_flight,
            key: Some(key),
            tx: Some(tx),
        };
        let outcome = Arc::new(work().await);
        guard.complete(Arc::clone(&outcome));
        unpack_search(&outcome)
    }
}

fn unpack_search(shared: &SharedSearch) -> Result<SearchResult> {
    match shared.as_ref() {
        Ok(res) => Ok(res.clone()),
        Err(BeastError::SearchEmptyQuery) => Err(BeastError::SearchEmptyQuery),
        Err(BeastError::SearchBangUnsupported) => Err(BeastError::SearchBangUnsupported),
        Err(BeastError::Timeout) => Err(BeastError::Timeout),
        Err(other) => Err(BeastError::SearchFailed(other.to_string())),
    }
}

struct SearchGuard<'a> {
    in_flight: &'a std::sync::Mutex<SearchInFlight>,
    key: Option<(String, usize)>,
    tx: Option<watch::Sender<Option<SharedSearch>>>,
}

impl SearchGuard<'_> {
    fn complete(&mut self, outcome: SharedSearch) {
        if let Some(key) = self.key.take() {
            let mut guard = self
                .in_flight
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.remove(&key);
        }
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(outcome));
        }
    }
}

impl Drop for SearchGuard<'_> {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            let mut guard = self
                .in_flight
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.remove(&key);
        }
        if let Some(tx) = self.tx.take() {
            let cancelled = Arc::new(Err(BeastError::SearchFailed(
                "coalesced search request dropped".to_string(),
            )));
            let _ = tx.send(Some(cancelled));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn progressive_backoff_escalates_and_resets_on_success() {
        let health = EngineHealth::new(Duration::from_secs(60));

        // Transient HTTP 202 uses 5s -> 15s -> 60s.
        health.trip_breaker("duckduckgo", "HTTP 202").await;
        {
            let guard = health.breakers.lock().await;
            let (until, reason, streak) = guard.get("duckduckgo").unwrap();
            assert_eq!(reason, "HTTP 202");
            assert_eq!(*streak, 1);
            let remaining = until.saturating_duration_since(Instant::now());
            assert!(remaining <= Duration::from_secs(5));
            assert!(remaining >= Duration::from_secs(4));
        }

        // Second consecutive failure escalates to 15s.
        health.trip_breaker("duckduckgo", "HTTP 202").await;
        {
            let guard = health.breakers.lock().await;
            let (until, _, streak) = guard.get("duckduckgo").unwrap();
            assert_eq!(*streak, 2);
            let remaining = until.saturating_duration_since(Instant::now());
            assert!(remaining <= Duration::from_secs(15));
            assert!(remaining >= Duration::from_secs(14));
        }

        // Third consecutive failure escalates to 60s.
        health.trip_breaker("duckduckgo", "HTTP 503").await;
        {
            let guard = health.breakers.lock().await;
            let (until, _, streak) = guard.get("duckduckgo").unwrap();
            assert_eq!(*streak, 3);
            let remaining = until.saturating_duration_since(Instant::now());
            assert!(remaining <= Duration::from_secs(60));
            assert!(remaining >= Duration::from_secs(59));
        }

        // Success resets the streak completely.
        health.record_success("duckduckgo").await;
        assert!(health.check_breaker("duckduckgo").await.is_none());
        assert!(!health.breakers.lock().await.contains_key("duckduckgo"));
    }

    #[tokio::test]
    async fn hard_block_uses_full_cooldown_immediately() {
        let health = EngineHealth::new(Duration::from_secs(60));
        for reason in ["CAPTCHA", "anubis", "HTTP 429"] {
            let engine = if reason == "CAPTCHA" {
                "mojeek"
            } else if reason == "anubis" {
                "startpage"
            } else {
                "bing"
            };
            health.trip_breaker(engine, reason).await;
            let guard = health.breakers.lock().await;
            let (until, stored, streak) = guard.get(engine).unwrap();
            assert_eq!(stored, reason);
            assert_eq!(*streak, 1);
            let remaining = until.saturating_duration_since(Instant::now());
            assert!(remaining >= Duration::from_secs(59));
        }
    }

    #[tokio::test]
    async fn expired_breaker_allows_half_open_probe_but_keeps_streak() {
        let health = EngineHealth::new(Duration::from_secs(60));
        {
            let mut guard = health.breakers.lock().await;
            guard.insert(
                "duckduckgo",
                (
                    Instant::now() - Duration::from_secs(1),
                    "HTTP 202".to_string(),
                    1,
                ),
            );
        }

        // Cooldown expired -> half-open probe allowed.
        assert!(health.check_breaker("duckduckgo").await.is_none());

        // If probe fails again, streak increments 1 -> 2 (15s), not back to 1 (5s).
        health.trip_breaker("duckduckgo", "HTTP 202").await;
        let guard = health.breakers.lock().await;
        let (until, _, streak) = guard.get("duckduckgo").unwrap();
        assert_eq!(*streak, 2);
        let remaining = until.saturating_duration_since(Instant::now());
        assert!(remaining >= Duration::from_secs(14));
    }

    #[test]
    fn rate_sensitive_engines_have_tighter_token_buckets() {
        assert_eq!(bucket_params_for("duckduckgo"), (2.0, 1.0));
        assert_eq!(bucket_params_for("duckduckgo_lite"), (2.0, 1.0));
        assert_eq!(bucket_params_for("mojeek"), (2.0, 1.0));
        assert_eq!(bucket_params_for("startpage"), (2.0, 1.0));
        assert_eq!(bucket_params_for("bing"), (8.0, 4.0));
        assert_eq!(bucket_params_for("wikipedia"), (8.0, 4.0));
        assert_eq!(bucket_params_for("wiby"), (8.0, 4.0));
    }

    #[tokio::test]
    async fn coalescer_drop_removes_key_and_allows_retry() {
        let coalescer = SearchCoalescer::new();
        {
            let fut = coalescer.run("rust", 5, || async {
                tokio::time::sleep(Duration::from_secs(60)).await;
                Ok(SearchResult {
                    query: "rust".to_string(),
                    answers: Vec::new(),
                    infoboxes: Vec::new(),
                    hits: Vec::new(),
                    unresponsive_engines: Vec::new(),
                    elapsed_ms: 0,
                })
            });
            tokio::pin!(fut);
            let _ = tokio::time::timeout(Duration::from_millis(20), &mut fut).await;
            // Dropping `fut` here triggers `SearchGuard::drop`.
        }

        let res = coalescer
            .run("rust", 5, || async {
                Ok(SearchResult {
                    query: "rust".to_string(),
                    answers: Vec::new(),
                    infoboxes: Vec::new(),
                    hits: Vec::new(),
                    unresponsive_engines: Vec::new(),
                    elapsed_ms: 0,
                })
            })
            .await;
        assert!(res.is_ok(), "key must not stay poisoned after drop");
    }
}
