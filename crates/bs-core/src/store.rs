#![forbid(unsafe_code)]
//! Single-writer async `redb` actor backing `analytics.redb` and `quota_ledger.redb`.
//!
//! Design invariants:
//! - Both databases are owned exclusively by a single background actor task communicating over a
//!   bounded [`tokio::sync::mpsc`] channel.
//! - Opening a database retries transient lock/open errors with jittered exponential backoff via
//!   [`tokio::time::sleep`].
//! - [`open_readonly_if_exists`] never creates files, directories, or locks when the target DB
//!   file does not already exist.
//! - [`RedbActorHandle::drain_ndjson_spool`] only removes the spool file after the `redb` write
//!   transaction commits successfully.
//! - [`RedbActorHandle::prune_old_events`] deletes rows older than `cutoff_epoch_secs` and calls
//!   `Database::compact()`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use redb::{Database, DatabaseError, ReadableTable, StorageError, TableDefinition, TableError};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};

type HmacSha256 = Hmac<Sha256>;

/// Default filename for the analytics `redb` database.
pub const ANALYTICS_DB_FILENAME: &str = "analytics.redb";

/// Default filename for the quota ledger `redb` database.
pub const QUOTA_LEDGER_DB_FILENAME: &str = "quota_ledger.redb";

/// Default event retention window (90 days in seconds).
pub const DEFAULT_EVENT_TTL_SECS: u64 = 90 * 24 * 60 * 60;

/// Default bounded command channel capacity for the single-writer actor.
pub const DEFAULT_CHANNEL_CAPACITY: usize = 256;

/// Default maximum retry attempts when opening a database hits a transient lock error.
pub const DEFAULT_OPEN_MAX_RETRIES: u32 = 5;

/// Default base backoff delay for transient open/lock retries.
pub const DEFAULT_OPEN_BASE_BACKOFF: Duration = Duration::from_millis(25);

/// `analytics.redb` table mapping day keys (`YYYY-MM-DD`) to opaque daily salts.
pub const DAILY_SALTS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("daily_salts");

/// `analytics.redb` table mapping monotonic event IDs to JSON-encoded [`AnalyticsEvent`] records.
pub const EVENTS_TABLE: TableDefinition<u64, &str> = TableDefinition::new("events");

/// `quota_ledger.redb` table mapping bucket keys to JSON-encoded [`QuotaBucket`] state.
pub const QUOTA_BUCKETS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("buckets");

/// Unified result type for `redb` actor operations.
pub type StoreResult<T> = std::result::Result<T, StoreError>;

/// Errors returned by [`RedbActorHandle`] and [`ReadOnlyStore`].
#[derive(Debug, Error)]
pub enum StoreError {
    /// Failed to open or create a `redb` database.
    #[error("redb database error: {0}")]
    Database(Box<redb::DatabaseError>),

    /// Failed to begin a read or write transaction.
    #[error("redb transaction error: {0}")]
    Transaction(Box<redb::TransactionError>),

    /// Failed to open a table.
    #[error("redb table error: {0}")]
    Table(Box<redb::TableError>),

    /// Low-level `redb` storage error.
    #[error("redb storage error: {0}")]
    Storage(Box<redb::StorageError>),

    /// Failed to commit a write transaction.
    #[error("redb commit error: {0}")]
    Commit(Box<redb::CommitError>),

    /// Failed to compact a database.
    #[error("redb compaction error: {0}")]
    Compaction(Box<redb::CompactionError>),

    /// Filesystem I/O failure.
    #[error("store I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization/deserialization failure.
    #[error("store JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// The background actor task has stopped.
    #[error("redb actor has shut down")]
    ActorClosed,

    /// A blocking database task panicked or was cancelled.
    #[error("redb blocking task failed: {0}")]
    TaskJoin(String),

    /// Invalid configuration or input parameter.
    #[error("invalid store input: {0}")]
    InvalidInput(String),
}

impl StoreError {
    /// Returns `true` when this error represents transient or cross-process database lock
    /// contention (including Windows sharing/lock violations).
    #[must_use]
    pub fn is_locked(&self) -> bool {
        match self {
            Self::Database(err) => is_transient_open_error(err),
            Self::Io(io_err) => is_lock_io_error(io_err),
            _ => false,
        }
    }
}

impl From<redb::DatabaseError> for StoreError {
    fn from(err: redb::DatabaseError) -> Self {
        Self::Database(Box::new(err))
    }
}

impl From<redb::TransactionError> for StoreError {
    fn from(err: redb::TransactionError) -> Self {
        Self::Transaction(Box::new(err))
    }
}

impl From<redb::TableError> for StoreError {
    fn from(err: redb::TableError) -> Self {
        Self::Table(Box::new(err))
    }
}

