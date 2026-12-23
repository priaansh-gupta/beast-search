#![forbid(unsafe_code)]
//! Per-engine token bucket rate limiting, circuit breakers, and singleflight query coalescing.

use std::{
    collections::HashMap,
    future::Future,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use bs_core::{BeastError, Result, TokenBucket, traits::SearchResult};
use serde::{Deserialize, Serialize};
use tokio::{
    sync::{Mutex, watch},
    time::Instant,
};

/// Upper bound enforced when honoring server `Retry-After` headers (1 hour).
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(3600);

/// Default schema version for persisted `engine_health.json` state.
const HEALTH_SCHEMA_VERSION: u32 = 1;

/// Maximum age after expiry to retain a persisted failure streak for half-open probing.
const STALE_STREAK_TTL_MS: u64 = 15 * 60 * 1000;

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Serializable circuit-breaker entry persisted across CLI runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedBreakerEntry {
    /// Absolute Unix epoch timestamp (milliseconds) when the cooldown expires.
    pub until_epoch_ms: u64,
    /// Human-readable reason the breaker tripped (e.g., `"HTTP 202"`, `"CAPTCHA"`, `"HTTP 429"`).
    pub reason: String,
    /// Consecutive failure streak counter for progressive backoff.
    pub streak: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedHealthState {
    #[serde(default = "default_schema_version")]
    version: u32,
    #[serde(default)]
    engines: HashMap<String, PersistedBreakerEntry>,
}

const fn default_schema_version() -> u32 {
    HEALTH_SCHEMA_VERSION
}

#[derive(Debug, Clone)]
struct BreakerEntry {
    until: Instant,
    until_epoch_ms: u64,
    reason: String,
    streak: u32,
}

/// Per-engine rate limiter and progressive circuit breaker state.
#[derive(Debug)]
pub struct EngineHealth {
    cooldown: Duration,
    cache_path: Option<PathBuf>,
    buckets: Mutex<HashMap<&'static str, TokenBucket>>,
    breakers: Mutex<HashMap<String, BreakerEntry>>,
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

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis()
        .min(u128::from(u64::MAX)) as u64
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

/// Resolves the OS-appropriate `<cache_dir>/beast-search/engine_health.json` path.
///
/// Falls back to `std::env::temp_dir()` if no standard cache directory environment
/// variable is present.
#[must_use]
pub fn default_health_cache_path() -> PathBuf {
    let xdg_cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    health_cache_path_with(xdg_cache, local_appdata, appdata, home)
}

/// Deterministic helper for resolving `engine_health.json` from explicit directories.
#[must_use]
pub fn health_cache_path_with(
    xdg_cache: Option<PathBuf>,
    local_appdata: Option<PathBuf>,
    appdata: Option<PathBuf>,
    home: Option<PathBuf>,
) -> PathBuf {
    let non_empty = |p: Option<PathBuf>| p.filter(|d| !d.as_os_str().is_empty());
    let base = if cfg!(windows) {
        non_empty(local_appdata)
            .or_else(|| non_empty(appdata))
            .or_else(|| non_empty(xdg_cache))
            .or_else(|| non_empty(home).map(|h| h.join(".cache")))
    } else if cfg!(target_os = "macos") {
        non_empty(xdg_cache).or_else(|| non_empty(home).map(|h| h.join("Library").join("Caches")))
    } else {
        non_empty(xdg_cache).or_else(|| non_empty(home).map(|h| h.join(".cache")))
    };
    base.unwrap_or_else(std::env::temp_dir)
        .join("beast-search")
        .join("engine_health.json")
}

/// Parses an HTTP `Retry-After` header value using the current wall-clock time.
///
/// Supports both integer delay-seconds and RFC 9110 IMF-fixdate HTTP-dates.
/// The returned duration is clamped to `max_cooldown`.
#[must_use]
pub fn parse_retry_after_header(value: &str, max_cooldown: Duration) -> Option<Duration> {
    parse_retry_after(value, now_epoch_secs(), max_cooldown)
}

/// Deterministic parser for an HTTP `Retry-After` header value against `now_epoch_secs`.
///
/// Supports:
/// - Delta-seconds (e.g., `"120"`, `" 45 "`, `"0"`).
/// - RFC 9110 IMF-fixdate (e.g., `"Wed, 21 Oct 2015 07:28:00 GMT"`).
///
/// Returns `None` for empty, negative, or malformed inputs. Past HTTP-dates return
/// `Some(Duration::ZERO)`. Valid durations are clamped to `max_cooldown`.
#[must_use]
pub fn parse_retry_after(
    value: &str,
    now_epoch_secs: u64,
    max_cooldown: Duration,
) -> Option<Duration> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let secs = trimmed.parse::<u64>().ok()?;
        return Some(Duration::from_secs(secs).min(max_cooldown));
    }

    let target_secs = parse_imf_fixdate_epoch_secs(trimmed)?;
    let delta_secs = target_secs.saturating_sub(now_epoch_secs);
    Some(Duration::from_secs(delta_secs).min(max_cooldown))
}

/// Parses an IMF-fixdate string (`"Sun, 06 Nov 1994 08:49:37 GMT"`) into Unix epoch seconds.
fn parse_imf_fixdate_epoch_secs(raw: &str) -> Option<u64> {
    let after_comma = raw.split_once(',').map_or(raw, |(_, rest)| rest).trim();
    let mut parts = after_comma.split_ascii_whitespace();
    let day: u32 = parts.next()?.parse().ok()?;
    let month_str = parts.next()?;
    let year: i64 = parts.next()?.parse().ok()?;
    let time_str = parts.next()?;
    let tz = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }

    let month: u32 = match month_str.to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };

    if !(1970..=9999).contains(&year) || !(1..=31).contains(&day) {
        return None;
    }

    let max_day = days_in_month(year, month);
    if day > max_day {
        return None;
    }

    let mut time_parts = time_str.split(':');
    let hour: u64 = time_parts.next()?.parse().ok()?;
    let minute: u64 = time_parts.next()?.parse().ok()?;
    let second: u64 = time_parts.next()?.parse().ok()?;
    if time_parts.next().is_some() || hour > 23 || minute > 59 || second > 59 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    let total_secs = (days as u64)
        .checked_mul(86_400)?
        .checked_add(hour * 3_600)?
        .checked_add(minute * 60)?
        .checked_add(second)?;
    Some(total_secs)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let d = i64::from(day);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn load_persisted_breakers(path: &Path, now_ms: u64) -> HashMap<String, BreakerEntry> {
    let raw = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return HashMap::new(),
    };
    let parsed: PersistedHealthState = match serde_json::from_str(&raw) {
        Ok(state) => state,
        Err(_) => return HashMap::new(),
    };
    let mono_now = Instant::now();
    let mut out = HashMap::new();
    for (engine, entry) in parsed.engines {
        if entry.until_epoch_ms > now_ms {
            let remaining = Duration::from_millis(entry.until_epoch_ms - now_ms);
            out.insert(
                engine,
                BreakerEntry {
                    until: mono_now + remaining,
                    until_epoch_ms: entry.until_epoch_ms,
                    reason: entry.reason,
                    streak: entry.streak,
                },
            );
        } else if now_ms.saturating_sub(entry.until_epoch_ms) <= STALE_STREAK_TTL_MS {
            // Cooldown expired recently: allow half-open probe while retaining streak.
            out.insert(
                engine,
                BreakerEntry {
                    until: mono_now,
                    until_epoch_ms: entry.until_epoch_ms,
                    reason: entry.reason,
                    streak: entry.streak,
                },
            );
        }
    }
    out
}

