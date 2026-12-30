#![forbid(unsafe_code)]
//! Offline async integration tests for the single-writer `redb` actor (`bs_core::store`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use bs_core::store::{
    ANALYTICS_DB_FILENAME, AnalyticsEvent, DEFAULT_EVENT_TTL_SECS, QUOTA_LEDGER_DB_FILENAME,
    QuotaBucket, RedbActorHandle, open_readonly_if_exists,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bs_core_redb_actor_{label}_{}_{}",
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn sample_event(ts_epoch_secs: u64, action: &str, kind: &str) -> AnalyticsEvent {
    AnalyticsEvent {
        ts_epoch_secs,
        action: action.to_string(),
        kind: kind.to_string(),
        outcome: Some("ok".to_string()),
        duration_ms: Some(12),
        count: None,
    }
}

#[tokio::test]
async fn open_readonly_if_exists_creates_zero_files_when_missing() {
    let root = unique_temp_dir("missing_ro");
    let nested_dir = root.join("never_created");
    let db_path = nested_dir.join(ANALYTICS_DB_FILENAME);

    let opened = open_readonly_if_exists(&db_path)
        .await
        .expect("missing DB should not error");
    assert!(opened.is_none());
    assert!(!db_path.exists());
    assert!(!nested_dir.exists());
    assert!(!root.exists());
}

#[tokio::test]
async fn concurrent_writes_across_analytics_and_quota_ledger() {
    let dir = unique_temp_dir("concurrent");
    let handle = RedbActorHandle::open_dir(&dir)
        .await
        .expect("open actor handle");

    let mut tasks = Vec::new();
    for idx in 0..16u64 {
        let h = handle.clone();
        tasks.push(tokio::spawn(async move {
            let day = format!("2026-12-{:02}", (idx % 28) + 1);
            let salt = format!("salt-{idx}");
            h.set_daily_salt(day, salt).await.expect("set daily salt");

            h.record_event(sample_event(1_700_000_000 + idx, "search", "cli"))
                .await
                .expect("record event");

            let bucket = QuotaBucket {
                key: format!("provider:{idx}"),
                remaining: 100 - idx,
                limit: 100,
                reset_epoch_secs: 1_700_003_600,
                updated_epoch_secs: 1_700_000_000 + idx,
            };
            h.put_quota_bucket(bucket).await.expect("put quota bucket");
        }));
    }

    for task in tasks {
        task.await.expect("join concurrent writer task");
    }

    let salt = handle
        .get_daily_salt("2026-12-01")
        .await
        .expect("get daily salt");
    assert_eq!(salt.as_deref(), Some("salt-0"));

    let summary = handle
        .query_events_summary(1_700_000_000)
        .await
        .expect("query summary");
    assert_eq!(summary.total_events, 16);
    assert_eq!(summary.by_action.get("search"), Some(&16));
    assert_eq!(summary.by_kind.get("cli"), Some(&16));

    let bucket = handle
        .get_quota_bucket("provider:5")
        .await
        .expect("get quota bucket")
        .expect("bucket exists");
    assert_eq!(bucket.remaining, 95);
    assert_eq!(bucket.limit, 100);

    let all_buckets = handle
        .list_quota_buckets()
        .await
        .expect("list quota buckets");
    assert_eq!(all_buckets.len(), 16);

    handle.shutdown().await.expect("shutdown actor");

    // Verify read-only reopen reads persisted state.
    let analytics_ro = open_readonly_if_exists(dir.join(ANALYTICS_DB_FILENAME))
        .await
        .expect("reopen analytics readonly")
        .expect("analytics db exists");
    let ro_summary = analytics_ro
        .query_events_summary(1_700_000_008)
        .await
        .expect("ro summary");
    assert_eq!(ro_summary.total_events, 8);

    let quota_ro = open_readonly_if_exists(dir.join(QUOTA_LEDGER_DB_FILENAME))
        .await
        .expect("reopen quota readonly")
        .expect("quota db exists");
    let ro_bucket = quota_ro
        .get_quota_bucket("provider:0")
        .await
        .expect("ro bucket")
        .expect("provider:0 exists");
    assert_eq!(ro_bucket.remaining, 100);

    drop(analytics_ro);
    drop(quota_ro);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn drain_ndjson_spool_imports_valid_events_and_cleans_up() {
    let dir = unique_temp_dir("spool");
    let handle = RedbActorHandle::open_dir(&dir)
        .await
        .expect("open actor handle");

    let missing_spool = dir.join("missing.ndjson");
    let missing_report = handle
        .drain_ndjson_spool(&missing_spool)
        .await
        .expect("missing spool should succeed as no-op");
    assert_eq!(missing_report.inserted, 0);
    assert_eq!(missing_report.skipped_malformed, 0);

    let spool_path = dir.join("cli_events.ndjson");
    let lines = [
        serde_json::to_string(&sample_event(1_700_000_010, "search", "cli")).expect("json"),
        "{not valid json".to_string(),
        String::new(),
        serde_json::to_string(&sample_event(1_700_000_020, "fetch", "mcp")).expect("json"),
    ];
    std::fs::write(&spool_path, format!("{}\n", lines.join("\n"))).expect("write spool file");

    let report = handle
        .drain_ndjson_spool(&spool_path)
        .await
        .expect("drain spool");
    assert_eq!(report.inserted, 2);
    assert_eq!(report.skipped_malformed, 1);
    assert!(
        !spool_path.exists(),
        "spool file should be removed after commit"
    );

    let summary = handle
        .query_events_summary(1_700_000_000)
        .await
        .expect("query summary");
    assert_eq!(summary.total_events, 2);
    assert_eq!(summary.by_action.get("search"), Some(&1));
    assert_eq!(summary.by_action.get("fetch"), Some(&1));
    assert_eq!(summary.by_kind.get("cli"), Some(&1));
    assert_eq!(summary.by_kind.get("mcp"), Some(&1));

    handle.shutdown().await.expect("shutdown actor");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn prune_old_events_respects_90_day_ttl_and_compacts() {
    let dir = unique_temp_dir("prune");
    let handle = RedbActorHandle::open_dir(&dir)
        .await
        .expect("open actor handle");

    let now = 1_750_000_000u64;
    let cutoff = now - DEFAULT_EVENT_TTL_SECS;

    let mut events = Vec::new();
    for idx in 0..40u64 {
        events.push(sample_event(cutoff - 100 - idx, "search", "expired"));
    }
    for idx in 0..10u64 {
        events.push(sample_event(cutoff + idx, "fetch", "recent"));
    }
    handle
        .record_events(events)
        .await
        .expect("record mixed-age events");

    let report = handle
        .prune_old_events(cutoff)
        .await
        .expect("prune and compact");
    assert_eq!(report.deleted, 40);

    let summary = handle
        .query_events_summary(0)
        .await
        .expect("query summary after prune");
    assert_eq!(summary.total_events, 10);
    assert_eq!(summary.by_kind.get("expired"), None);
    assert_eq!(summary.by_kind.get("recent"), Some(&10));

    handle.shutdown().await.expect("shutdown actor");
    let _ = std::fs::remove_dir_all(&dir);
}