impl From<redb::StorageError> for StoreError {
    fn from(err: redb::StorageError) -> Self {
        Self::Storage(Box::new(err))
    }
}

impl From<redb::CommitError> for StoreError {
    fn from(err: redb::CommitError) -> Self {
        Self::Commit(Box::new(err))
    }
}

impl From<redb::CompactionError> for StoreError {
    fn from(err: redb::CompactionError) -> Self {
        Self::Compaction(Box::new(err))
    }
}

/// Configuration for opening a [`RedbActorHandle`].
#[derive(Debug, Clone)]
pub struct StoreConfig {
    /// Path to `analytics.redb`.
    pub analytics_path: PathBuf,
    /// Path to `quota_ledger.redb`.
    pub quota_ledger_path: PathBuf,
    /// Bounded channel capacity for actor commands (must be >= 1).
    pub channel_capacity: usize,
    /// Maximum retry attempts on transient database open/lock errors.
    pub open_max_retries: u32,
    /// Base backoff delay multiplied exponentially with jitter on retries.
    pub open_base_backoff: Duration,
}

impl StoreConfig {
    /// Builds a configuration storing both databases inside `dir`.
    #[must_use]
    pub fn in_dir(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref();
        Self {
            analytics_path: dir.join(ANALYTICS_DB_FILENAME),
            quota_ledger_path: dir.join(QUOTA_LEDGER_DB_FILENAME),
            channel_capacity: DEFAULT_CHANNEL_CAPACITY,
            open_max_retries: DEFAULT_OPEN_MAX_RETRIES,
            open_base_backoff: DEFAULT_OPEN_BASE_BACKOFF,
        }
    }
}

/// Non-PII analytics event record stored as JSON in `analytics.redb` (`events` table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsEvent {
    /// Unix epoch timestamp in seconds when the event occurred.
    pub ts_epoch_secs: u64,
    /// Coarse action label (e.g. `"search"`, `"fetch"`, `"extract"`).
    pub action: String,
    /// Event kind/category label (e.g. `"cli"`, `"mcp"`, `"cache_hit"`).
    pub kind: String,
    /// Optional outcome label (e.g. `"ok"`, `"error"`, `"blocked"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// Optional operation duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Optional event multiplicity; defaults to `1` when aggregating.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
}

/// Aggregate analytics event counts grouped by `action` and `kind` (no PII or secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventsSummary {
    /// Inclusive lower bound epoch timestamp used for the query.
    pub since_epoch_secs: u64,
    /// Total event weight matching `ts_epoch_secs >= since_epoch_secs`.
    pub total_events: u64,
    /// Aggregate counts keyed by [`AnalyticsEvent::action`].
    pub by_action: BTreeMap<String, u64>,
    /// Aggregate counts keyed by [`AnalyticsEvent::kind`].
    pub by_kind: BTreeMap<String, u64>,
}

/// Quota bucket state stored as JSON in `quota_ledger.redb` (`buckets` table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaBucket {
    /// Stable bucket identifier (e.g. `"provider:default"`).
    pub key: String,
    /// Remaining units in the current window.
    pub remaining: u64,
    /// Maximum units permitted per window.
    pub limit: u64,
    /// Unix epoch timestamp in seconds when the bucket resets.
    pub reset_epoch_secs: u64,
    /// Unix epoch timestamp in seconds when this state was last updated.
    #[serde(default)]
    pub updated_epoch_secs: u64,
}

/// Result of draining a CLI NDJSON spool file into `analytics.redb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrainReport {
    /// Number of valid events committed to `analytics.redb`.
    pub inserted: u64,
    /// Number of non-empty spool lines that failed JSON parsing and were skipped.
    pub skipped_malformed: u64,
}

/// Result of pruning expired events from `analytics.redb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PruneReport {
    /// Number of expired rows removed from `events`.
    pub deleted: u64,
    /// Whether `Database::compact()` reclaimed space and shrunk the database file.
    pub compacted: bool,
}

/// Read-only view over an existing `redb` database file.
///
/// Created strictly via [`open_readonly_if_exists`], which returns `Ok(None)` without creating any
/// files, directories, or locks if the database file does not exist.
#[derive(Debug, Clone)]
pub struct ReadOnlyStore {
    path: PathBuf,
    db: Arc<Database>,
}

impl ReadOnlyStore {
    /// Returns the path of the opened database file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads a daily salt by `day_key` from `daily_salts`.
    ///
    /// Returns `Ok(None)` if the table or key does not exist.
    pub async fn get_daily_salt(&self, day_key: impl Into<String>) -> StoreResult<Option<String>> {
        let db = Arc::clone(&self.db);
        let day_key = day_key.into();
        spawn_db(move || read_daily_salt(&db, &day_key)).await
    }