fn save_persisted_breakers_atomic(path: &Path, breakers: &HashMap<String, BreakerEntry>) {
    let Some(parent) = path.parent() else {
        return;
    };
    if !parent.as_os_str().is_empty() && std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let now_ms = now_epoch_ms();
    let engines = breakers
        .iter()
        .filter(|(_, entry)| {
            entry.until_epoch_ms > now_ms
                || now_ms.saturating_sub(entry.until_epoch_ms) <= STALE_STREAK_TTL_MS
        })
        .map(|(k, v)| {
            (
                k.clone(),
                PersistedBreakerEntry {
                    until_epoch_ms: v.until_epoch_ms,
                    reason: v.reason.clone(),
                    streak: v.streak,
                },
            )
        })
        .collect();
    let payload = PersistedHealthState {
        version: HEALTH_SCHEMA_VERSION,
        engines,
    };
    let json = match serde_json::to_vec_pretty(&payload) {
        Ok(bytes) => bytes,
        Err(_) => return,
    };

    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("engine_health.json");
    let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    if std::fs::write(&tmp_path, &json).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return;
    }
    if std::fs::rename(&tmp_path, path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
}

impl EngineHealth {
    /// Creates an in-memory [`EngineHealth`] tracker with maximum `cooldown` duration.
    ///
    /// Disk persistence is disabled so offline unit tests stay fast and isolated.
    #[must_use]
    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown,
            cache_path: None,
            buckets: Mutex::new(HashMap::new()),
            breakers: Mutex::new(HashMap::new()),
        }
    }

    /// Creates an [`EngineHealth`] tracker that loads and atomically persists cooldown
    /// state at `cache_path`. Unreadable or corrupt files safely fall back to empty state.
    #[must_use]
    pub fn with_persistence(cooldown: Duration, cache_path: PathBuf) -> Self {
        let loaded = load_persisted_breakers(&cache_path, now_epoch_ms());
        Self {
            cooldown,
            cache_path: Some(cache_path),
            buckets: Mutex::new(HashMap::new()),
            breakers: Mutex::new(loaded),
        }
    }

    /// Creates an [`EngineHealth`] tracker using [`default_health_cache_path`].
    #[must_use]
    pub fn with_default_persistence(cooldown: Duration) -> Self {
        Self::with_persistence(cooldown, default_health_cache_path())
    }

    /// Returns the configured persistence path, if disk persistence is enabled.
    #[must_use]
    pub fn cache_path(&self) -> Option<&Path> {
        self.cache_path.as_deref()
    }

    /// Checks whether `engine` is currently in cooldown, returning the failure reason if so.
    ///
    /// When the cooldown expires, returns `None` to allow a half-open probe while
    /// retaining the consecutive failure streak until [`Self::record_success`] is called.
    pub async fn check_breaker(&self, engine: &str) -> Option<String> {
        let now = Instant::now();
        let guard = self.breakers.lock().await;
        if let Some(entry) = guard.get(engine)
            && now < entry.until
        {
            return Some(entry.reason.clone());
        }
        None
    }

    /// Returns a serializable snapshot of all currently tracked breaker entries.
    pub async fn snapshot(&self) -> HashMap<String, PersistedBreakerEntry> {
        let guard = self.breakers.lock().await;
        guard
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    PersistedBreakerEntry {
                        until_epoch_ms: v.until_epoch_ms,
                        reason: v.reason.clone(),
                        streak: v.streak,
                    },
                )
            })
            .collect()
    }

    /// Trips the circuit breaker for `engine` using progressive backoff (`5s -> 15s -> 60s`)
    /// on transient blocks (`HTTP 202`, `503`), and full `self.cooldown` immediately on
    /// hard blocks (`CAPTCHA`, `anubis`, `HTTP 429`).
    pub async fn trip_breaker(&self, engine: &'static str, reason: impl Into<String>) {
        self.trip_breaker_with_retry_after(engine, reason, None)
            .await;
    }

    /// Trips the circuit breaker for `engine`, honoring a valid `Retry-After` HTTP header
    /// (bounded by [`MAX_RETRY_AFTER`]) when present.
    pub async fn trip_breaker_with_retry_after(
        &self,
        engine: impl Into<String>,
        reason: impl Into<String>,
        retry_after: Option<&str>,
    ) {
        if self.cooldown.is_zero() {
            return;
        }
        let engine = engine.into();
        let reason = reason.into();
        let hard = is_hard_block_reason(&reason);
        let max_cap = self.cooldown.max(MAX_RETRY_AFTER);
        let parsed_retry_after = retry_after.and_then(|val| parse_retry_after_header(val, max_cap));

        let snapshot = {
            let mut guard = self.breakers.lock().await;
            let prev_streak = guard.get(&engine).map_or(0, |e| e.streak);
            let next_streak = prev_streak.saturating_add(1);
            let base_backoff = if hard {
                self.cooldown
            } else {
                let idx =
                    (next_streak.saturating_sub(1) as usize).min(TRANSIENT_BACKOFF_SECS.len() - 1);
                Duration::from_secs(TRANSIENT_BACKOFF_SECS[idx]).min(self.cooldown)
            };
            let backoff = match parsed_retry_after {
                Some(ra) if ra > base_backoff => ra,
                Some(ra) if !ra.is_zero() && !hard => ra,
                _ => base_backoff,
            };
            let until = Instant::now() + backoff;
            let until_epoch_ms =
                now_epoch_ms().saturating_add(backoff.as_millis().min(u128::from(u64::MAX)) as u64);
            guard.insert(
                engine,
                BreakerEntry {
                    until,
                    until_epoch_ms,
                    reason,
                    streak: next_streak,
                },
            );
            self.cache_path.is_some().then(|| guard.clone())
        };

        if let (Some(path), Some(state)) = (&self.cache_path, snapshot) {
            save_persisted_breakers_atomic(path, &state);
        }
    }

    /// Resets the circuit-breaker failure streak for `engine` after a non-empty HTTP 200.
    pub async fn record_success(&self, engine: &str) {
        let snapshot = {
            let mut guard = self.breakers.lock().await;
            let removed = guard.remove(engine).is_some();
            (removed && self.cache_path.is_some()).then(|| guard.clone())
        };
        if let (Some(path), Some(state)) = (&self.cache_path, snapshot) {
            save_persisted_breakers_atomic(path, &state);
        }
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
            let entry = guard.get("duckduckgo").unwrap();
            assert_eq!(entry.reason, "HTTP 202");
            assert_eq!(entry.streak, 1);
            let remaining = entry.until.saturating_duration_since(Instant::now());
            assert!(remaining <= Duration::from_secs(5));
            assert!(remaining >= Duration::from_secs(4));
        }

        // Second consecutive failure escalates to 15s.
        health.trip_breaker("duckduckgo", "HTTP 202").await;
        {
            let guard = health.breakers.lock().await;
            let entry = guard.get("duckduckgo").unwrap();
            assert_eq!(entry.streak, 2);
            let remaining = entry.until.saturating_duration_since(Instant::now());
            assert!(remaining <= Duration::from_secs(15));
            assert!(remaining >= Duration::from_secs(14));
        }

        // Third consecutive failure escalates to 60s.
        health.trip_breaker("duckduckgo", "HTTP 503").await;
        {
            let guard = health.breakers.lock().await;
            let entry = guard.get("duckduckgo").unwrap();
            assert_eq!(entry.streak, 3);
            let remaining = entry.until.saturating_duration_since(Instant::now());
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
            let entry = guard.get(engine).unwrap();
            assert_eq!(entry.reason, reason);
            assert_eq!(entry.streak, 1);
            let remaining = entry.until.saturating_duration_since(Instant::now());
            assert!(remaining >= Duration::from_secs(59));
        }
    }

    #[tokio::test]
    async fn expired_breaker_allows_half_open_probe_but_keeps_streak() {
        let health = EngineHealth::new(Duration::from_secs(60));
        {
            let mut guard = health.breakers.lock().await;
            guard.insert(
                "duckduckgo".to_string(),
                BreakerEntry {
                    until: Instant::now() - Duration::from_secs(1),
                    until_epoch_ms: now_epoch_ms().saturating_sub(1_000),
                    reason: "HTTP 202".to_string(),
                    streak: 1,
                },
            );
        }

        // Cooldown expired -> half-open probe allowed.
        assert!(health.check_breaker("duckduckgo").await.is_none());

        // If probe fails again, streak increments 1 -> 2 (15s), not back to 1 (5s).
        health.trip_breaker("duckduckgo", "HTTP 202").await;
        let guard = health.breakers.lock().await;
        let entry = guard.get("duckduckgo").unwrap();
        assert_eq!(entry.streak, 2);
        let remaining = entry.until.saturating_duration_since(Instant::now());
        assert!(remaining >= Duration::from_secs(14));
    }

    #[tokio::test]
    async fn persisted_breakers_round_trip_and_clear_on_success() {
        let unique = format!(
            "bs-health-test-{}-{}",
            std::process::id(),
            TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir().join(unique);
        let path = dir.join("engine_health.json");

        {
            let h1 = EngineHealth::with_persistence(Duration::from_secs(120), path.clone());
            h1.trip_breaker("mojeek", "CAPTCHA").await;
            h1.trip_breaker_with_retry_after("wikipedia", "HTTP 429", Some("180"))
                .await;
            assert!(path.exists(), "atomic cache file must exist on disk");
        }

        {
            let h2 = EngineHealth::with_persistence(Duration::from_secs(120), path.clone());
            assert_eq!(h2.check_breaker("mojeek").await.as_deref(), Some("CAPTCHA"));
            assert_eq!(
                h2.check_breaker("wikipedia").await.as_deref(),
                Some("HTTP 429")
            );
            let snap = h2.snapshot().await;
            assert_eq!(snap["mojeek"].streak, 1);
            assert_eq!(snap["wikipedia"].streak, 1);
            assert!(snap["wikipedia"].until_epoch_ms > snap["mojeek"].until_epoch_ms);

            h2.record_success("mojeek").await;
        }

        {
            let h3 = EngineHealth::with_persistence(Duration::from_secs(120), path.clone());
            assert!(h3.check_breaker("mojeek").await.is_none());
            assert_eq!(
                h3.check_breaker("wikipedia").await.as_deref(),
                Some("HTTP 429")
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn corrupt_json_cache_falls_back_safely() {
        let unique = format!(
            "bs-health-corrupt-{}-{}",
            std::process::id(),
            TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("engine_health.json");
        std::fs::write(&path, b"{not valid json!!!").unwrap();

        let h = EngineHealth::with_persistence(Duration::from_secs(60), path.clone());
        assert!(h.check_breaker("duckduckgo").await.is_none());
        h.trip_breaker("duckduckgo", "HTTP 202").await;
        assert_eq!(
            h.check_breaker("duckduckgo").await.as_deref(),
            Some("HTTP 202")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_retry_after_handles_seconds_http_date_and_bounds() {
        let max = Duration::from_secs(300);
        assert_eq!(
            parse_retry_after("45", 1_000, max),
            Some(Duration::from_secs(45))
        );
        assert_eq!(
            parse_retry_after(" 0 ", 1_000, max),
            Some(Duration::from_secs(0))
        );
        assert_eq!(parse_retry_after("99999", 1_000, max), Some(max));
        assert_eq!(parse_retry_after("-5", 1_000, max), None);
        assert_eq!(parse_retry_after("", 1_000, max), None);
        assert_eq!(parse_retry_after("soon", 1_000, max), None);

        // RFC 9110 example: Wed, 21 Oct 2015 07:28:00 GMT == epoch 1_445_412_480.
        let base = 1_445_412_480;
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", base - 120, max),
            Some(Duration::from_secs(120))
        );
        // Past date clamps to zero.
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", base + 60, max),
            Some(Duration::ZERO)
        );
        // Far future clamps to max_cooldown.
        assert_eq!(
            parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", base - 10_000, max),
            Some(max)
        );
        // Invalid calendar date rejected.
        assert_eq!(
            parse_retry_after("Sun, 31 Feb 2026 00:00:00 GMT", base, max),
            None
        );
    }

    #[tokio::test]
    async fn retry_after_header_overrides_default_backoff_within_cap() {
        let health = EngineHealth::new(Duration::from_secs(60));
        health
            .trip_breaker_with_retry_after("wikipedia", "HTTP 429", Some("120"))
            .await;
        let guard = health.breakers.lock().await;
        let entry = guard.get("wikipedia").unwrap();
        let remaining = entry.until.saturating_duration_since(Instant::now());
        assert!(remaining >= Duration::from_secs(118));
        assert!(remaining <= Duration::from_secs(120));
    }

    #[test]
    fn health_cache_path_uses_expected_suffix() {
        let path = health_cache_path_with(
            Some(PathBuf::from("/xdg")),
            Some(PathBuf::from("/local")),
            Some(PathBuf::from("/appdata")),
            Some(PathBuf::from("/home")),
        );
        assert!(path.ends_with(Path::new("beast-search").join("engine_health.json")));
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
