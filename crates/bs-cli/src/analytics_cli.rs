#![forbid(unsafe_code)]
//! `bs analytics record|query|summary|prune` handlers backed by an NDJSON spool.
//!
//! Design invariants:
//! - Read-only operations (`query`, `summary`) and `prune` on a missing spool **never** create
//!   files or parent directories.
//! - Detail payloads are hashed with per-day CSPRNG-salted `HMAC-SHA256` using
//!   [`bs_core::store::generate_daily_salt_hex`] and [`bs_core::store::hash_with_salt_hex`].
//! - Spool records serialize using the canonical [`bs_core::store::AnalyticsEvent`] field names
//!   (`ts_epoch_secs`, `action`, `kind`) so `redb` draining never silently drops CLI events.
//! - Optional `GET`-only Umami stats fetch (`BEAST_UMAMI_URL` / `BEAST_UMAMI_TOKEN`) validates
//!   the target URL with [`bs_core::ssrf::validate_public_http_url`] and **never** logs or
//!   exposes the bearer token.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bs_core::error::{BeastError, Result};
use bs_core::fs_atomic::atomic_write_with_backup;
use bs_core::ssrf::validate_public_http_url;
use bs_core::store::{generate_daily_salt_hex, hash_with_salt_hex};
use bs_core::traits::{FetchRequest, Fetcher, HttpMethod};
use serde::{Deserialize, Serialize};

/// Default NDJSON spool filename (matches `bs_core::store` conventions).
pub const DEFAULT_ANALYTICS_SPOOL_FILENAME: &str = "analytics_spool.ndjson";

/// Default daily CSPRNG salt map filename stored next to the analytics spool (write-only on `record`).
pub const DEFAULT_ANALYTICS_SALTS_FILENAME: &str = "analytics_daily_salts.json";

/// Default retention window for `bs analytics prune` (90 days in seconds).
pub const DEFAULT_PRUNE_MAX_AGE_SECS: u64 = 90 * 24 * 60 * 60;

/// Environment variable specifying an optional Umami base URL (`GET`-only stats).
pub const BEAST_UMAMI_URL_ENV: &str = "BEAST_UMAMI_URL";

/// Environment variable specifying an optional Umami bearer token (never logged).
pub const BEAST_UMAMI_TOKEN_ENV: &str = "BEAST_UMAMI_TOKEN";

/// Supported `bs analytics` subcommand actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AnalyticsAction {
    /// Append a local event to the NDJSON spool.
    Record {
        /// Event name (e.g. `"search"`, `"fetch"`, `"mcp_call"`).
        event: String,
        /// Optional domain or subcommand slug.
        #[serde(default)]
        domain: Option<String>,
        /// Optional sensitive/free-form detail (stored only as daily-salted HMAC-SHA256 hash).
        #[serde(default)]
        detail: Option<String>,
    },
    /// Query recorded spool events (read-only; creates zero files if absent).
    Query {
        /// Optional exact event-name filter.
        #[serde(default)]
        event: Option<String>,
        /// Optional exact domain filter.
        #[serde(default)]
        domain: Option<String>,
        /// Optional minimum Unix epoch timestamp (inclusive).
        #[serde(default)]
        since_epoch_s: Option<u64>,
        /// Maximum number of most-recent matching events to return.
        #[serde(default = "default_query_limit")]
        limit: usize,
    },
    /// Aggregate event counts by name and domain (read-only; creates zero files if absent).
    Summary {
        /// Optional minimum Unix epoch timestamp (inclusive).
        #[serde(default)]
        since_epoch_s: Option<u64>,
    },
    /// Remove spool events older than `older_than_secs` (never creates files if absent).
    Prune {
        /// Retention age in seconds.
        #[serde(default = "default_prune_secs")]
        older_than_secs: u64,
    },
}

const fn default_query_limit() -> usize {
    100
}

const fn default_prune_secs() -> u64 {
    DEFAULT_PRUNE_MAX_AGE_SECS
}

