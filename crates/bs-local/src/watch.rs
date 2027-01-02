//! Live filesystem watcher powered by `notify`, plus atomic JSON-backed
//! price ATL (all-time low), restock flip, and page-diff snapshot tracking.

use crate::error::{LocalError, Result};
use crate::security::{SecurityPolicy, is_sensitive_path};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

const WATCH_STATE_SCHEMA_VERSION: u32 = 1;
const MAX_PRICE_HISTORY: usize = 128;
const MAX_EXCERPT_CHARS: usize = 240;
const MAX_TEMP_CREATE_ATTEMPTS: u32 = 16;
const MAX_RENAME_RETRIES: u32 = 8;

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);

fn next_watch_temp_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("watch-state");
    let pid = std::process::id();
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    target.with_file_name(format!("{name}.{pid}.{seq}.tmp"))
}

fn is_transient_rename_error(err: &std::io::Error) -> bool {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        return true;
    }
    #[cfg(windows)]
    {
        // ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33)
        matches!(err.raw_os_error(), Some(5 | 32 | 33))
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn rename_with_retry(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mut attempt = 0u32;
    loop {
        match std::fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(err) if is_transient_rename_error(&err) && attempt < MAX_RENAME_RETRIES => {
                attempt += 1;
                let delay_ms = (1u64 << attempt.min(5)) * 2;
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            }
            Err(err) => return Err(err),
        }
    }
}

/// Stock availability state for tracked product watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StockStatus {
    /// Item is currently available to purchase.
    InStock,
    /// Item is currently unavailable / sold out.
    OutOfStock,
    /// Availability could not be determined.
    #[default]
    Unknown,
}

/// One observed price and stock snapshot for a watched item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceSnapshot {
    /// Price in integer minor units (e.g. cents).
    pub price_cents: u64,
    /// ISO-4217 currency code (e.g. `"USD"`).
    pub currency: String,
    /// Stock availability observed with this price.
    pub stock: StockStatus,
    /// Observation timestamp (Unix seconds).
    pub observed_at_unix: u64,
    /// Optional source URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Snapshot metadata recorded for page-diff monitoring.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageSnapshot {
    /// Logical key or URL being monitored.
    pub url_or_key: String,
    /// Hex-encoded SHA-256 hash of normalized page content.
    pub content_sha256: String,
    /// Short leading text excerpt for human-readable diff alerts.
    pub excerpt: String,
    /// Observation timestamp (Unix seconds).
    pub observed_at_unix: u64,
}

/// Alert classification emitted by [`WatchStateStore`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WatchAlertKind {
    /// New all-time low price observed (including first baseline price).
    AllTimeLow {
        /// Prior ATL price in cents, if one existed.
        previous_atl_cents: Option<u64>,
        /// New ATL price in cents.
        new_atl_cents: u64,
        /// Currency code.
        currency: String,
    },
    /// Availability flipped from `OutOfStock` to `InStock`.
    RestockFlip {
        /// Previous availability state.
        previous_status: StockStatus,
        /// Current availability state.
        new_status: StockStatus,
    },
    /// Monitored page content hash changed since previous snapshot.
    PageDiff {
        /// Previous SHA-256 hash.
        previous_sha256: String,
        /// New SHA-256 hash.
        new_sha256: String,
        /// Previous short text excerpt.
        previous_excerpt: String,
        /// New short text excerpt.
        new_excerpt: String,
    },
}

/// Alert record produced when a watch rule triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchAlert {
    /// Tracked item key or URL.
    pub key: String,
    /// Specific alert payload.
    pub kind: WatchAlertKind,
    /// Observation timestamp (Unix seconds).
    pub observed_at_unix: u64,
    /// Pre-formatted single-line summary message.
    pub message: String,
}

/// Persistent tracking state for a single key inside [`WatchState`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedItemState {
    /// Logical item key or URL.
    pub key: String,
    /// Currency code of the tracked item.
    pub currency: String,
    /// Lowest price ever observed in minor units.
    pub atl_price_cents: Option<u64>,
    /// Most recent price observed in minor units.
    pub last_price_cents: Option<u64>,
    /// Most recent stock status observed.
    pub last_stock: StockStatus,
    /// Most recent page-diff SHA-256 hash.
    pub last_page_sha256: Option<String>,
    /// Most recent page-diff excerpt.
    pub last_page_excerpt: Option<String>,
    /// Most recent selector-extracted normalized text used for ordered diff reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_page_extracted: Option<String>,
    /// Most recent observation timestamp (Unix seconds).
    pub last_observed_at_unix: u64,
    /// Bounded recent price/stock history.
    #[serde(default)]
    pub history: Vec<PriceSnapshot>,
}

/// Serializable state file managed atomically by [`WatchStateStore`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchState {
    /// State schema version.
    pub schema_version: u32,
    /// Tracked items keyed by stable identifier or URL.
    pub items: BTreeMap<String, TrackedItemState>,
}

impl Default for WatchState {
    fn default() -> Self {
        Self {
            schema_version: WATCH_STATE_SCHEMA_VERSION,
            items: BTreeMap::new(),
        }
    }
}

/// Crash-safe atomic JSON state store for ATL price tracking, restock flips,
/// and page-diff snapshot records.
///
/// Uses only existing `bs-local` dependencies (`serde_json`, `sha2`, `std::fs`)
/// with temp-file write + rename for atomic persistence.
#[derive(Debug, Clone)]
pub struct WatchStateStore {
    path: PathBuf,
}

