#![forbid(unsafe_code)]
//! Per-host token bucket rate limiting.

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use tokio::{sync::Mutex, time::Instant};

use crate::error::{BeastError, Result};

/// Canonical maximum concurrent requests allowed to any single target host.
pub const MAX_CONCURRENT_PER_HOST: usize = 2;

const MAX_HOST_BUCKETS: usize = 4096;

/// Token bucket rate limiter with fractional refill and burst capacity.
#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_refill: Instant,
}

impl TokenBucket {
    /// Creates a full [`TokenBucket`] with `capacity` burst tokens and `refill_per_sec` rate.
    ///
    /// # Examples
    ///
    /// ```
    /// use bs_core::ratelimit::TokenBucket;
    ///
    /// let mut bucket = TokenBucket::new(2.0, 10.0);
    /// assert!(bucket.try_acquire().is_none());
    /// assert!(bucket.try_acquire().is_none());
    /// assert!(bucket.try_acquire().is_some());
    /// ```
    #[must_use]
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        let cap = capacity.max(1.0);
        let rate = refill_per_sec.max(0.001);
        Self {
            capacity: cap,
            tokens: cap,
            refill_per_sec: rate,
            last_refill: Instant::now(),
        }
    }

    /// Attempts to consume 1 token at `Instant::now()`.
    ///
    /// Returns `None` if a token was acquired, or `Some(wait)` indicating how long
    /// the caller should sleep before retrying.
    pub fn try_acquire(&mut self) -> Option<Duration> {
        self.try_acquire_at(Instant::now())
    }

    /// Attempts to consume 1 token at the given timestamp `now`.
    pub fn try_acquire_at(&mut self, now: Instant) -> Option<Duration> {
        let elapsed = now
            .saturating_duration_since(self.last_refill)
            .as_secs_f64();
        if elapsed > 0.0 {
            self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
            self.last_refill = now;
        }
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            None
        } else {
            let deficit = 1.0 - self.tokens;
            let secs = (deficit / self.refill_per_sec).max(0.001);
            Some(Duration::from_secs_f64(secs))
        }
    }
}

#[derive(Debug, Default)]
struct BucketRegistry {
    map: HashMap<String, TokenBucket>,
    order: VecDeque<String>,
}

impl BucketRegistry {
    fn get_or_insert(
        &mut self,
        key: String,
        capacity: f64,
        refill_per_sec: f64,
    ) -> &mut TokenBucket {
        if !self.map.contains_key(&key) {
            while self.map.len() >= MAX_HOST_BUCKETS {
                if let Some(oldest) = self.order.pop_front() {
                    self.map.remove(&oldest);
                } else {
                    break;
                }
            }
            self.order.push_back(key.clone());
            self.map
                .insert(key.clone(), TokenBucket::new(capacity, refill_per_sec));
        }
        self.map
            .entry(key)
            .or_insert_with(|| TokenBucket::new(capacity, refill_per_sec))
    }
}

/// Per-host rate limiter maintaining an independent [`TokenBucket`] per hostname.
#[derive(Debug)]
pub struct HostRateLimiter {
    capacity: f64,
    refill_per_sec: f64,
    buckets: Mutex<BucketRegistry>,
}

impl Default for HostRateLimiter {
    fn default() -> Self {
        Self::new(10.0, 5.0)
    }
}

impl HostRateLimiter {
    /// Creates a [`HostRateLimiter`] with `capacity` burst and `refill_per_sec` per host.
    #[must_use]
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            capacity: capacity.max(1.0),
            refill_per_sec: refill_per_sec.max(0.001),
            buckets: Mutex::new(BucketRegistry::default()),
        }
    }

    /// Waits until a token is available for `host`.
    pub async fn acquire(&self, host: &str) {
        let key = host.to_ascii_lowercase();
        loop {
            let wait = {
                let mut guard = self.buckets.lock().await;
                let bucket = guard.get_or_insert(key.clone(), self.capacity, self.refill_per_sec);
                bucket.try_acquire()
            };
            match wait {
                None => return,
                Some(dur) => tokio::time::sleep(dur).await,
            }
        }
    }

    /// Waits until a token is available for `host`, aborting with [`BeastError::Timeout`]
    /// if the required wait would exceed `deadline`.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Timeout`] if `deadline` is reached before acquiring a token.
    pub async fn acquire_with_deadline(&self, host: &str, deadline: Instant) -> Result<()> {
        let key = host.to_ascii_lowercase();
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(BeastError::Timeout);
            }
            let wait = {
                let mut guard = self.buckets.lock().await;
                let bucket = guard.get_or_insert(key.clone(), self.capacity, self.refill_per_sec);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn token_bucket_enforces_burst_and_deadline() {
        let limiter = HostRateLimiter::new(2.0, 20.0);
        let deadline = Instant::now() + Duration::from_secs(2);
        limiter
            .acquire_with_deadline("example.com", deadline)
            .await
            .unwrap();
        limiter
            .acquire_with_deadline("example.com", deadline)
            .await
            .unwrap();
        // 3rd acquire waits ~50ms and succeeds well before 2s deadline.
        limiter
            .acquire_with_deadline("example.com", deadline)
            .await
            .unwrap();

        // Tight deadline fails cleanly with Timeout.
        let tight = Instant::now() + Duration::from_millis(5);
        let err = limiter
            .acquire_with_deadline("example.com", tight)
            .await
            .unwrap_err();
        assert!(matches!(err, BeastError::Timeout));
    }
}