/// Single NDJSON record stored in `analytics_spool.ndjson`.
///
/// Serializes with the canonical [`bs_core::store::AnalyticsEvent`] field names
/// (`ts_epoch_secs`, `action`, `kind`, `outcome`, `duration_ms`, `count`) and accepts legacy
/// aliases (`ts_epoch_s`, `event`, `domain`) when deserializing older spool lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpoolAnalyticsEvent {
    /// Unix epoch timestamp in seconds.
    #[serde(alias = "ts_epoch_s")]
    pub ts_epoch_secs: u64,
    /// UTC calendar day (`YYYY-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_utc: Option<String>,
    /// Event/action name.
    #[serde(alias = "event")]
    pub action: String,
    /// Event kind/category (matches `domain` when recorded from CLI).
    #[serde(default = "default_kind", alias = "domain")]
    pub kind: String,
    /// Optional outcome label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// Optional operation duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Optional event multiplicity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// Daily CSPRNG-salted `HMAC-SHA256` hex hash of the optional detail string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_hash: Option<String>,
}

fn default_kind() -> String {
    "cli".to_string()
}

/// Aggregated summary of local spool events.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    /// Total matching events.
    pub total_events: usize,
    /// Event counts keyed by event name.
    pub by_event: BTreeMap<String, usize>,
    /// Event counts keyed by domain (when present).
    pub by_domain: BTreeMap<String, usize>,
    /// Earliest matching event timestamp.
    pub first_ts_epoch_s: Option<u64>,
    /// Latest matching event timestamp.
    pub last_ts_epoch_s: Option<u64>,
}

/// Result of pruning old entries from the NDJSON spool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsPruneReport {
    /// Number of events retained.
    pub kept: usize,
    /// Number of events removed.
    pub pruned: usize,
    /// Whether the spool file existed prior to pruning.
    pub existed: bool,
}

/// Optional read-only Umami configuration parsed from `BEAST_UMAMI_URL` / `BEAST_UMAMI_TOKEN`.
///
/// Implements a custom [`std::fmt::Debug`] via Rust `1.101` `DebugStruct::field_with` that
/// redacts `token` with zero allocations.
#[derive(Clone, PartialEq, Eq)]
pub struct UmamiConfig {
    /// Validated public `http://` or `https://` base URL.
    pub base_url: String,
    /// Optional bearer token (never logged or included in errors).
    pub token: Option<String>,
}

impl std::fmt::Debug for UmamiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UmamiConfig")
            .field("base_url", &self.base_url)
            .field_with("token", |fmt| match self.token {
                Some(_) => fmt.write_str("Some(\"[REDACTED]\")"),
                None => fmt.write_str("None"),
            })
            .finish()
    }
}

/// Returns the default local analytics spool path (`<config_dir>/analytics_spool.ndjson`).
#[must_use]
pub fn default_analytics_spool_path() -> PathBuf {
    if let Ok(cfg) = crate::config::default_config_path()
        && let Some(parent) = cfg.parent()
    {
        return parent.join(DEFAULT_ANALYTICS_SPOOL_FILENAME);
    }
    PathBuf::from(DEFAULT_ANALYTICS_SPOOL_FILENAME)
}

/// Computes a daily-salted `HMAC-SHA256` hex digest for `value` using a CSPRNG salt hex string.
#[must_use]
pub fn hash_with_daily_salt(salt_hex: &str, value: &str) -> String {
    hash_with_salt_hex(salt_hex, value)
}

fn salts_path_for_spool(spool_path: &Path) -> PathBuf {
    match spool_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => parent.join(DEFAULT_ANALYTICS_SALTS_FILENAME),
        None => PathBuf::from(DEFAULT_ANALYTICS_SALTS_FILENAME),
    }
}

