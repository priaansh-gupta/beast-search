//! Live filesystem watcher powered by `notify`, plus atomic JSON-backed
//! price ATL (all-time low), restock flip, and page-diff snapshot tracking.

use crate::error::{LocalError, Result};
use crate::security::{SecurityPolicy, is_sensitive_path};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::sync::mpsc;

const WATCH_STATE_SCHEMA_VERSION: u32 = 1;
const MAX_PRICE_HISTORY: usize = 128;
const MAX_EXCERPT_CHARS: usize = 240;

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
        let bytes = std::fs::read(&self.path)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| LocalError::WatchError(format!("failed to parse watch state: {e}")))
    }

    /// Atomically persists `state` by writing a sibling temp file and renaming it into place.
    pub fn save(&self, state: &WatchState) -> Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let tmp_name = format!(
            ".{}.tmp",
            self.path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("watch-state")
        );
        let tmp_path = self.path.with_file_name(tmp_name);
        let encoded = serde_json::to_vec_pretty(state)
            .map_err(|e| LocalError::WatchError(format!("failed to serialize watch state: {e}")))?;
        std::fs::write(&tmp_path, encoded)?;
        std::fs::rename(&tmp_path, &self.path)?;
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
}