impl WatchStateStore {
    /// Creates a store backed by the JSON file at `path`.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns the backing state file path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads state from disk, returning an empty [`WatchState`] if the file does not exist.
    pub fn load(&self) -> Result<WatchState> {
        if !self.path.exists() {
            return Ok(WatchState::default());
        }
        const MAX_WATCH_STATE_BYTES: u64 = 16 * 1024 * 1024;
        let len = std::fs::metadata(&self.path)?.len();
        if len > MAX_WATCH_STATE_BYTES {
            return Err(LocalError::WatchError(format!(
                "watch state file exceeds maximum size ({len} > {MAX_WATCH_STATE_BYTES} bytes)"
            )));
        }
        let bytes = std::fs::read(&self.path)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| LocalError::WatchError(format!("failed to parse watch state: {e}")))
    }

    /// Atomically persists `state` by writing a unique sibling temp file and renaming it into place.
    pub fn save(&self, state: &WatchState) -> Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let encoded = serde_json::to_vec_pretty(state)
            .map_err(|e| LocalError::WatchError(format!("failed to serialize watch state: {e}")))?;

        let mut tmp_path = next_watch_temp_path(&self.path);
        let mut attempts = 0u32;
        let mut file = loop {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)
            {
                Ok(f) => break f,
                Err(err)
                    if err.kind() == std::io::ErrorKind::AlreadyExists
                        && attempts < MAX_TEMP_CREATE_ATTEMPTS =>
                {
                    attempts += 1;
                    tmp_path = next_watch_temp_path(&self.path);
                }
                Err(err) => return Err(err.into()),
            }
        };

        if let Err(err) = file.write_all(&encoded) {
            drop(file);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        if let Err(err) = file.flush().and_then(|()| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        drop(file);

        if let Err(err) = rename_with_retry(&tmp_path, &self.path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        Ok(())
    }

    /// Records a [`PriceSnapshot`] for `key`, persists atomically, and returns any
    /// triggered [`WatchAlert`]s (ATL price drop and/or `OutOfStock -> InStock` flip).
    pub fn record_price_and_stock(
        &self,
        key: &str,
        snapshot: PriceSnapshot,
    ) -> Result<Vec<WatchAlert>> {
        let mut state = self.load()?;
        let entry = state
            .items
            .entry(key.to_string())
            .or_insert_with(|| TrackedItemState {
                key: key.to_string(),
                currency: snapshot.currency.clone(),
                atl_price_cents: None,
                last_price_cents: None,
                last_stock: StockStatus::Unknown,
                last_page_sha256: None,
                last_page_excerpt: None,
                last_page_extracted: None,
                last_observed_at_unix: snapshot.observed_at_unix,
                history: Vec::new(),
            });

        let mut alerts = Vec::new();

        // Check ATL price drop (or initial baseline price).
        let is_new_atl = match entry.atl_price_cents {
            None => true,
            Some(prev_atl) => snapshot.price_cents < prev_atl,
        };
        if is_new_atl {
            let previous_atl_cents = entry.atl_price_cents;
            entry.atl_price_cents = Some(snapshot.price_cents);
            let kind = WatchAlertKind::AllTimeLow {
                previous_atl_cents,
                new_atl_cents: snapshot.price_cents,
                currency: snapshot.currency.clone(),
            };
            let mut alert = WatchAlert {
                key: key.to_string(),
                kind,
                observed_at_unix: snapshot.observed_at_unix,
                message: String::new(),
            };
            alert.message = format_watch_alert(&alert);
            alerts.push(alert);
        }

        // Check OutOfStock -> InStock restock flip.
        if entry.last_stock == StockStatus::OutOfStock && snapshot.stock == StockStatus::InStock {
            let kind = WatchAlertKind::RestockFlip {
                previous_status: entry.last_stock,
                new_status: snapshot.stock,
            };
            let mut alert = WatchAlert {
                key: key.to_string(),
                kind,
                observed_at_unix: snapshot.observed_at_unix,
                message: String::new(),
            };
            alert.message = format_watch_alert(&alert);
            alerts.push(alert);
        }

        entry.currency = snapshot.currency.clone();
        entry.last_price_cents = Some(snapshot.price_cents);
        entry.last_stock = snapshot.stock;
        entry.last_observed_at_unix = snapshot.observed_at_unix;
        entry.history.push(snapshot);
        if entry.history.len() > MAX_PRICE_HISTORY {
            let drain = entry.history.len() - MAX_PRICE_HISTORY;
            entry.history.drain(..drain);
        }

        self.save(&state)?;
        Ok(alerts)
    }

    /// Records a page content snapshot, persists atomically, and emits a
    /// [`WatchAlertKind::PageDiff`] alert if the SHA-256 hash changed from the previous run.
    pub fn record_page_snapshot(
        &self,
        url_or_key: &str,
        body: &str,
        observed_at_unix: u64,
    ) -> Result<Option<WatchAlert>> {
        let new_sha256 = sha256_hex_str(body);
        let new_excerpt = truncate_excerpt(body, MAX_EXCERPT_CHARS);

        let mut state = self.load()?;
        let entry = state
            .items
            .entry(url_or_key.to_string())
            .or_insert_with(|| TrackedItemState {
                key: url_or_key.to_string(),
                currency: String::new(),
                atl_price_cents: None,
                last_price_cents: None,
                last_stock: StockStatus::Unknown,
                last_page_sha256: None,
                last_page_excerpt: None,
                last_page_extracted: None,
                last_observed_at_unix: observed_at_unix,
                history: Vec::new(),
            });

        let alert = match (&entry.last_page_sha256, &entry.last_page_excerpt) {
            (Some(prev_hash), prev_excerpt) if prev_hash != &new_sha256 => {
                let kind = WatchAlertKind::PageDiff {
                    previous_sha256: prev_hash.clone(),
                    new_sha256: new_sha256.clone(),
                    previous_excerpt: prev_excerpt.clone().unwrap_or_default(),
                    new_excerpt: new_excerpt.clone(),
                };
                let mut alert = WatchAlert {
                    key: url_or_key.to_string(),
                    kind,
                    observed_at_unix,
                    message: String::new(),
                };
                alert.message = format_watch_alert(&alert);
                Some(alert)
            }
            _ => None,
        };

        entry.last_page_sha256 = Some(new_sha256);
        entry.last_page_excerpt = Some(new_excerpt);
        entry.last_observed_at_unix = observed_at_unix;
        self.save(&state)?;
        Ok(alert)
    }

    /// Evaluates `selector` against `body`, persists the extracted fingerprint and
    /// text atomically, and returns both any triggered [`WatchAlert`] and an ordered
    /// [`SelectorDiffReport`] comparing the previous and current extracted values.
    ///
    /// Keeps [`Self::record_page_snapshot`] backwards-compatible for existing callers.
    pub fn record_page_snapshot_with_selector(
        &self,
        url_or_key: &str,
        body: &str,
        selector: &WatchSelector,
        observed_at_unix: u64,
    ) -> Result<(Option<WatchAlert>, SelectorDiffReport)> {
        let filtered = evaluate_watch_selector(selector, body);
        let joined = filtered.extracted.join("\n");
        let new_sha256 = filtered.fingerprint_sha256.clone();
        let new_excerpt = truncate_excerpt(&joined, MAX_EXCERPT_CHARS);

        let mut state = self.load()?;
        let entry = state
            .items
            .entry(url_or_key.to_string())
            .or_insert_with(|| TrackedItemState {
                key: url_or_key.to_string(),
                currency: String::new(),
                atl_price_cents: None,
                last_price_cents: None,
                last_stock: StockStatus::Unknown,
                last_page_sha256: None,
                last_page_excerpt: None,
                last_page_extracted: None,
                last_observed_at_unix: observed_at_unix,
                history: Vec::new(),
            });

        let previous_text = entry.last_page_extracted.as_deref();
        let report = build_selector_diff_report(
            selector,
            previous_text,
            &filtered.extracted,
            filtered.matched,
        );

        let alert = match (&entry.last_page_sha256, &entry.last_page_excerpt) {
            (Some(prev_hash), prev_excerpt) if prev_hash != &new_sha256 => {
                let kind = WatchAlertKind::PageDiff {
                    previous_sha256: prev_hash.clone(),
                    new_sha256: new_sha256.clone(),
                    previous_excerpt: prev_excerpt.clone().unwrap_or_default(),
                    new_excerpt: new_excerpt.clone(),
                };
                let mut alert = WatchAlert {
                    key: url_or_key.to_string(),
                    kind,
                    observed_at_unix,
                    message: String::new(),
                };
                alert.message = format_watch_alert(&alert);
                Some(alert)
            }
            _ => None,
        };

        entry.last_page_sha256 = Some(new_sha256);
        entry.last_page_excerpt = Some(new_excerpt);
        entry.last_page_extracted = (!joined.is_empty()).then_some(joined);
        entry.last_observed_at_unix = observed_at_unix;
        self.save(&state)?;
        Ok((alert, report))
    }
}

/// Formats a [`WatchAlert`] into a concise single-line local notification string.
#[must_use]
pub fn format_watch_alert(alert: &WatchAlert) -> String {
    match &alert.kind {
        WatchAlertKind::AllTimeLow {
            previous_atl_cents,
            new_atl_cents,
            currency,
        } => {
            let new_str = format_minor_units(*new_atl_cents, currency);
            match previous_atl_cents {
                Some(prev) => format!(
                    "[ATL] {} dropped to {} (prev ATL {})",
                    alert.key,
                    new_str,
                    format_minor_units(*prev, currency)
                ),
                None => format!("[ATL] {} baseline recorded at {}", alert.key, new_str),
            }
        }
        WatchAlertKind::RestockFlip {
            previous_status,
            new_status,
        } => format!(
            "[RESTOCK] {} flipped {:?} -> {:?}",
            alert.key, previous_status, new_status
        ),
        WatchAlertKind::PageDiff {
            previous_sha256,
            new_sha256,
            ..
        } => format!(
            "[DIFF] {} changed ({} -> {})",
            alert.key,
            &previous_sha256[..previous_sha256.len().min(8)],
            &new_sha256[..new_sha256.len().min(8)]
        ),
    }
}

/// Selector strategy for field-level page/JSON diff watching (for field-level diff watching).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchSelectorKind {
    /// Lightweight JSONPath expression (e.g. `$.price`, `$.items[*].title`, `$.offers[0].amount`).
    JsonPath,
    /// Lightweight CSS selector (e.g. `.price`, `#stock-status`, `span.price`).
    Css,
    /// Lightweight built-in preset extractor (`headings`, `links`, `prices`, `text`).
    Preset,
    /// Watch the full normalized body text without field filtering.
    #[default]
    FullText,
}