    /// Returns aggregate event counts for events with `ts_epoch_secs >= since_epoch_secs`.
    ///
    /// Returns an empty summary if the `events` table does not exist yet.
    pub async fn query_events_summary(&self, since_epoch_secs: u64) -> StoreResult<EventsSummary> {
        let db = Arc::clone(&self.db);
        spawn_db(move || query_summary(&db, since_epoch_secs)).await
    }

    /// Reads a quota bucket by `bucket_key` from `buckets`.
    ///
    /// Returns `Ok(None)` if the table or key does not exist.
    pub async fn get_quota_bucket(
        &self,
        bucket_key: impl Into<String>,
    ) -> StoreResult<Option<QuotaBucket>> {
        let db = Arc::clone(&self.db);
        let bucket_key = bucket_key.into();
        spawn_db(move || read_quota_bucket(&db, &bucket_key)).await
    }

    /// Lists all quota buckets from `buckets`.
    ///
    /// Returns an empty `Vec` if the table does not exist yet.
    pub async fn list_quota_buckets(&self) -> StoreResult<Vec<QuotaBucket>> {
        let db = Arc::clone(&self.db);
        spawn_db(move || read_all_quota_buckets(&db)).await
    }
}

/// Opens an existing `redb` database file in read-only query mode if and only if it already exists.
///
/// **Guarantee:** If `path` does not exist (or is not a regular file), this function returns
/// `Ok(None)` immediately without creating any files, directories, or file locks.
pub async fn open_readonly_if_exists(path: impl AsRef<Path>) -> StoreResult<Option<ReadOnlyStore>> {
    let path = path.as_ref().to_path_buf();
    let exists_as_file = match std::fs::metadata(&path) {
        Ok(meta) => meta.is_file(),
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(StoreError::Io(err)),
    };
    if !exists_as_file {
        return Ok(None);
    }

    let db = open_db_with_retry(
        path.clone(),
        false,
        DEFAULT_OPEN_MAX_RETRIES,
        DEFAULT_OPEN_BASE_BACKOFF,
    )
    .await?;

    Ok(Some(ReadOnlyStore { path, db }))
}

/// Cloneable handle to the single-writer async `redb` actor owning `analytics.redb` and
/// `quota_ledger.redb`.
#[derive(Debug, Clone)]
pub struct RedbActorHandle {
    tx: mpsc::Sender<StoreCommand>,
}

impl RedbActorHandle {
    /// Opens both databases inside `dir` with default channel and retry settings.
    pub async fn open_dir(dir: impl AsRef<Path>) -> StoreResult<Self> {
        Self::open(StoreConfig::in_dir(dir)).await
    }

    /// Opens `analytics.redb` and `quota_ledger.redb` using `config` and spawns the single-writer
    /// actor task.
    pub async fn open(config: StoreConfig) -> StoreResult<Self> {
        if config.channel_capacity == 0 {
            return Err(StoreError::InvalidInput(
                "channel_capacity must be at least 1".to_string(),
            ));
        }

        let analytics_db = open_db_with_retry(
            config.analytics_path.clone(),
            true,
            config.open_max_retries,
            config.open_base_backoff,
        )
        .await?;

        let quota_db = open_db_with_retry(
            config.quota_ledger_path.clone(),
            true,
            config.open_max_retries,
            config.open_base_backoff,
        )
        .await?;

        let (tx, rx) = mpsc::channel(config.channel_capacity);
        let actor = RedbActor {
            rx,
            analytics_db: Some(analytics_db),
            quota_db: Some(quota_db),
        };
        tokio::spawn(actor.run());

        Ok(Self { tx })
    }

    /// Stores or overwrites a daily salt in `analytics.redb` (`daily_salts`).
    pub async fn set_daily_salt(
        &self,
        day_key: impl Into<String>,
        salt: impl Into<String>,
    ) -> StoreResult<()> {
        let day_key = day_key.into();
        let salt = salt.into();
        self.request(|reply| StoreCommand::SetDailySalt {
            day_key,
            salt,
            reply,
        })
        .await
    }

    /// Reads a daily salt from `analytics.redb` (`daily_salts`).
    pub async fn get_daily_salt(&self, day_key: impl Into<String>) -> StoreResult<Option<String>> {
        let day_key = day_key.into();
        self.request(|reply| StoreCommand::GetDailySalt { day_key, reply })
            .await
    }

    /// Reads the daily salt for `day_key` from `analytics.redb`, or atomically generates and
    /// persists a fresh 32-byte CSPRNG hex salt if none exists yet.
    pub async fn get_or_create_daily_salt(
        &self,
        day_key: impl Into<String>,
    ) -> StoreResult<String> {
        let day_key = day_key.into();
        self.request(|reply| StoreCommand::GetOrCreateDailySalt { day_key, reply })
            .await
    }