fn get_or_create_daily_salt(spool_path: &Path, day_utc: &str) -> Result<String> {
    let salt_path = salts_path_for_spool(spool_path);
    let mut map: BTreeMap<String, String> = if salt_path.is_file() {
        fs::read_to_string(&salt_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    if let Some(existing) = map.get(day_utc).filter(|s| s.len() == 64) {
        return Ok(existing.clone());
    }
    let fresh = generate_daily_salt_hex()
        .map_err(|e| BeastError::Config(format!("failed to generate CSPRNG daily salt: {e}")))?;
    map.insert(day_utc.to_string(), fresh.clone());
    if let Some(parent) = salt_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let rendered = serde_json::to_string_pretty(&map)
        .map_err(|e| BeastError::Config(format!("failed to serialize daily salts: {e}")))?;
    atomic_write_with_backup(&salt_path, &rendered)?;
    Ok(fresh)
}

/// Formats a Unix epoch timestamp (seconds) as UTC `YYYY-MM-DD` with zero external deps.
#[must_use]
pub fn utc_day_string(epoch_s: u64) -> String {
    // Howard Hinnant's civil_from_days algorithm.
    let days = (epoch_s / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

fn now_epoch_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Appends an analytics event record to `spool_path` using NDJSON framing.
///
/// # Errors
///
/// Returns [`BeastError::Config`] for empty event names or [`BeastError::Io`] on write failure.
pub fn record_event(
    spool_path: &Path,
    event: &str,
    domain: Option<&str>,
    detail: Option<&str>,
) -> Result<SpoolAnalyticsEvent> {
    record_event_at(spool_path, event, domain, detail, now_epoch_s())
}

/// Appends an analytics event record at an explicit Unix epoch timestamp (useful for tests).
///
/// # Errors
///
/// Returns [`BeastError::Config`] for empty event names or [`BeastError::Io`] on write failure.
pub fn record_event_at(
    spool_path: &Path,
    event: &str,
    domain: Option<&str>,
    detail: Option<&str>,
    ts_epoch_s: u64,
) -> Result<SpoolAnalyticsEvent> {
    let event_name = event.trim();
    if event_name.is_empty() {
        return Err(BeastError::Config(
            "analytics event name cannot be empty".to_string(),
        ));
    }
    let day_utc = utc_day_string(ts_epoch_s);
    let detail_hash = match detail.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => {
            let salt = get_or_create_daily_salt(spool_path, &day_utc)?;
            Some(hash_with_daily_salt(&salt, s))
        }
        None => None,
    };
    let kind = domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(default_kind, str::to_string);

    let record = SpoolAnalyticsEvent {
        ts_epoch_secs: ts_epoch_s,
        day_utc: Some(day_utc),
        action: event_name.to_string(),
        kind,
        outcome: detail_hash.as_ref().map(|_| "hashed".to_string()),
        duration_ms: None,
        count: Some(1),
        detail_hash,
    };

    if let Some(parent) = spool_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    let mut line = serde_json::to_string(&record)
        .map_err(|e| BeastError::Config(format!("failed to serialize analytics event: {e}")))?;
    line.push('\n');

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(spool_path)?;
    file.write_all(line.as_bytes())?;
    file.flush()?;

    Ok(record)
}

fn read_all_events_readonly(spool_path: &Path) -> Result<Vec<SpoolAnalyticsEvent>> {
    if !spool_path.is_file() {
        return Ok(Vec::new());
    }
    let file = fs::File::open(spool_path)?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(evt) = serde_json::from_str::<SpoolAnalyticsEvent>(trimmed) {
            out.push(evt);
        }
    }
    Ok(out)
}

/// Queries events from `spool_path` with optional filters.
///
/// Strictly read-only: creates **zero** files or directories when `spool_path` is absent.
///
/// # Errors
///
/// Returns [`BeastError::Io`] on read errors for an existing spool file.
pub fn query_events(
    spool_path: &Path,
    event_filter: Option<&str>,
    domain_filter: Option<&str>,
    since_epoch_s: Option<u64>,
    limit: usize,
) -> Result<Vec<SpoolAnalyticsEvent>> {
    if limit == 0 || !spool_path.is_file() {
        return Ok(Vec::new());
    }
    let ev_f = event_filter.map(str::trim).filter(|s| !s.is_empty());
    let dm_f = domain_filter.map(str::trim).filter(|s| !s.is_empty());
    let mut matched: Vec<SpoolAnalyticsEvent> = read_all_events_readonly(spool_path)?
        .into_iter()
        .filter(|e| ev_f.is_none_or(|f| e.action == f))
        .filter(|e| dm_f.is_none_or(|f| e.kind == f))
        .filter(|e| since_epoch_s.is_none_or(|s| e.ts_epoch_secs >= s))
        .collect();
    if matched.len() > limit {
        let keep_from = matched.len() - limit;
        matched.drain(..keep_from);
    }
    Ok(matched)
}

/// Computes an [`AnalyticsSummary`] over events in `spool_path`.
///
/// Strictly read-only: creates **zero** files or directories when `spool_path` is absent.
///
/// # Errors
///
/// Returns [`BeastError::Io`] on read errors for an existing spool file.
pub fn summarize_events(spool_path: &Path, since_epoch_s: Option<u64>) -> Result<AnalyticsSummary> {
    let mut summary = AnalyticsSummary::default();
    if !spool_path.is_file() {
        return Ok(summary);
    }
    for evt in read_all_events_readonly(spool_path)? {
        if since_epoch_s.is_some_and(|s| evt.ts_epoch_secs < s) {
            continue;
        }
        let weight = usize::try_from(evt.count.unwrap_or(1)).unwrap_or(1);
        summary.total_events += weight;
        *summary.by_event.entry(evt.action).or_insert(0) += weight;
        *summary.by_domain.entry(evt.kind).or_insert(0) += weight;
        summary.first_ts_epoch_s = Some(
            summary
                .first_ts_epoch_s
                .map_or(evt.ts_epoch_secs, |cur| cur.min(evt.ts_epoch_secs)),
        );
        summary.last_ts_epoch_s = Some(
            summary
                .last_ts_epoch_s
                .map_or(evt.ts_epoch_secs, |cur| cur.max(evt.ts_epoch_secs)),
        );
    }
    Ok(summary)
}

/// Prunes events older than `older_than_secs` from `spool_path`.
///
/// Creates **zero** files or directories when `spool_path` does not exist.
///
/// # Errors
///
/// Returns [`BeastError::Io`] on read/write errors.
pub fn prune_events(spool_path: &Path, older_than_secs: u64) -> Result<AnalyticsPruneReport> {
    prune_events_at(spool_path, older_than_secs, now_epoch_s())
}

/// Prunes events older than `older_than_secs` relative to `now_s`.
///
/// # Errors
///
/// Returns [`BeastError::Io`] on read/write errors.
pub fn prune_events_at(
    spool_path: &Path,
    older_than_secs: u64,
    now_s: u64,
) -> Result<AnalyticsPruneReport> {
    if !spool_path.is_file() {
        return Ok(AnalyticsPruneReport {
            kept: 0,
            pruned: 0,
            existed: false,
        });
    }
    let cutoff = now_s.saturating_sub(older_than_secs);
    let all = read_all_events_readonly(spool_path)?;
    let total = all.len();
    let kept_events: Vec<SpoolAnalyticsEvent> = all
        .into_iter()
        .filter(|e| e.ts_epoch_secs >= cutoff)
        .collect();
    let kept = kept_events.len();
    let pruned = total.saturating_sub(kept);

    if pruned > 0 {
        let mut rendered = String::new();
        for evt in &kept_events {
            let line = serde_json::to_string(evt)
                .map_err(|e| BeastError::Config(format!("failed to serialize event: {e}")))?;
            rendered.push_str(&line);
            rendered.push('\n');
        }
        atomic_write_with_backup(spool_path, &rendered)?;
    }

    Ok(AnalyticsPruneReport {
        kept,
        pruned,
        existed: true,
    })
}

/// Parses and SSRF-validates optional `BEAST_UMAMI_URL` / `BEAST_UMAMI_TOKEN` environment vars.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `BEAST_UMAMI_URL` is set but fails
/// [`validate_public_http_url`]. Never includes the token in the error message.
pub fn umami_config_from_env() -> Result<Option<UmamiConfig>> {
    let raw_url = std::env::var(BEAST_UMAMI_URL_ENV).ok();
    let raw_token = std::env::var(BEAST_UMAMI_TOKEN_ENV).ok();
    parse_umami_config(raw_url.as_deref(), raw_token.as_deref())
}

/// Parses and SSRF-validates explicit Umami URL/token values.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `url` is non-empty and fails [`validate_public_http_url`].
pub fn parse_umami_config(url: Option<&str>, token: Option<&str>) -> Result<Option<UmamiConfig>> {
    let Some(raw) = url.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let validated = validate_public_http_url(raw).map_err(|_| {
        BeastError::Config(format!(
            "rejected {BEAST_UMAMI_URL_ENV}: invalid or non-public URL '{}'",
            bs_core::ssrf::redact_url(raw)
        ))
    })?;
    let clean_token = token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(Some(UmamiConfig {
        base_url: validated.as_str().trim_end_matches('/').to_string(),
        token: clean_token,
    }))
}

/// Performs an optional `GET`-only Umami stats request guarded by [`validate_public_http_url`].
///
/// Never logs or includes `cfg.token` in any returned error message.
///
/// # Errors
///
/// Returns [`BeastError::Config`] on SSRF rejection or invalid JSON, or HTTP fetch errors.
pub async fn fetch_umami_stats(
    fetcher: &dyn Fetcher,
    cfg: &UmamiConfig,
    endpoint_path: &str,
) -> Result<serde_json::Value> {
    let rel = endpoint_path.trim().trim_start_matches('/');
    let full_url = if rel.is_empty() {
        cfg.base_url.clone()
    } else {
        format!("{}/{rel}", cfg.base_url.trim_end_matches('/'))
    };
    let validated = validate_public_http_url(&full_url).map_err(|_| {
        BeastError::Config(format!(
            "rejected Umami stats URL: invalid or non-public URL '{}'",
            bs_core::ssrf::redact_url(&full_url)
        ))
    })?;

    let mut req = FetchRequest::get(validated.as_str());
    req.method = HttpMethod::Get;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.negotiate_markdown = false;
    req.timeout_ms = 15_000;
    if let Some(ref token) = cfg.token {
        req.headers
            .push(("Authorization".to_string(), format!("Bearer {token}")));
    }

    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }
    serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::Config(format!("invalid JSON from Umami stats endpoint: {e}")))
}