/// Field-level watch expression defining which slice of a document is fingerprinted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchSelector {
    /// Selector engine kind.
    pub kind: WatchSelectorKind,
    /// Expression string interpreted according to `kind`.
    pub expression: String,
}

impl WatchSelector {
    /// Creates a JSONPath watch selector.
    #[must_use]
    pub fn json_path(expression: impl Into<String>) -> Self {
        Self {
            kind: WatchSelectorKind::JsonPath,
            expression: expression.into(),
        }
    }

    /// Creates a CSS watch selector.
    #[must_use]
    pub fn css(expression: impl Into<String>) -> Self {
        Self {
            kind: WatchSelectorKind::Css,
            expression: expression.into(),
        }
    }

    /// Creates a lightweight preset watch selector (`headings`, `links`, `prices`, `text`).
    #[must_use]
    pub fn preset(name: impl Into<String>) -> Self {
        Self {
            kind: WatchSelectorKind::Preset,
            expression: name.into(),
        }
    }

    /// Creates a full-text watch selector.
    #[must_use]
    pub fn full_text() -> Self {
        Self {
            kind: WatchSelectorKind::FullText,
            expression: String::new(),
        }
    }
}

/// Ordered entry inside a [`SelectorDiffReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectorDiffEntry {
    /// 0-based position in the extracted sequence.
    pub index: usize,
    /// Change classification: `"added"`, `"removed"`, `"changed"`, or `"unchanged"`.
    pub change: String,
    /// Previous value at this position, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// New value at this position, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// Structured ordered diff report comparing two selector-filtered snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectorDiffReport {
    /// Selector used to extract both snapshots.
    pub selector: WatchSelector,
    /// Overall transition status (`"new"`, `"same"`, `"changed"`, `"removed"`).
    pub status: String,
    /// Whether the selector matched at least one item in the current body.
    pub matched: bool,
    /// Number of added lines/items.
    pub added_lines: usize,
    /// Number of removed lines/items.
    pub removed_lines: usize,
    /// Number of unchanged lines/items.
    pub unchanged_lines: usize,
    /// Ordered per-entry diff items.
    pub entries: Vec<SelectorDiffEntry>,
    /// Compact unified-diff summary string.
    pub summary: String,
}

