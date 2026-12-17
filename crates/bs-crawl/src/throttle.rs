//! Per-domain AutoThrottle, `Retry-After` parser, and `TokenBucket` pacing.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bs_core::ratelimit::TokenBucket;
use tokio::{sync::Mutex, time::Instant};

const DEFAULT_MIN_BACKOFF: Duration = Duration::from_millis(250);
const MAX_TRACKED_DOMAINS: usize = 4096;

/// Parses an HTTP `Retry-After` header value (delta-seconds or RFC 9110 HTTP-date).
///
/// # Examples
///
/// ```
/// use std::time::{Duration, SystemTime};
/// use bs_crawl::throttle::parse_retry_after;
///
/// let headers = vec![("Retry-After".to_string(), "3".to_string())];
/// assert_eq!(parse_retry_after(&headers, SystemTime::now()), Some(Duration::from_secs(3)));
/// ```
#[must_use]
pub fn parse_retry_after(headers: &[(String, String)], now: SystemTime) -> Option<Duration> {
    let raw = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .map(|(_, v)| v.trim())
        .filter(|v| !v.is_empty())?;

    if let Ok(secs) = raw.parse::<f64>()
        && secs.is_finite()
    {
        return Some(Duration::from_secs_f64(secs.max(0.0)));
    }

    let target_secs = parse_http_date_unix(raw)?;
    let now_secs = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64();
    let delta = (target_secs as f64 - now_secs).max(0.0);
    Some(Duration::from_secs_f64(delta))
}

fn parse_http_date_unix(raw: &str) -> Option<i64> {
    // Supports IMF-fixdate ("Sun, 06 Nov 1994 08:49:37 GMT"),
    // RFC 850 ("Sunday, 06-Nov-94 08:49:37 GMT"),
    // and asctime ("Sun Nov  6 08:49:37 1994").
    let trimmed = raw.trim();
    if let Some((_, rest)) = trimmed.split_once(',') {
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        if tokens.len() == 3 && tokens[2].eq_ignore_ascii_case("gmt") && tokens[0].contains('-') {
            let dparts: Vec<&str> = tokens[0].split('-').collect();
            if dparts.len() != 3 {
                return None;
            }
            let day: u32 = dparts[0].parse().ok()?;
            let month = parse_month(dparts[1])?;
            let yr2: i64 = dparts[2].parse().ok()?;
            let year = if yr2 >= 70 { 1900 + yr2 } else { 2000 + yr2 };
            return build_unix(year, month, day, tokens[1]);
        }
        if tokens.len() == 5 && tokens[4].eq_ignore_ascii_case("gmt") {
            let day: u32 = tokens[0].parse().ok()?;
            let month = parse_month(tokens[1])?;
            let year: i64 = tokens[2].parse().ok()?;
            return build_unix(year, month, day, tokens[3]);
        }
        return None;
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() == 5 {
        let month = parse_month(tokens[1])?;
        let day: u32 = tokens[2].parse().ok()?;
        let year: i64 = tokens[4].parse().ok()?;
        return build_unix(year, month, day, tokens[3]);
    }
    None
}

fn build_unix(year: i64, month: u32, day: u32, hms: &str) -> Option<i64> {
    let parts: Vec<&str> = hms.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hour: i64 = parts[0].parse().ok()?;
    let min: i64 = parts[1].parse().ok()?;
    let sec: i64 = parts[2].parse().ok()?;
    if !(1..=31).contains(&day) || !(0..=23).contains(&hour) || !(0..=59).contains(&min) || sec > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec)
}