    /// Appends a single [`AnalyticsEvent`] to `analytics.redb` (`events`) and returns its ID.
    pub async fn record_event(&self, event: AnalyticsEvent) -> StoreResult<u64> {
        self.request(|reply| StoreCommand::RecordEvent { event, reply })
            .await
    }

    /// Appends a batch of [`AnalyticsEvent`] records in a single write transaction and returns
    /// their assigned IDs.
    pub async fn record_events(&self, events: Vec<AnalyticsEvent>) -> StoreResult<Vec<u64>> {
        self.request(|reply| StoreCommand::RecordEvents { events, reply })
            .await
    }

    /// Queries aggregate event counts grouped by action and kind for events with
    /// `ts_epoch_secs >= since_epoch_secs`.
    pub async fn query_events_summary(&self, since_epoch_secs: u64) -> StoreResult<EventsSummary> {
        self.request(|reply| StoreCommand::QueryEventsSummary {
            since_epoch_secs,
            reply,
        })
        .await
    }

    /// Drains queued NDJSON event lines from `spool_path` into `analytics.redb`, removing the
    /// spool file after the transaction commits. Missing spool files are ignored cleanly.
    pub async fn drain_ndjson_spool(
        &self,
        spool_path: impl AsRef<Path>,
    ) -> StoreResult<DrainReport> {
        let spool_path = spool_path.as_ref().to_path_buf();
        self.request(|reply| StoreCommand::DrainNdjsonSpool { spool_path, reply })
            .await
    }

    /// Deletes rows from `events` with `ts_epoch_secs < cutoff_epoch_secs` and runs
    /// `Database::compact()`.
    pub async fn prune_old_events(&self, cutoff_epoch_secs: u64) -> StoreResult<PruneReport> {
        self.request(|reply| StoreCommand::PruneOldEvents {
            cutoff_epoch_secs,
            reply,
        })
        .await
    }

    /// Inserts or updates a [`QuotaBucket`] in `quota_ledger.redb` (`buckets`).
    pub async fn put_quota_bucket(&self, bucket: QuotaBucket) -> StoreResult<()> {
        self.request(|reply| StoreCommand::PutQuotaBucket { bucket, reply })
            .await
    }

    /// Reads a [`QuotaBucket`] by key from `quota_ledger.redb` (`buckets`).
    pub async fn get_quota_bucket(
        &self,
        bucket_key: impl Into<String>,
    ) -> StoreResult<Option<QuotaBucket>> {
        let bucket_key = bucket_key.into();
        self.request(|reply| StoreCommand::GetQuotaBucket { bucket_key, reply })
            .await
    }

    /// Lists all [`QuotaBucket`] entries from `quota_ledger.redb` (`buckets`).
    pub async fn list_quota_buckets(&self) -> StoreResult<Vec<QuotaBucket>> {
        self.request(|reply| StoreCommand::ListQuotaBuckets { reply })
            .await
    }

    /// Gracefully shuts down the actor task after draining previously queued commands.
    pub async fn shutdown(&self) -> StoreResult<()> {
        self.request(|reply| StoreCommand::Shutdown { reply }).await
    }

    async fn request<T>(
        &self,
        build: impl FnOnce(oneshot::Sender<StoreResult<T>>) -> StoreCommand,
    ) -> StoreResult<T> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(build(reply_tx))
            .await
            .map_err(|_| StoreError::ActorClosed)?;
        reply_rx.await.map_err(|_| StoreError::ActorClosed)?
    }
}

enum StoreCommand {
    SetDailySalt {
        day_key: String,
        salt: String,
        reply: oneshot::Sender<StoreResult<()>>,
    },
    GetDailySalt {
        day_key: String,
        reply: oneshot::Sender<StoreResult<Option<String>>>,
    },
    GetOrCreateDailySalt {
        day_key: String,
        reply: oneshot::Sender<StoreResult<String>>,
    },
    RecordEvent {
        event: AnalyticsEvent,
        reply: oneshot::Sender<StoreResult<u64>>,
    },
    RecordEvents {
        events: Vec<AnalyticsEvent>,
        reply: oneshot::Sender<StoreResult<Vec<u64>>>,
    },
    QueryEventsSummary {
        since_epoch_secs: u64,
        reply: oneshot::Sender<StoreResult<EventsSummary>>,
    },
    DrainNdjsonSpool {
        spool_path: PathBuf,
        reply: oneshot::Sender<StoreResult<DrainReport>>,
    },
    PruneOldEvents {
        cutoff_epoch_secs: u64,
        reply: oneshot::Sender<StoreResult<PruneReport>>,
    },
    PutQuotaBucket {
        bucket: QuotaBucket,
        reply: oneshot::Sender<StoreResult<()>>,
    },
    GetQuotaBucket {
        bucket_key: String,
        reply: oneshot::Sender<StoreResult<Option<QuotaBucket>>>,
    },
    ListQuotaBuckets {
        reply: oneshot::Sender<StoreResult<Vec<QuotaBucket>>>,
    },
    Shutdown {
        reply: oneshot::Sender<StoreResult<()>>,
    },
}