/// Builds a deterministic ordered [`SelectorDiffReport`] comparing `previous`
/// extracted text (newline-delimited) against `next_extracted`.
#[must_use]
pub fn build_selector_diff_report(
    selector: &WatchSelector,
    previous: Option<&str>,
    next_extracted: &[String],
    matched: bool,
) -> SelectorDiffReport {
    let prev_lines: Vec<&str> = match previous {
        Some(p) if !p.is_empty() => p.lines().collect(),
        _ => Vec::new(),
    };
    let next_lines: Vec<&str> = next_extracted.iter().map(String::as_str).collect();

    let (status, entries, added, removed, unchanged, summary) =
        match (previous.is_some(), next_lines.is_empty()) {
            (false, true) => ("same".to_string(), Vec::new(), 0, 0, 0, String::new()),
            (false, false) => {
                let mut entries = Vec::with_capacity(next_lines.len());
                let mut summary = String::from("--- prev\n+++ next\n");
                for (index, line) in next_lines.iter().enumerate() {
                    summary.push('+');
                    summary.push_str(line);
                    summary.push('\n');
                    entries.push(SelectorDiffEntry {
                        index,
                        change: "added".to_string(),
                        before: None,
                        after: Some((*line).to_string()),
                    });
                }
                ("new".to_string(), entries, next_lines.len(), 0, 0, summary)
            }
            (true, true) => {
                let mut entries = Vec::with_capacity(prev_lines.len());
                let mut summary = String::from("--- prev\n+++ next\n");
                for (index, line) in prev_lines.iter().enumerate() {
                    summary.push('-');
                    summary.push_str(line);
                    summary.push('\n');
                    entries.push(SelectorDiffEntry {
                        index,
                        change: "removed".to_string(),
                        before: Some((*line).to_string()),
                        after: None,
                    });
                }
                (
                    "removed".to_string(),
                    entries,
                    0,
                    prev_lines.len(),
                    0,
                    summary,
                )
            }
            (true, false) => {
                let max_len = prev_lines.len().max(next_lines.len());
                let mut entries = Vec::with_capacity(max_len);
                let mut added = 0usize;
                let mut removed = 0usize;
                let mut unchanged = 0usize;
                let mut summary = String::from("--- prev\n+++ next\n");
                for index in 0..max_len {
                    match (
                        prev_lines.get(index).copied(),
                        next_lines.get(index).copied(),
                    ) {
                        (Some(a), Some(b)) if a == b => {
                            unchanged += 1;
                            entries.push(SelectorDiffEntry {
                                index,
                                change: "unchanged".to_string(),
                                before: Some(a.to_string()),
                                after: Some(b.to_string()),
                            });
                        }
                        (Some(a), Some(b)) => {
                            removed += 1;
                            added += 1;
                            summary.push('-');
                            summary.push_str(a);
                            summary.push('\n');
                            summary.push('+');
                            summary.push_str(b);
                            summary.push('\n');
                            entries.push(SelectorDiffEntry {
                                index,
                                change: "changed".to_string(),
                                before: Some(a.to_string()),
                                after: Some(b.to_string()),
                            });
                        }
                        (Some(a), None) => {
                            removed += 1;
                            summary.push('-');
                            summary.push_str(a);
                            summary.push('\n');
                            entries.push(SelectorDiffEntry {
                                index,
                                change: "removed".to_string(),
                                before: Some(a.to_string()),
                                after: None,
                            });
                        }
                        (None, Some(b)) => {
                            added += 1;
                            summary.push('+');
                            summary.push_str(b);
                            summary.push('\n');
                            entries.push(SelectorDiffEntry {
                                index,
                                change: "added".to_string(),
                                before: None,
                                after: Some(b.to_string()),
                            });
                        }
                        (None, None) => {}
                    }
                }
                let is_same = added == 0 && removed == 0;
                (
                    if is_same { "same" } else { "changed" }.to_string(),
                    entries,
                    added,
                    removed,
                    unchanged,
                    if is_same { String::new() } else { summary },
                )
            }
        };

    SelectorDiffReport {
        selector: selector.clone(),
        status,
        matched,
        added_lines: added,
        removed_lines: removed,
        unchanged_lines: unchanged,
        entries,
        summary,
    }
}