fn parse_month(s: &str) -> Option<u32> {
    match s.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

const fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[derive(Debug)]
struct DomainThrottle {
    delay: Duration,
    next_ready: Instant,
    bucket: TokenBucket,
}

#[derive(Debug, Default)]
struct DomainRegistry {
    map: HashMap<String, DomainThrottle>,
    order: VecDeque<String>,
}

impl DomainRegistry {
    fn get_or_insert_with<F>(&mut self, key: String, init: F) -> &mut DomainThrottle
    where
        F: FnOnce() -> DomainThrottle,
    {
        if !self.map.contains_key(&key) {
            while self.map.len() >= MAX_TRACKED_DOMAINS {
                if let Some(oldest) = self.order.pop_front() {
                    self.map.remove(&oldest);
                } else {
                    break;
                }
            }
            self.order.push_back(key.clone());
            self.map.insert(key.clone(), init());
        }
        self.map.get_mut(&key).expect("domain key just inserted")
    }
}

/// Adaptive per-domain request pacer combining [`TokenBucket`] burst smoothing with
/// latency-driven delay adjustment and exponential backoff on `429`/`503`/bot blocks.
#[derive(Debug)]
pub struct AutoThrottle {
    enabled: bool,
    start_delay: Duration,
    max_delay: Duration,
    baseline_delay: Duration,
    target_concurrency: f64,
    block_backoff: bool,
    domains: Mutex<DomainRegistry>,
}

impl AutoThrottle {
    /// Creates a new [`AutoThrottle`] controller.
    #[must_use]
    pub fn new(
        enabled: bool,
        start_delay: Duration,
        max_delay: Duration,
        baseline_delay: Duration,
        target_concurrency: f64,
        block_backoff: bool,
    ) -> Self {
        let max_d = max_delay.max(start_delay);
        Self {
            enabled,
            start_delay,
            max_delay: max_d,
            baseline_delay,
            target_concurrency: target_concurrency.max(0.01),
            block_backoff,
            domains: Mutex::new(DomainRegistry::default()),
        }
    }

    fn initial_delay(&self, robots_floor: Duration) -> Duration {
        let floor = self.baseline_delay.max(robots_floor);
        if self.enabled {
            floor.max(self.start_delay).min(self.max_delay)
        } else {
            floor.min(self.max_delay)
        }
    }

    /// Waits until `domain` is eligible for the next request, honoring both `robots_floor`
    /// and any learned AutoThrottle / `Retry-After` delay.
    pub async fn acquire(&self, domain: &str, robots_floor: Duration) {
        let key = domain.to_ascii_lowercase();
        let floor = self.baseline_delay.max(robots_floor);

        loop {
            let sleep_for = {
                let mut guard = self.domains.lock().await;
                let now = Instant::now();
                let entry = guard.get_or_insert_with(key.clone(), || {
                    let delay = self.initial_delay(robots_floor);
                    let refill = self.target_concurrency.max(4.0);
                    DomainThrottle {
                        delay,
                        next_ready: now,
                        bucket: TokenBucket::new(refill.max(2.0), refill * 4.0),
                    }
                });
                entry.delay = entry.delay.max(floor).min(self.max_delay);

                if let Some(bucket_wait) = entry.bucket.try_acquire_at(now) {
                    Some(bucket_wait)
                } else if entry.next_ready > now {
                    Some(entry.next_ready - now)
                } else {
                    entry.next_ready = now + entry.delay;
                    None
                }
            };

            match sleep_for {
                None => return,
                Some(dur) => tokio::time::sleep(dur).await,
            }
        }
    }

    /// Records the outcome of a finished request and returns the updated per-domain delay.
    pub async fn record(
        &self,
        domain: &str,
        latency: Duration,
        status: u16,
        blocked: bool,
        retry_after: Option<Duration>,
        robots_floor: Duration,
    ) -> Duration {
        let key = domain.to_ascii_lowercase();
        let floor = self.baseline_delay.max(robots_floor);
        let is_throttle = blocked || status == 429 || status == 503;
        let ok = (200..300).contains(&status) && !is_throttle;

        let mut guard = self.domains.lock().await;
        let now = Instant::now();
        let entry = guard.get_or_insert_with(key, || {
            let delay = self.initial_delay(robots_floor);
            let refill = self.target_concurrency.max(4.0);
            DomainThrottle {
                delay,
                next_ready: now,
                bucket: TokenBucket::new(refill.max(2.0), refill * 4.0),
            }
        });

        let current = entry.delay.max(floor).min(self.max_delay);
        let new_delay = if self.enabled {
            let target_secs = latency.as_secs_f64() / self.target_concurrency;
            let avg_secs = ((current.as_secs_f64() + target_secs) / 2.0).max(target_secs);
            let mut next = Duration::from_secs_f64(avg_secs.max(0.0));

            if !ok {
                if self.block_backoff {
                    let penalty = match retry_after {
                        Some(ra) => ra,
                        None if current.is_zero() => DEFAULT_MIN_BACKOFF,
                        None => current.saturating_mul(2),
                    };
                    next = next.max(penalty);
                }
                next = next.max(current);
            }
            next.max(floor).min(self.max_delay)
        } else if !ok && let Some(ra) = retry_after {
            floor.max(ra).min(self.max_delay)
        } else {
            floor.min(self.max_delay)
        };

        entry.delay = new_delay;
        if !ok {
            let backoff_until = now + retry_after.unwrap_or(new_delay).min(self.max_delay);
            if backoff_until > entry.next_ready {
                entry.next_ready = backoff_until;
            }
        }
        new_delay
    }

    /// Returns the currently learned delay for `domain`, if tracked.
    pub async fn delay_for(&self, domain: &str) -> Option<Duration> {
        self.domains
            .lock()
            .await
            .map
            .get(&domain.to_ascii_lowercase())
            .map(|d| d.delay)
    }

    /// Snapshots all tracked per-domain delays in milliseconds for [`crate::CrawlStats`].
    pub async fn snapshot_delays_ms(&self) -> BTreeMap<String, u64> {
        self.domains
            .lock()
            .await
            .map
            .iter()
            .map(|(k, v)| (k.clone(), v.delay.as_millis() as u64))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn evicts_oldest_domain_when_at_capacity() {
        let throttle = AutoThrottle::new(
            true,
            Duration::from_millis(100),
            Duration::from_secs(5),
            Duration::ZERO,
            2.0,
            true,
        );

        for i in 0..MAX_TRACKED_DOMAINS {
            let domain = format!("d{i}.example.com");
            throttle
                .record(
                    &domain,
                    Duration::from_millis(50),
                    200,
                    false,
                    None,
                    Duration::ZERO,
                )
                .await;
        }
        assert_eq!(throttle.domains.lock().await.map.len(), MAX_TRACKED_DOMAINS);
        assert!(throttle.delay_for("d0.example.com").await.is_some());

        // Inserting one more domain must evict only the oldest ("d0.example.com"), not clear all.
        throttle
            .record(
                "overflow.example.com",
                Duration::from_millis(50),
                200,
                false,
                None,
                Duration::ZERO,
            )
            .await;

        assert_eq!(throttle.domains.lock().await.map.len(), MAX_TRACKED_DOMAINS);
        assert!(throttle.delay_for("d0.example.com").await.is_none());
        assert!(throttle.delay_for("d1.example.com").await.is_some());
        assert!(throttle.delay_for("overflow.example.com").await.is_some());
    }
}