struct RedbActor {
    rx: mpsc::Receiver<StoreCommand>,
    analytics_db: Option<Arc<Database>>,
    quota_db: Option<Arc<Database>>,
}

impl RedbActor {
    async fn run(mut self) {
        while let Some(cmd) = self.rx.recv().await {
            match cmd {
                StoreCommand::SetDailySalt {
                    day_key,
                    salt,
                    reply,
                } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || write_daily_salt(&db, &day_key, &salt)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::GetDailySalt { day_key, reply } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || read_daily_salt(&db, &day_key)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::GetOrCreateDailySalt { day_key, reply } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => {
                            spawn_db(move || get_or_create_daily_salt_tx(&db, &day_key)).await
                        }
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::RecordEvent { event, reply } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => {
                            spawn_db(move || {
                                let ids = write_events(&db, &[event])?;
                                Ok(ids[0])
                            })
                            .await
                        }
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::RecordEvents { events, reply } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || write_events(&db, &events)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::QueryEventsSummary {
                    since_epoch_secs,
                    reply,
                } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || query_summary(&db, since_epoch_secs)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::DrainNdjsonSpool { spool_path, reply } => {
                    let db = self.analytics_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || drain_spool_into_db(&db, &spool_path)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::PruneOldEvents {
                    cutoff_epoch_secs,
                    reply,
                } => {
                    let db = self.analytics_db.take();
                    let res = match db {
                        Some(mut db) => {
                            let join_res = tokio::task::spawn_blocking(move || {
                                let report = prune_and_compact(&mut db, cutoff_epoch_secs);
                                (db, report)
                            })
                            .await;
                            match join_res {
                                Ok((db, report)) => {
                                    self.analytics_db = Some(db);
                                    report
                                }
                                Err(err) => Err(StoreError::TaskJoin(err.to_string())),
                            }
                        }
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::PutQuotaBucket { bucket, reply } => {
                    let db = self.quota_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || write_quota_bucket(&db, &bucket)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::GetQuotaBucket { bucket_key, reply } => {
                    let db = self.quota_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || read_quota_bucket(&db, &bucket_key)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::ListQuotaBuckets { reply } => {
                    let db = self.quota_db.as_ref().map(Arc::clone);
                    let res = match db {
                        Some(db) => spawn_db(move || read_all_quota_buckets(&db)).await,
                        None => Err(StoreError::ActorClosed),
                    };
                    let _ = reply.send(res);
                }
                StoreCommand::Shutdown { reply } => {
                    self.analytics_db.take();
                    self.quota_db.take();
                    let _ = reply.send(Ok(()));
                    break;
                }
            }
        }
    }
}

async fn spawn_db<T, F>(f: F) -> StoreResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> StoreResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|err| StoreError::TaskJoin(err.to_string()))?
}

async fn open_db_with_retry(
    path: PathBuf,
    create_if_missing: bool,
    max_retries: u32,
    base_backoff: Duration,
) -> StoreResult<Arc<Database>> {
    if create_if_missing
        && let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let mut attempt: u32 = 0;
    loop {
        let path_clone = path.clone();
        let res = tokio::task::spawn_blocking(move || {
            if create_if_missing {
                Database::create(&path_clone)
            } else {
                Database::open(&path_clone)
            }
        })
        .await
        .map_err(|err| StoreError::TaskJoin(err.to_string()))?;

        match res {
            Ok(db) => return Ok(Arc::new(db)),
            Err(err) if attempt < max_retries && is_transient_open_error(&err) => {
                let delay = jittered_backoff(base_backoff, attempt);
                attempt += 1;
                tokio::time::sleep(delay).await;
            }
            Err(err) => return Err(StoreError::from(err)),
        }
    }
}

fn is_lock_io_error(io_err: &std::io::Error) -> bool {
    matches!(
        io_err.kind(),
        ErrorKind::WouldBlock | ErrorKind::PermissionDenied | ErrorKind::Interrupted
    ) || matches!(io_err.raw_os_error(), Some(5 | 32 | 33))
}

fn is_transient_open_error(err: &DatabaseError) -> bool {
    match err {
        DatabaseError::DatabaseAlreadyOpen => true,
        DatabaseError::Storage(StorageError::Io(io_err)) => is_lock_io_error(io_err),
        _ => false,
    }
}

/// Generates a 32-byte cryptographically secure random daily salt encoded as 64 lowercase hex
/// characters using the OS CSPRNG via `getrandom`.
pub fn generate_daily_salt_hex() -> StoreResult<String> {
    let mut salt = [0u8; 32];
    getrandom::fill(&mut salt).map_err(|err| {
        StoreError::InvalidInput(format!("OS CSPRNG unavailable for daily salt: {err}"))
    })?;
    Ok(encode_lower_hex(&salt))
}

/// Computes lowercase hexadecimal `HMAC-SHA256` using the audited `hmac` and `sha2` crates.
#[must_use]
pub fn hmac_sha256_hex_with_hmac(key: &[u8], message: &[u8]) -> String {
    let mut mac =
        <HmacSha256 as KeyInit>::new_from_slice(key).expect("HMAC-SHA256 accepts keys of any size");
    mac.update(message);
    let digest = mac.finalize().into_bytes();
    encode_lower_hex(digest.as_slice())
}

/// Hashes an analytics detail payload with a CSPRNG daily salt via `HMAC-SHA256`.
#[must_use]
pub fn hash_with_salt_hex(salt_hex: &str, value: &str) -> String {
    hmac_sha256_hex_with_hmac(salt_hex.as_bytes(), value.as_bytes())
}

fn encode_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn jittered_backoff(base: Duration, attempt: u32) -> Duration {
    let shift = attempt.min(6);
    let exp_ms = base.as_millis().saturating_mul(1u128 << shift).min(2_000) as u64;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()));
    let mut seed =
        nanos ^ (u64::from(std::process::id()) << 16) ^ u64::from(attempt.wrapping_add(1));
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    let jitter_window = (exp_ms / 2).max(1);
    let jitter_ms = seed % jitter_window;
    Duration::from_millis(exp_ms.saturating_add(jitter_ms))
}

fn write_daily_salt(db: &Database, day_key: &str, salt: &str) -> StoreResult<()> {
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(DAILY_SALTS_TABLE)?;
        table.insert(day_key, salt)?;
    }
    write_txn.commit()?;
    Ok(())
}