/// Result of evaluating a [`WatchSelector`] against a response body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchFilterResult {
    /// Whether the selector matched at least one value/element.
    pub matched: bool,
    /// Extracted normalized text fragments in document order.
    pub extracted: Vec<String>,
    /// SHA-256 hex digest of the joined extracted fragments.
    pub fingerprint_sha256: String,
}

/// Evaluates a [`WatchSelector`] against `body` using zero-dependency JSONPath / CSS matchers.
#[must_use]
pub fn evaluate_watch_selector(selector: &WatchSelector, body: &str) -> WatchFilterResult {
    let extracted = match selector.kind {
        WatchSelectorKind::FullText => {
            let normalized = body.split_whitespace().collect::<Vec<_>>().join(" ");
            if normalized.is_empty() {
                Vec::new()
            } else {
                vec![normalized]
            }
        }
        WatchSelectorKind::JsonPath => extract_json_path(body, &selector.expression),
        WatchSelectorKind::Css => extract_css_selector(body, &selector.expression),
        WatchSelectorKind::Preset => extract_watch_preset(body, &selector.expression),
    };
    let joined = extracted.join("\n");
    WatchFilterResult {
        matched: !extracted.is_empty(),
        extracted,
        fingerprint_sha256: sha256_hex_str(&joined),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsonSegment<'a> {
    Key(&'a str),
    Index(usize),
    Wildcard,
}

fn parse_json_path_segments(expr: &str) -> Vec<JsonSegment<'_>> {
    let mut s = expr.trim();
    if let Some(rest) = s.strip_prefix('$') {
        s = rest;
    }
    let mut segments = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'.' => i += 1,
            b'[' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b']' {
                    i += 1;
                }
                let inner = s[start..i].trim();
                if inner == "*" {
                    segments.push(JsonSegment::Wildcard);
                } else if let Ok(idx) = inner.parse::<usize>() {
                    segments.push(JsonSegment::Index(idx));
                } else {
                    let unquoted = inner.trim_matches(|c| c == '"' || c == '\'');
                    if !unquoted.is_empty() {
                        segments.push(JsonSegment::Key(unquoted));
                    }
                }
                if i < bytes.len() {
                    i += 1;
                }
            }
            _ => {
                let start = i;
                while i < bytes.len() && bytes[i] != b'.' && bytes[i] != b'[' {
                    i += 1;
                }
                let key = s[start..i].trim();
                if key == "*" {
                    segments.push(JsonSegment::Wildcard);
                } else if !key.is_empty() {
                    segments.push(JsonSegment::Key(key));
                }
            }
        }
    }
    segments
}

fn json_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.trim().to_string(),
        other => other.to_string(),
    }
}

fn extract_json_path(body: &str, expr: &str) -> Vec<String> {
    let Ok(root) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let segments = parse_json_path_segments(expr);
    let mut current = vec![&root];
    for seg in segments {
        let mut next = Vec::new();
        for val in current {
            match (&seg, val) {
                (JsonSegment::Key(k), serde_json::Value::Object(map)) => {
                    if let Some(child) = map.get(*k) {
                        next.push(child);
                    }
                }
                (JsonSegment::Index(idx), serde_json::Value::Array(arr)) => {
                    if let Some(child) = arr.get(*idx) {
                        next.push(child);
                    }
                }
                (JsonSegment::Wildcard, serde_json::Value::Array(arr)) => {
                    next.extend(arr.iter());
                }
                (JsonSegment::Wildcard, serde_json::Value::Object(map)) => {
                    next.extend(map.values());
                }
                _ => {}
            }
        }
        current = next;
        if current.is_empty() {
            break;
        }
    }
    current.into_iter().map(json_value_to_string).collect()
}

struct SimpleCssToken<'a> {
    tag: Option<&'a str>,
    id: Option<&'a str>,
    classes: Vec<&'a str>,
}

fn parse_simple_css_token(raw: &str) -> SimpleCssToken<'_> {
    let mut token = SimpleCssToken {
        tag: None,
        id: None,
        classes: Vec::new(),
    };
    let s = raw.trim();
    if s.is_empty() {
        return token;
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let marker = bytes[i];
        if marker == b'#' || marker == b'.' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'#' && bytes[i] != b'.' {
                i += 1;
            }
            let ident = &s[start..i];
            if !ident.is_empty() {
                if marker == b'#' {
                    token.id = Some(ident);
                } else {
                    token.classes.push(ident);
                }
            }
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b'#' && bytes[i] != b'.' {
                i += 1;
            }
            let ident = &s[start..i];
            if !ident.is_empty() {
                token.tag = Some(ident);
            }
        }
    }
    token
}

fn parse_attr_value<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let lower = attrs.to_ascii_lowercase();
    let needle = format!("{name}=");
    let pos = lower.find(&needle)?;
    let rest = attrs[pos + needle.len()..].trim_start();
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let inner = &rest[1..];
        let end = inner.find(quote as char)?;
        Some(&inner[..end])
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        Some(&rest[..end])
    }
}

