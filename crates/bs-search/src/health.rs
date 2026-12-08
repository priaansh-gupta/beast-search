#![forbid(unsafe_code)]
//! Per-engine token bucket rate limiting, circuit breakers, and singleflight query coalescing.

use std::{collections::HashMap, future::Future, sync::Arc, time::Duration};

use bs_core::{BeastError, Result, TokenBucket, traits::SearchResult};
use tokio::{
    sync::{Mutex, watch},
    time::Instant,
};

/// Per-engine rate limiter and 60s CAPTCHA/429 circuit breaker state.
#[derive(Debug)]
pub struct EngineHealth {
    cooldown: Duration,
    buckets: Mutex<HashMap<&'static str, TokenBucket>>,
    breakers: Mutex<HashMap<&'static str, (Instant, String)>>,
}

impl EngineHealth {
    /// Creates an [`EngineHealth`] tracker with `cooldown` circuit-breaker duration.
    #[must_use]
    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown,
            buckets: Mutex::new(HashMap::new()),
            breakers: Mutex::new(HashMap::new()),
        }
    }

    /// Checks whether `engine` is currently in cooldown, returning the failure reason if so.
    pub async fn check_breaker(&self, engine: &'static str) -> Option<String> {
        let now = Instant::now();
        let mut guard = self.breakers.lock().await;
        if let Some((until, reason)) = guard.get(engine) {
            if now < *until {
                return Some(reason.clone());
            }
            guard.remove(engine);
        }
        None
    }

    /// Trips the circuit breaker for `engine` for `self.cooldown`.
    pub async fn trip_breaker(&self, engine: &'static str, reason: impl Into<String>) {
        if self.cooldown.is_zero() {
            return;
        }
        let until = Instant::now() + self.cooldown;
        let mut guard = self.breakers.lock().await;
        guard.insert(engine, (until, reason.into()));
    }

    /// Acquires a token from `engine`'s [`TokenBucket`], waiting at most `deadline`.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Timeout`] if `deadline` elapses before a token is available.
    pub async fn acquire_token(&self, engine: &'static str, deadline: Instant) -> Result<()> {
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(BeastError::Timeout);
            }
            let wait = {
                let mut guard = self.buckets.lock().await;
                let bucket = guard
                    .entry(engine)
                    .or_insert_with(|| TokenBucket::new(8.0, 4.0));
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
    in_flight: Mutex<SearchInFlight>,
}

impl SearchCoalescer {
    /// Creates an empty [`SearchCoalescer`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            in_flight: Mutex::new(HashMap::new()),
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
            let mut guard = self.in_flight.lock().await;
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

        let tx = tx.expect("leader holds sender");
        let mut guard = SearchGuard {
            in_flight: &self.in_flight,
            key: Some(key),
            tx: Some(tx),
        };
        let outcome = Arc::new(work().await);
        guard.complete(Arc::clone(&outcome)).await;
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
    in_flight: &'a Mutex<SearchInFlight>,
    key: Option<(String, usize)>,
    tx: Option<watch::Sender<Option<SharedSearch>>>,
}

impl SearchGuard<'_> {
    async fn complete(&mut self, outcome: SharedSearch) {
        if let Some(key) = self.key.take() {
            let mut guard = self.in_flight.lock().await;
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
            if let Ok(mut guard) = self.in_flight.try_lock() {
                guard.remove(&key);
            }
        }
        if let Some(tx) = self.tx.take() {
            let cancelled = Arc::new(Err(BeastError::SearchFailed(
                "coalesced search request dropped".to_string(),
            )));
            let _ = tx.send(Some(cancelled));
        }
    }
}