fn read_daily_salt(db: &Database, day_key: &str) -> StoreResult<Option<String>> {
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(DAILY_SALTS_TABLE) {
        Ok(t) => t,
        Err(TableError::TableDoesNotExist(_)) => return Ok(None),
        Err(err) => return Err(StoreError::from(err)),
    };
    Ok(table.get(day_key)?.map(|guard| guard.value().to_string()))
}

fn get_or_create_daily_salt_tx(db: &Database, day_key: &str) -> StoreResult<String> {
    if let Some(existing) = read_daily_salt(db, day_key)? {
        return Ok(existing);
    }
    let candidate = generate_daily_salt_hex()?;
    let write_txn = db.begin_write()?;
    let chosen = {
        let mut table = write_txn.open_table(DAILY_SALTS_TABLE)?;
        if let Some(existing) = table.get(day_key)? {
            existing.value().to_string()
        } else {
            table.insert(day_key, candidate.as_str())?;
            candidate
        }
    };
    write_txn.commit()?;
    Ok(chosen)
}

fn write_events(db: &Database, events: &[AnalyticsEvent]) -> StoreResult<Vec<u64>> {
    if events.is_empty() {
        return Ok(Vec::new());
    }

    let write_txn = db.begin_write()?;
    let mut assigned = Vec::with_capacity(events.len());
    {
        let mut table = write_txn.open_table(EVENTS_TABLE)?;
        let mut next_id = table
            .last()?
            .map_or(1, |(last_key, _)| last_key.value().saturating_add(1));
        for event in events {
            let encoded = serde_json::to_string(event)?;
            table.insert(next_id, encoded.as_str())?;
            assigned.push(next_id);
            next_id = next_id.saturating_add(1);
        }
    }
    write_txn.commit()?;
    Ok(assigned)
}

fn query_summary(db: &Database, since_epoch_secs: u64) -> StoreResult<EventsSummary> {
    let mut summary = EventsSummary {
        since_epoch_secs,
        total_events: 0,
        by_action: BTreeMap::new(),
        by_kind: BTreeMap::new(),
    };

    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(EVENTS_TABLE) {
        Ok(t) => t,
        Err(TableError::TableDoesNotExist(_)) => return Ok(summary),
        Err(err) => return Err(StoreError::from(err)),
    };

    for entry in table.iter()? {
        let (_, value_guard) = entry?;
        let Ok(event) = serde_json::from_str::<AnalyticsEvent>(value_guard.value()) else {
            continue;
        };
        if event.ts_epoch_secs < since_epoch_secs {
            continue;
        }
        let weight = event.count.unwrap_or(1);
        summary.total_events = summary.total_events.saturating_add(weight);
        *summary.by_action.entry(event.action).or_insert(0) += weight;
        *summary.by_kind.entry(event.kind).or_insert(0) += weight;
    }

    Ok(summary)
}

#[derive(Deserialize)]
struct LegacySpoolEvent {
    ts_epoch_s: u64,
    event: String,
    #[serde(default)]
    domain: Option<String>,
    #[serde(default)]
    detail_hash: Option<String>,
}