/// Dispatches an [`AnalyticsAction`] against `spool_path` and returns a JSON payload.
///
/// # Errors
///
/// Propagates underlying storage or serialization errors.
pub fn run_analytics_action(
    spool_path: &Path,
    action: AnalyticsAction,
) -> Result<serde_json::Value> {
    match action {
        AnalyticsAction::Record {
            event,
            domain,
            detail,
        } => {
            let rec = record_event(spool_path, &event, domain.as_deref(), detail.as_deref())?;
            Ok(serde_json::to_value(rec).unwrap_or_default())
        }
        AnalyticsAction::Query {
            event,
            domain,
            since_epoch_s,
            limit,
        } => {
            let events = query_events(
                spool_path,
                event.as_deref(),
                domain.as_deref(),
                since_epoch_s,
                limit,
            )?;
            Ok(serde_json::json!({ "events": events, "count": events.len() }))
        }
        AnalyticsAction::Summary { since_epoch_s } => {
            let summary = summarize_events(spool_path, since_epoch_s)?;
            Ok(serde_json::to_value(summary).unwrap_or_default())
        }
        AnalyticsAction::Prune { older_than_secs } => {
            let report = prune_events(spool_path, older_than_secs)?;
            Ok(serde_json::to_value(report).unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_spool(label: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("bs_analytics_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let spool = dir.join(DEFAULT_ANALYTICS_SPOOL_FILENAME);
        (dir, spool)
    }

    #[test]
    fn readonly_query_summary_and_prune_create_zero_files_when_absent() {
        let (dir, spool) = temp_spool("absent");
        assert!(!dir.exists());

        let events = query_events(&spool, None, None, None, 50).expect("query ok");
        assert!(events.is_empty());
        assert!(!dir.exists(), "query must not create dir or file");

        let summary = summarize_events(&spool, None).expect("summary ok");
        assert_eq!(summary.total_events, 0);
        assert!(!dir.exists(), "summary must not create dir or file");

        let prune = prune_events(&spool, 3600).expect("prune ok");
        assert!(!prune.existed);
        assert_eq!(prune.kept, 0);
        assert_eq!(prune.pruned, 0);
        assert!(!dir.exists(), "prune must not create dir or file");
    }

    #[test]
    fn record_query_summary_and_prune_roundtrip() {
        let (dir, spool) = temp_spool("roundtrip");
        let day1 = 1_735_689_600u64; // 2025-01-01T00:00:00Z
        let day2 = day1 + 86_400; // 2025-01-02T00:00:00Z

        let r1 = record_event_at(&spool, "search", Some("web"), Some("secret query"), day1)
            .expect("record 1");
        let r1_dup = record_event_at(&spool, "search", Some("web"), Some("secret query"), day1)
            .expect("record 1 dup");
        let r2 = record_event_at(&spool, "search", Some("web"), Some("secret query"), day2)
            .expect("record 2");
        let _r3 = record_event_at(&spool, "fetch", Some("docs"), None, day2).expect("record 3");

        // Canonical schema matches bs_core::store::AnalyticsEvent directly.
        let raw_line = serde_json::to_string(&r1).expect("serialize");
        let decoded: bs_core::store::AnalyticsEvent =
            serde_json::from_str(&raw_line).expect("must decode as AnalyticsEvent");
        assert_eq!(decoded.action, "search");
        assert_eq!(decoded.kind, "web");
        assert_eq!(decoded.ts_epoch_secs, day1);

        assert_eq!(r1.day_utc.as_deref(), Some("2025-01-01"));
        assert_eq!(r2.day_utc.as_deref(), Some("2025-01-02"));
        assert_eq!(
            r1.detail_hash, r1_dup.detail_hash,
            "same day and spool reuse the persisted CSPRNG daily salt"
        );
        assert_ne!(
            r1.detail_hash, r2.detail_hash,
            "daily-salted HMAC must rotate per UTC day"
        );

        // Separate spool gets an independent CSPRNG salt (proves zero hardcoded key).
        let (dir_other, spool_other) = temp_spool("roundtrip_other_salt");
        let r_other = record_event_at(
            &spool_other,
            "search",
            Some("web"),
            Some("secret query"),
            day1,
        )
        .expect("record other");
        assert_ne!(r1.detail_hash, r_other.detail_hash);
        let _ = fs::remove_dir_all(&dir_other);

        // Legacy spool format lines remain readable.
        let mut f = OpenOptions::new().append(true).open(&spool).unwrap();
        writeln!(
            f,
            r#"{{"ts_epoch_s":{day2},"day_utc":"2025-01-02","event":"legacy","domain":"cli"}}"#
        )
        .unwrap();

        let web_search =
            query_events(&spool, Some("search"), Some("web"), None, 10).expect("query web search");
        assert_eq!(web_search.len(), 3);
        let legacy_events =
            query_events(&spool, Some("legacy"), Some("cli"), None, 10).expect("query legacy");
        assert_eq!(legacy_events.len(), 1);

        let summary = summarize_events(&spool, None).expect("summary");
        assert_eq!(summary.total_events, 5);
        assert_eq!(summary.by_event.get("search"), Some(&3));
        assert_eq!(summary.by_event.get("fetch"), Some(&1));
        assert_eq!(summary.by_event.get("legacy"), Some(&1));
        assert_eq!(summary.by_domain.get("docs"), Some(&1));

        let prune = prune_events_at(&spool, 3600, day2).expect("prune old");
        assert!(prune.existed);
        assert_eq!(prune.pruned, 2);
        assert_eq!(prune.kept, 3);

        let remaining = query_events(&spool, None, None, None, 10).expect("remaining");
        assert_eq!(remaining.len(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn umami_config_rejects_private_urls_and_redacts_token() {
        for bad in [
            "http://127.0.0.1:3000",
            "http://localhost:3000",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.5/api",
        ] {
            let err = parse_umami_config(Some(bad), Some("super-secret-token"))
                .expect_err("private URL must be rejected");
            let msg = err.to_string();
            assert!(
                !msg.contains("super-secret-token"),
                "error message must never leak Umami token"
            );
        }

        let cfg = parse_umami_config(Some("https://analytics.example.com/"), Some("tok-123"))
            .expect("valid public URL")
            .expect("config present");
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("tok-123"));
        assert!(dbg.contains("Some(\"[REDACTED]\")"));

        let cfg_no_token = parse_umami_config(Some("https://analytics.example.com/"), None)
            .expect("valid public URL without token")
            .expect("config present");
        let dbg_none = format!("{cfg_no_token:?}");
        assert!(dbg_none.contains("token: None"));
        assert!(dbg_none.contains("https://analytics.example.com"));
    }
}