fn open_tag_matches(tag_name: &str, attrs: &str, token: &SimpleCssToken<'_>) -> bool {
    if let Some(expected_tag) = token.tag
        && expected_tag != "*"
        && !tag_name.eq_ignore_ascii_case(expected_tag)
    {
        return false;
    }
    if let Some(expected_id) = token.id
        && parse_attr_value(attrs, "id") != Some(expected_id)
    {
        return false;
    }
    if !token.classes.is_empty() {
        let Some(class_attr) = parse_attr_value(attrs, "class") else {
            return false;
        };
        let present: Vec<&str> = class_attr.split_whitespace().collect();
        if !token.classes.iter().all(|c| present.contains(c)) {
            return false;
        }
    }
    true
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_css_selector(html: &str, expr: &str) -> Vec<String> {
    let token = parse_simple_css_token(expr.split_whitespace().last().unwrap_or(""));
    if token.tag.is_none() && token.id.is_none() && token.classes.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    let mut cursor = 0;
    let bytes = html.as_bytes();
    let lower_html = html.to_ascii_lowercase();
    while cursor < bytes.len() {
        let Some(rel_lt) = html[cursor..].find('<') else {
            break;
        };
        let lt = cursor + rel_lt;
        let Some(rel_gt) = html[lt..].find('>') else {
            break;
        };
        let gt = lt + rel_gt;
        let inside = html[lt + 1..gt].trim();
        cursor = gt + 1;
        if inside.is_empty() || inside.starts_with('/') || inside.starts_with('!') {
            continue;
        }
        let self_closing = inside.ends_with('/');
        let inside = inside.trim_end_matches('/').trim();
        let (tag_name, attrs) = match inside.find(char::is_whitespace) {
            Some(ws) => (&inside[..ws], inside[ws..].trim()),
            None => (inside, ""),
        };
        if !open_tag_matches(tag_name, attrs, &token) {
            continue;
        }
        if self_closing {
            continue;
        }
        let close_needle = format!("</{}", tag_name.to_ascii_lowercase());
        let inner_end = lower_html[cursor..]
            .find(&close_needle)
            .map(|rel| cursor + rel)
            .unwrap_or(html.len());
        let text = strip_html_tags(&html[cursor..inner_end]);
        if !text.is_empty() {
            results.push(text);
        }
        cursor = inner_end;
    }
    results
}

fn extract_watch_preset(body: &str, name: &str) -> Vec<String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "headings" | "heading" => {
            let mut out = Vec::new();
            for tag in ["h1", "h2", "h3"] {
                out.extend(extract_css_selector(body, tag));
            }
            out
        }
        "links" | "link" => extract_css_selector(body, "a"),
        "prices" | "price" => extract_css_selector(body, ".price"),
        "text" | "full_text" => {
            let normalized = body.split_whitespace().collect::<Vec<_>>().join(" ");
            if normalized.is_empty() {
                Vec::new()
            } else {
                vec![normalized]
            }
        }
        _ => Vec::new(),
    }
}

fn sha256_hex_str(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn truncate_excerpt(input: &str, max_chars: usize) -> String {
    let normalized = input.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= max_chars {
        return normalized;
    }
    let mut out: String = normalized.chars().take(max_chars).collect();
    out.push('…');
    out
}

fn format_minor_units(cents: u64, currency: &str) -> String {
    format!(
        "{} {}.{:02}",
        currency.trim().to_ascii_uppercase(),
        cents / 100,
        cents % 100
    )
}

/// Normalized filesystem change event kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatchEventKind {
    /// One or more files or directories were created.
    Created,
    /// One or more files or directories were modified.
    Modified,
    /// One or more files or directories were removed.
    Removed,
    /// Other or platform-specific filesystem event.
    Other,
}

/// Filtered filesystem event emitted by [`LocalWatcher`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchEvent {
    /// Event classification.
    pub kind: WatchEventKind,
    /// Non-sensitive paths affected by this event.
    pub paths: Vec<PathBuf>,
}

/// Live filesystem watcher that enforces [`SecurityPolicy`] and filters out
/// sensitive paths before emitting events.
pub struct LocalWatcher {
    _watcher: RecommendedWatcher,
}