/// Parses a single NDJSON analytics spool line into an [`AnalyticsEvent`].
///
/// Accepts both canonical [`AnalyticsEvent`] JSON (`ts_epoch_secs`, `action`, `kind`) and legacy
/// CLI spool JSON (`ts_epoch_s`, `event`, `domain`, `detail_hash`) so valid CLI events are never
/// silently skipped or deleted when draining into `analytics.redb`.
#[must_use]
pub fn parse_spool_event_line(line: &str) -> Option<AnalyticsEvent> {
    if let Ok(event) = serde_json::from_str::<AnalyticsEvent>(line) {
        return Some(event);
    }
    let legacy = serde_json::from_str::<LegacySpoolEvent>(line).ok()?;
    Some(AnalyticsEvent {
        ts_epoch_secs: legacy.ts_epoch_s,
        action: legacy.event,
        kind: legacy.domain.unwrap_or_else(|| "cli".to_string()),
        outcome: legacy.detail_hash.map(|_| "hashed".to_string()),
        duration_ms: None,
        count: Some(1),
    })
}

fn drain_spool_into_db(db: &Database, spool_path: &Path) -> StoreResult<DrainReport> {
    let content = match std::fs::read_to_string(spool_path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(DrainReport::default()),
        Err(err) => return Err(StoreError::Io(err)),
    };

    let mut events = Vec::new();
    let mut skipped_malformed: u64 = 0;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        match parse_spool_event_line(line) {
            Some(event) => events.push(event),
            None => skipped_malformed = skipped_malformed.saturating_add(1),
        }
    }

    let inserted = write_events(db, &events)?.len() as u64;

    // Remove the spool only after the redb write transaction has committed.
    match std::fs::remove_file(spool_path) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => return Err(StoreError::Io(err)),
    }

    Ok(DrainReport {
        inserted,
        skipped_malformed,
    })
}

fn prune_and_compact(db: &mut Arc<Database>, cutoff_epoch_secs: u64) -> StoreResult<PruneReport> {
    let mut deleted: u64 = 0;
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(EVENTS_TABLE)?;
        let mut expired_keys = Vec::new();
        for entry in table.iter()? {
            let (key_guard, value_guard) = entry?;
            if let Ok(event) = serde_json::from_str::<AnalyticsEvent>(value_guard.value())
                && event.ts_epoch_secs < cutoff_epoch_secs
            {
                expired_keys.push(key_guard.value());
            }
        }
        for key in expired_keys {
            if table.remove(key)?.is_some() {
                deleted = deleted.saturating_add(1);
            }
        }
    }
    write_txn.commit()?;

    let compacted = match Arc::get_mut(db) {
        Some(inner) => inner.compact()?,
        None => false,
    };

    Ok(PruneReport { deleted, compacted })
}

fn write_quota_bucket(db: &Database, bucket: &QuotaBucket) -> StoreResult<()> {
    let encoded = serde_json::to_string(bucket)?;
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(QUOTA_BUCKETS_TABLE)?;
        table.insert(bucket.key.as_str(), encoded.as_str())?;
    }
    write_txn.commit()?;
    Ok(())
}

fn read_quota_bucket(db: &Database, bucket_key: &str) -> StoreResult<Option<QuotaBucket>> {
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(QUOTA_BUCKETS_TABLE) {
        Ok(t) => t,
        Err(TableError::TableDoesNotExist(_)) => return Ok(None),
        Err(err) => return Err(StoreError::from(err)),
    };
    let Some(guard) = table.get(bucket_key)? else {
        return Ok(None);
    };
    let bucket = serde_json::from_str::<QuotaBucket>(guard.value())?;
    Ok(Some(bucket))
}

fn read_all_quota_buckets(db: &Database) -> StoreResult<Vec<QuotaBucket>> {
    let read_txn = db.begin_read()?;
    let table = match read_txn.open_table(QUOTA_BUCKETS_TABLE) {
        Ok(t) => t,
        Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
        Err(err) => return Err(StoreError::from(err)),
    };
    let mut out = Vec::new();
    for entry in table.iter()? {
        let (_, value_guard) = entry?;
        let bucket = serde_json::from_str::<QuotaBucket>(value_guard.value())?;
        out.push(bucket);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csprng_daily_salt_and_hmac_match_rfc4231() {
        let s1 = generate_daily_salt_hex().expect("salt 1");
        let s2 = generate_daily_salt_hex().expect("salt 2");
        assert_eq!(s1.len(), 64);
        assert_eq!(s2.len(), 64);
        assert_ne!(s1, s2, "CSPRNG daily salts must be unique");

        // RFC 4231 Test Case 2.
        let mac = hmac_sha256_hex_with_hmac(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            mac,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn parse_spool_event_line_accepts_canonical_and_legacy_formats() {
        let canonical = r#"{"ts_epoch_secs":1735689600,"action":"search","kind":"web","day_utc":"2025-01-01","detail_hash":"abcd"}"#;
        let parsed = parse_spool_event_line(canonical).expect("canonical event must parse");
        assert_eq!(parsed.ts_epoch_secs, 1_735_689_600);
        assert_eq!(parsed.action, "search");
        assert_eq!(parsed.kind, "web");

        let legacy = r#"{"ts_epoch_s":1735689601,"day_utc":"2025-01-01","event":"fetch","domain":"docs","detail_hash":"ef01"}"#;
        let parsed_legacy = parse_spool_event_line(legacy).expect("legacy event must parse");
        assert_eq!(parsed_legacy.ts_epoch_secs, 1_735_689_601);
        assert_eq!(parsed_legacy.action, "fetch");
        assert_eq!(parsed_legacy.kind, "docs");
        assert_eq!(parsed_legacy.outcome.as_deref(), Some("hashed"));
        assert_eq!(parsed_legacy.count, Some(1));

        assert!(parse_spool_event_line("{not valid json").is_none());
    }

    #[test]
    fn lock_io_error_recognizes_windows_sharing_violations() {
        for code in [5, 32, 33] {
            let err = std::io::Error::from_raw_os_error(code);
            assert!(is_lock_io_error(&err), "raw OS error {code} must be lock");
        }
    }

    #[tokio::test]
    async fn get_or_create_daily_salt_persists_per_day() {
        let dir = std::env::temp_dir().join(format!("bs_store_salt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let handle = RedbActorHandle::open_dir(&dir).await.expect("open store");
        let d1a = handle
            .get_or_create_daily_salt("2026-12-29")
            .await
            .expect("create d1");
        let d1b = handle
            .get_or_create_daily_salt("2026-12-29")
            .await
            .expect("get d1");
        let d2 = handle
            .get_or_create_daily_salt("2026-12-30")
            .await
            .expect("create d2");
        assert_eq!(d1a.len(), 64);
        assert_eq!(d1a, d1b);
        assert_ne!(d1a, d2);
        handle.shutdown().await.expect("shutdown");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn open_readonly_if_exists_creates_zero_files_when_absent() {
        let dir = std::env::temp_dir().join(format!("bs_store_absent_ro_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!dir.exists());

        let analytics = open_readonly_if_exists(dir.join(ANALYTICS_DB_FILENAME))
            .await
            .expect("readonly analytics open on absent path");
        assert!(analytics.is_none());
        assert!(!dir.exists(), "must not create dir or analytics.redb");

        let quota = open_readonly_if_exists(dir.join(QUOTA_LEDGER_DB_FILENAME))
            .await
            .expect("readonly quota open on absent path");
        assert!(quota.is_none());
        assert!(!dir.exists(), "must not create dir or quota_ledger.redb");
    }

    #[tokio::test]
    async fn prune_old_events_90_day_ttl_and_compact() {
        let dir = std::env::temp_dir().join(format!("bs_store_prune_90d_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let handle = RedbActorHandle::open_dir(&dir).await.expect("open store");

        let now = 1_800_000_000u64;
        let cutoff = now - DEFAULT_EVENT_TTL_SECS;

        let mut events = Vec::new();
        for i in 0..16u64 {
            events.push(AnalyticsEvent {
                ts_epoch_secs: cutoff - 1 - i,
                action: format!("expired_action_{i}"),
                kind: "cli".to_string(),
                outcome: Some("ok".to_string()),
                duration_ms: Some(42),
                count: Some(1),
            });
        }
        // Boundary event exactly at cutoff must be retained.
        events.push(AnalyticsEvent {
            ts_epoch_secs: cutoff,
            action: "boundary_keep".to_string(),
            kind: "cli".to_string(),
            outcome: Some("ok".to_string()),
            duration_ms: Some(10),
            count: Some(1),
        });
        events.push(AnalyticsEvent {
            ts_epoch_secs: now,
            action: "fresh_keep".to_string(),
            kind: "mcp".to_string(),
            outcome: Some("ok".to_string()),
            duration_ms: Some(5),
            count: Some(2),
        });

        let ids = handle.record_events(events).await.expect("record batch");
        assert_eq!(ids.len(), 18);

        let report = handle
            .prune_old_events(cutoff)
            .await
            .expect("prune + compact");
        assert_eq!(report.deleted, 16);

        let summary = handle.query_events_summary(0).await.expect("summary");
        assert_eq!(summary.total_events, 3);
        assert_eq!(summary.by_action.get("boundary_keep"), Some(&1));
        assert_eq!(summary.by_action.get("fresh_keep"), Some(&2));
        assert_eq!(summary.by_action.get("expired_action_0"), None);

        handle.shutdown().await.expect("shutdown");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