impl LocalWatcher {
    /// Start watching `roots` (each validated against `policy`) and return the
    /// watcher handle alongside an async receiver of filtered [`WatchEvent`]s.
    pub fn watch_roots(
        roots: &[PathBuf],
        policy: &SecurityPolicy,
    ) -> Result<(Self, mpsc::UnboundedReceiver<WatchEvent>)> {
        let mut validated = Vec::with_capacity(roots.len());
        for root in roots {
            validated.push(policy.validate_root(root)?);
        }

        let (tx, rx) = mpsc::unbounded_channel();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                let paths: Vec<PathBuf> = event
                    .paths
                    .into_iter()
                    .filter(|p| !is_sensitive_path(p))
                    .collect();
                if paths.is_empty() {
                    return;
                }
                let kind = match event.kind {
                    EventKind::Create(_) => WatchEventKind::Created,
                    EventKind::Modify(_) => WatchEventKind::Modified,
                    EventKind::Remove(_) => WatchEventKind::Removed,
                    _ => WatchEventKind::Other,
                };
                let _ = tx.send(WatchEvent { kind, paths });
            }
        })
        .map_err(|e| LocalError::WatchError(e.to_string()))?;

        for root in validated {
            watcher
                .watch(&root, RecursiveMode::Recursive)
                .map_err(|e| LocalError::WatchError(e.to_string()))?;
        }

        Ok((Self { _watcher: watcher }, rx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use tokio::time::{Duration, timeout};

    #[tokio::test]
    async fn watcher_rejects_unallowed_root_and_observes_allowed_file_writes() {
        let dir = tempdir().unwrap();
        let disallowed = tempdir().unwrap();
        let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);

        assert!(LocalWatcher::watch_roots(&[disallowed.path().to_path_buf()], &policy).is_err());

        let (_watcher, mut rx) =
            LocalWatcher::watch_roots(&[dir.path().to_path_buf()], &policy).unwrap();

        let target = dir.path().join("watched_note.txt");
        std::fs::write(&target, "hello watcher").unwrap();

        let received = timeout(Duration::from_secs(3), rx.recv()).await;
        assert!(
            matches!(received, Ok(Some(_))),
            "expected filesystem event for watched_note.txt, got {received:?}"
        );
    }

    #[test]
    fn watch_state_store_tracks_atl_restock_and_page_diff_atomically() {
        let dir = tempdir().unwrap();
        let store = WatchStateStore::new(dir.path().join("state/watch_state.json"));

        // 1. Baseline price triggers initial ATL alert (OutOfStock).
        let a1 = store
            .record_price_and_stock(
                "sku-keyboard",
                PriceSnapshot {
                    price_cents: 12999,
                    currency: "USD".to_string(),
                    stock: StockStatus::OutOfStock,
                    observed_at_unix: 1000,
                    url: Some("https://shop.example/keyboard".to_string()),
                },
            )
            .unwrap();
        assert_eq!(a1.len(), 1);
        assert!(matches!(
            a1[0].kind,
            WatchAlertKind::AllTimeLow {
                previous_atl_cents: None,
                new_atl_cents: 12999,
                ..
            }
        ));
        assert!(a1[0].message.contains("[ATL]"));

        // 2. Higher price + still OutOfStock triggers zero alerts.
        let a2 = store
            .record_price_and_stock(
                "sku-keyboard",
                PriceSnapshot {
                    price_cents: 14999,
                    currency: "USD".to_string(),
                    stock: StockStatus::OutOfStock,
                    observed_at_unix: 2000,
                    url: None,
                },
            )
            .unwrap();
        assert!(a2.is_empty());

        // 3. Lower price + OutOfStock -> InStock triggers BOTH ATL and RestockFlip alerts.
        let a3 = store
            .record_price_and_stock(
                "sku-keyboard",
                PriceSnapshot {
                    price_cents: 9999,
                    currency: "USD".to_string(),
                    stock: StockStatus::InStock,
                    observed_at_unix: 3000,
                    url: None,
                },
            )
            .unwrap();
        assert_eq!(a3.len(), 2);
        assert!(matches!(
            a3[0].kind,
            WatchAlertKind::AllTimeLow {
                previous_atl_cents: Some(12999),
                new_atl_cents: 9999,
                ..
            }
        ));
        assert!(matches!(
            a3[1].kind,
            WatchAlertKind::RestockFlip {
                previous_status: StockStatus::OutOfStock,
                new_status: StockStatus::InStock,
            }
        ));
        assert!(format_watch_alert(&a3[1]).contains("[RESTOCK]"));

        // 4. Page-diff snapshot: baseline returns None, unchanged returns None, changed emits PageDiff.
        assert!(
            store
                .record_page_snapshot("https://status.example", "All systems operational", 4000)
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .record_page_snapshot("https://status.example", "All systems operational", 4010)
                .unwrap()
                .is_none()
        );
        let diff = store
            .record_page_snapshot("https://status.example", "Degraded performance", 4020)
            .unwrap()
            .expect("expected page diff alert");
        assert!(matches!(diff.kind, WatchAlertKind::PageDiff { .. }));
        assert!(diff.message.contains("[DIFF]"));

        // 5. Persistence round-trip check.
        let reloaded = store.load().unwrap();
        let kb = reloaded.items.get("sku-keyboard").unwrap();
        assert_eq!(kb.atl_price_cents, Some(9999));
        assert_eq!(kb.last_stock, StockStatus::InStock);
        assert_eq!(kb.history.len(), 3);
    }

    #[test]
    fn watch_selector_matches_json_path_and_css_and_full_text() {
        let json = r#"{
            "product": {
                "name": "Mechanical Keyboard",
                "offers": [
                    { "price": 99.95, "in_stock": true },
                    { "price": 109.00, "in_stock": false }
                ]
            }
        }"#;

        let res_price =
            evaluate_watch_selector(&WatchSelector::json_path("$.product.offers[0].price"), json);
        assert!(res_price.matched);
        assert_eq!(res_price.extracted, vec!["99.95"]);

        let res_all =
            evaluate_watch_selector(&WatchSelector::json_path("$.product.offers[*].price"), json);
        assert!(res_all.matched);
        assert_eq!(res_all.extracted, vec!["99.95", "109.0"]);

        let res_miss =
            evaluate_watch_selector(&WatchSelector::json_path("$.product.missing"), json);
        assert!(!res_miss.matched);
        assert!(res_miss.extracted.is_empty());

        let html = r#"
            <html><body>
              <div id="banner">Sale ends soon</div>
              <span class="price main-price">$99.95</span>
              <span class="price">$109.00</span>
            </body></html>
        "#;

        let css_id = evaluate_watch_selector(&WatchSelector::css("#banner"), html);
        assert!(css_id.matched);
        assert_eq!(css_id.extracted, vec!["Sale ends soon"]);

        let css_cls = evaluate_watch_selector(&WatchSelector::css("span.price"), html);
        assert!(css_cls.matched);
        assert_eq!(css_cls.extracted, vec!["$99.95", "$109.00"]);

        let ft = evaluate_watch_selector(&WatchSelector::full_text(), "  hello   world \n");
        assert!(ft.matched);
        assert_eq!(ft.extracted, vec!["hello world"]);
    }

    #[test]
    fn watch_state_store_uses_unique_pid_seq_temp_and_cleans_up_on_failure() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("watch_state.json");
        let pid = std::process::id().to_string();

        let tmp_a = next_watch_temp_path(&target);
        let tmp_b = next_watch_temp_path(&target);
        let name_a = tmp_a.file_name().unwrap().to_str().unwrap();
        let name_b = tmp_b.file_name().unwrap().to_str().unwrap();
        assert_ne!(tmp_a, tmp_b);
        assert_ne!(name_a, ".watch_state.json.tmp");
        assert!(name_a.starts_with("watch_state.json."));
        assert!(name_a.contains(&format!(".{pid}.")));
        assert!(name_a.ends_with(".tmp"));
        assert!(name_b.contains(&format!(".{pid}.")));

        // Successful save leaves zero sibling `.tmp` files behind.
        let store = WatchStateStore::new(&target);
        let state = WatchState::default();
        store.save(&state).unwrap();
        assert!(target.exists());
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "expected no leftover tmp files: {leftovers:?}"
        );

        // Rename failure (target is an existing directory) returns Err and cleans up temp file.
        let fail_dir = dir.path().join("as_directory");
        std::fs::create_dir_all(&fail_dir).unwrap();
        let fail_store = WatchStateStore::new(&fail_dir);
        assert!(fail_store.save(&state).is_err());
        let fail_leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            fail_leftovers.is_empty(),
            "expected failed save to clean up temp file: {fail_leftovers:?}"
        );
    }

    #[test]
    fn transient_rename_error_classifies_permission_and_not_found() {
        let perm = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "locked");
        assert!(is_transient_rename_error(&perm));

        let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
        assert!(!is_transient_rename_error(&missing));

        #[cfg(windows)]
        {
            for code in [5, 32, 33] {
                let err = std::io::Error::from_raw_os_error(code);
                assert!(
                    is_transient_rename_error(&err),
                    "expected Windows error {code} to be transient"
                );
            }
        }
    }

    #[test]
    fn record_page_snapshot_with_selector_emits_ordered_diff_reports() {
        let dir = tempdir().unwrap();
        let store = WatchStateStore::new(dir.path().join("selector_watch.json"));
        let selector = WatchSelector::css("span.price");

        // 1. Baseline snapshot -> status "new", no PageDiff alert yet.
        let (a1, r1) = store
            .record_page_snapshot_with_selector(
                "https://shop.example/item",
                r#"<span class="price">$10.00</span><span class="price">$20.00</span>"#,
                &selector,
                1000,
            )
            .unwrap();
        assert!(a1.is_none());
        assert_eq!(r1.status, "new");
        assert!(r1.matched);
        assert_eq!(r1.added_lines, 2);
        assert_eq!(r1.entries.len(), 2);
        assert_eq!(r1.entries[0].change, "added");
        assert_eq!(r1.entries[0].after.as_deref(), Some("$10.00"));

        // 2. Identical snapshot -> status "same", no alert.
        let (a2, r2) = store
            .record_page_snapshot_with_selector(
                "https://shop.example/item",
                r#"<div>unrelated banner changed</div><span class="price">$10.00</span><span class="price">$20.00</span>"#,
                &selector,
                1010,
            )
            .unwrap();
        assert!(a2.is_none());
        assert_eq!(r2.status, "same");
        assert_eq!(r2.unchanged_lines, 2);
        assert!(r2.summary.is_empty());

        // 3. Price change + added third tier -> PageDiff alert + ordered diff report.
        let (a3, r3) = store
            .record_page_snapshot_with_selector(
                "https://shop.example/item",
                r#"<span class="price">$10.00</span><span class="price">$15.00</span><span class="price">$30.00</span>"#,
                &selector,
                1020,
            )
            .unwrap();
        assert!(matches!(
            a3.as_ref().map(|a| &a.kind),
            Some(WatchAlertKind::PageDiff { .. })
        ));
        assert_eq!(r3.status, "changed");
        assert_eq!(r3.unchanged_lines, 1);
        assert_eq!(r3.removed_lines, 1);
        assert_eq!(r3.added_lines, 2);
        assert_eq!(r3.entries[0].change, "unchanged");
        assert_eq!(r3.entries[1].change, "changed");
        assert_eq!(r3.entries[1].before.as_deref(), Some("$20.00"));
        assert_eq!(r3.entries[1].after.as_deref(), Some("$15.00"));
        assert_eq!(r3.entries[2].change, "added");
        assert_eq!(r3.entries[2].after.as_deref(), Some("$30.00"));
        assert!(r3.summary.contains("-$20.00"));
        assert!(r3.summary.contains("+$15.00"));
        assert!(r3.summary.contains("+$30.00"));
    }

    #[test]
    fn watch_selector_preset_and_json_path_removed_diff() {
        let dir = tempdir().unwrap();
        let store = WatchStateStore::new(dir.path().join("json_watch.json"));
        let selector = WatchSelector::json_path("$.price");

        let (_, r1) = store
            .record_page_snapshot_with_selector("sku-1", r#"{"price": 42}"#, &selector, 100)
            .unwrap();
        assert_eq!(r1.status, "new");
        let (alert, r2) = store
            .record_page_snapshot_with_selector("sku-1", r#"{"other": 1}"#, &selector, 200)
            .unwrap();
        assert!(alert.is_some());
        assert_eq!(r2.status, "removed");
        assert!(!r2.matched);
        assert_eq!(r2.removed_lines, 1);
        assert_eq!(r2.entries[0].change, "removed");

        let res = evaluate_watch_selector(
            &WatchSelector::preset("headings"),
            r#"<h1>Title</h1><h2>Section</h2>"#,
        );
        assert!(res.matched);
        assert_eq!(res.extracted, vec!["Title", "Section"]);
    }
}
