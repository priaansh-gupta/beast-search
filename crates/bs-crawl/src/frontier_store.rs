//! Pure-Rust `redb` ACID persistence backend for [`crate::frontier::Frontier`].

use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use bs_core::error::{BeastError, Result};
use redb::{Database, Durability, ReadableTable, ReadableTableMetadata, TableDefinition};

use crate::frontier::FrontierEntry;

const SEEN_TABLE: TableDefinition<'static, [u8; 32], u8> = TableDefinition::new("seen_urls");
const QUEUE_TABLE: TableDefinition<'static, u64, &'static str> =
    TableDefinition::new("frontier_queue");
const INFLIGHT_TABLE: TableDefinition<'static, [u8; 32], &'static str> =
    TableDefinition::new("inflight_urls");
const EXPORTED_TABLE: TableDefinition<'static, [u8; 32], u64> =
    TableDefinition::new("exported_items");
const META_TABLE: TableDefinition<'static, &'static str, u64> = TableDefinition::new("crawl_meta");

const META_NEXT_SEQ: &str = "next_seq";
const META_COMPLETED: &str = "completed";

#[derive(Debug, Clone)]
pub(crate) struct QueuedItem {
    pub(crate) seq: Option<u64>,
    pub(crate) entry: FrontierEntry,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn map_redb_err(context: &str, err: impl std::fmt::Display) -> BeastError {
    BeastError::Io(std::io::Error::other(format!("{context}: {err}")))
}

fn clear_table<K: redb::Key + 'static, V: redb::Value + 'static>(
    table: &mut redb::Table<'_, K, V>,
    label: &str,
) -> Result<()> {
    while table
        .pop_first()
        .map_err(|e| map_redb_err(&format!("clear {label}"), e))?
        .is_some()
    {}
    Ok(())
}

pub(crate) struct RedbFrontierStore {
    db: Database,
    next_seq: AtomicU64,
}

impl RedbFrontierStore {
    pub(crate) fn open(crawldir: &Path) -> Result<(Self, bool)> {
        std::fs::create_dir_all(crawldir)?;
        let db_path = crawldir.join("frontier.redb");
        let db = Database::create(&db_path).map_err(|e| map_redb_err("open frontier.redb", e))?;

        let mut resumed = false;
        let mut next_seq = 1_u64;

        let tx = db
            .begin_write()
            .map_err(|e| map_redb_err("begin frontier init tx", e))?;
        {
            let mut seen = tx
                .open_table(SEEN_TABLE)
                .map_err(|e| map_redb_err("open seen table", e))?;
            let mut queue = tx
                .open_table(QUEUE_TABLE)
                .map_err(|e| map_redb_err("open queue table", e))?;
            let mut inflight = tx
                .open_table(INFLIGHT_TABLE)
                .map_err(|e| map_redb_err("open inflight table", e))?;
            let mut exported = tx
                .open_table(EXPORTED_TABLE)
                .map_err(|e| map_redb_err("open exported table", e))?;
            let mut meta = tx
                .open_table(META_TABLE)
                .map_err(|e| map_redb_err("open meta table", e))?;

            let was_completed = meta
                .get(META_COMPLETED)
                .map_err(|e| map_redb_err("read completed flag", e))?
                .is_some_and(|g| g.value() == 1);

            if was_completed {
                clear_table(&mut seen, "seen")?;
                clear_table(&mut queue, "queue")?;
                clear_table(&mut inflight, "inflight")?;
                clear_table(&mut exported, "exported")?;
                meta.insert(META_NEXT_SEQ, 1_u64)
                    .map_err(|e| map_redb_err("reset next_seq", e))?;
            } else {
                next_seq = meta
                    .get(META_NEXT_SEQ)
                    .map_err(|e| map_redb_err("read next_seq", e))?
                    .map_or(1, |g| g.value());

                let mut recovered = Vec::new();
                for item in inflight
                    .iter()
                    .map_err(|e| map_redb_err("iterate inflight", e))?
                {
                    let (key, val) = item.map_err(|e| map_redb_err("read inflight row", e))?;
                    let hash = key.value();
                    let already_exported = exported
                        .get(&hash)
                        .map_err(|e| map_redb_err("check exported", e))?
                        .is_some();
                    if !already_exported {
                        recovered.push(val.value().to_owned());
                    }
                }
                clear_table(&mut inflight, "inflight")?;

                for raw in recovered {
                    let seq = next_seq;
                    next_seq = next_seq.saturating_add(1);
                    queue
                        .insert(seq, raw.as_str())
                        .map_err(|e| map_redb_err("requeue inflight", e))?;
                }

                let has_queue = !queue
                    .is_empty()
                    .map_err(|e| map_redb_err("check queue empty", e))?;
                let has_exported = !exported
                    .is_empty()
                    .map_err(|e| map_redb_err("check exported empty", e))?;
                let has_seen = !seen
                    .is_empty()
                    .map_err(|e| map_redb_err("check seen empty", e))?;
                resumed = has_queue || has_exported || has_seen;
            }

            meta.insert(META_COMPLETED, 0_u64)
                .map_err(|e| map_redb_err("clear completed flag", e))?;
            meta.insert(META_NEXT_SEQ, next_seq)
                .map_err(|e| map_redb_err("persist next_seq", e))?;
        }
        tx.commit()
            .map_err(|e| map_redb_err("commit frontier init tx", e))?;

        Ok((
            Self {
                db,
                next_seq: AtomicU64::new(next_seq),
            },
            resumed,
        ))
    }

    pub(crate) fn load_batch(
        &self,
        min_seq_exclusive: u64,
        limit: usize,
    ) -> Result<Vec<QueuedItem>> {
        let tx = self
            .db
            .begin_read()
            .map_err(|e| map_redb_err("begin queue read tx", e))?;
        let table = tx
            .open_table(QUEUE_TABLE)
            .map_err(|e| map_redb_err("open queue read table", e))?;

        let mut items = Vec::new();
        let mut corrupt_seqs = Vec::new();
        let start = min_seq_exclusive.saturating_add(1);
        for row in table
            .range(start..)
            .map_err(|e| map_redb_err("range queue table", e))?
        {
            if items.len() >= limit {
                break;
            }
            let (k, v) = row.map_err(|e| map_redb_err("read queue row", e))?;
            let seq = k.value();
            if let Ok(entry) = serde_json::from_str::<FrontierEntry>(v.value()) {
                items.push(QueuedItem {
                    seq: Some(seq),
                    entry,
                });
            } else {
                corrupt_seqs.push(seq);
            }
        }
        drop(table);
        drop(tx);

        if !corrupt_seqs.is_empty() {
            let mut wtx = self
                .db
                .begin_write()
                .map_err(|e| map_redb_err("begin corrupt queue cleanup tx", e))?;
            wtx.set_durability(Durability::None);
            {
                let mut q = wtx
                    .open_table(QUEUE_TABLE)
                    .map_err(|e| map_redb_err("open queue cleanup table", e))?;
                for seq in corrupt_seqs {
                    let _ = q.remove(seq);
                }
            }
            wtx.commit()
                .map_err(|e| map_redb_err("commit corrupt queue cleanup tx", e))?;
        }
        Ok(items)
    }

    pub(crate) fn queue_len(&self) -> Result<usize> {
        let tx = self
            .db
            .begin_read()
            .map_err(|e| map_redb_err("begin queue len tx", e))?;
        let table = tx
            .open_table(QUEUE_TABLE)
            .map_err(|e| map_redb_err("open queue len table", e))?;
        Ok(table
            .len()
            .map_err(|e| map_redb_err("len queue table", e))? as usize)
    }

    /// Lock-free MVCC read of the earliest queued [`FrontierEntry`] without
    /// acquiring a write transaction or modifying queue state.
    pub(crate) fn peek_next(&self) -> Result<Option<FrontierEntry>> {
        let tx = self
            .db
            .begin_read()
            .map_err(|e| map_redb_err("begin peek read tx", e))?;
        let table = tx
            .open_table(QUEUE_TABLE)
            .map_err(|e| map_redb_err("open queue peek table", e))?;
        let Some(first) = table
            .first()
            .map_err(|e| map_redb_err("first queue row", e))?
        else {
            return Ok(None);
        };
        let entry = serde_json::from_str::<FrontierEntry>(first.1.value()).ok();
        Ok(entry)
    }

    /// Lock-free MVCC snapshot of frontier table counts (`queue`, `seen`,
    /// `inflight`, `exported`) using a single read transaction.
    pub(crate) fn peek_counts(&self) -> Result<(usize, usize, usize, usize)> {
        let tx = self
            .db
            .begin_read()
            .map_err(|e| map_redb_err("begin peek counts tx", e))?;
        let queue_len = tx
            .open_table(QUEUE_TABLE)
            .map_err(|e| map_redb_err("open queue counts table", e))?
            .len()
            .map_err(|e| map_redb_err("len queue counts", e))? as usize;
        let seen_len = tx
            .open_table(SEEN_TABLE)
            .map_err(|e| map_redb_err("open seen counts table", e))?
            .len()
            .map_err(|e| map_redb_err("len seen counts", e))? as usize;
        let inflight_len =
            tx.open_table(INFLIGHT_TABLE)
                .map_err(|e| map_redb_err("open inflight counts table", e))?
                .len()
                .map_err(|e| map_redb_err("len inflight counts", e))? as usize;
        let exported_len =
            tx.open_table(EXPORTED_TABLE)
                .map_err(|e| map_redb_err("open exported counts table", e))?
                .len()
                .map_err(|e| map_redb_err("len exported counts", e))? as usize;
        Ok((queue_len, seen_len, inflight_len, exported_len))
    }

    pub(crate) fn enqueue_batch(
        &self,
        candidates: Vec<FrontierEntry>,
    ) -> Result<(Vec<QueuedItem>, usize)> {
        if candidates.is_empty() {
            return Ok((Vec::new(), 0));
        }

        let mut tx = self
            .db
            .begin_write()
            .map_err(|e| map_redb_err("begin enqueue tx", e))?;
        tx.set_durability(Durability::None);

        let mut queued = Vec::new();
        let mut duplicates = 0_usize;
        {
            let mut seen = tx
                .open_table(SEEN_TABLE)
                .map_err(|e| map_redb_err("open seen table", e))?;
            let mut queue = tx
                .open_table(QUEUE_TABLE)
                .map_err(|e| map_redb_err("open queue table", e))?;
            let mut meta = tx
                .open_table(META_TABLE)
                .map_err(|e| map_redb_err("open meta table", e))?;

            for entry in candidates {
                if !entry.dont_filter
                    && seen
                        .get(&entry.idempotency_key)
                        .map_err(|e| map_redb_err("lookup seen", e))?
                        .is_some()
                {
                    duplicates += 1;
                    continue;
                }
                seen.insert(&entry.idempotency_key, 0_u8)
                    .map_err(|e| map_redb_err("insert seen", e))?;
                let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
                let json = serde_json::to_string(&entry)
                    .map_err(|e| map_redb_err("serialize frontier entry", e))?;
                queue
                    .insert(seq, json.as_str())
                    .map_err(|e| map_redb_err("insert queue", e))?;
                queued.push(QueuedItem {
                    seq: Some(seq),
                    entry,
                });
            }

            meta.insert(META_NEXT_SEQ, self.next_seq.load(Ordering::Relaxed))
                .map_err(|e| map_redb_err("update next_seq", e))?;
        }
        tx.commit()
            .map_err(|e| map_redb_err("commit enqueue tx", e))?;
        Ok((queued, duplicates))
    }

    pub(crate) fn mark_inflight(&self, seq: u64, entry: &FrontierEntry) -> Result<()> {
        let mut tx = self
            .db
            .begin_write()
            .map_err(|e| map_redb_err("begin inflight tx", e))?;
        tx.set_durability(Durability::None);
        {
            let mut queue = tx
                .open_table(QUEUE_TABLE)
                .map_err(|e| map_redb_err("open queue table", e))?;
            let mut inflight = tx
                .open_table(INFLIGHT_TABLE)
                .map_err(|e| map_redb_err("open inflight table", e))?;
            queue
                .remove(seq)
                .map_err(|e| map_redb_err("remove queued seq", e))?;
            let json =
                serde_json::to_string(entry).map_err(|e| map_redb_err("serialize inflight", e))?;
            inflight
                .insert(&entry.idempotency_key, json.as_str())
                .map_err(|e| map_redb_err("insert inflight", e))?;
        }
        tx.commit()
            .map_err(|e| map_redb_err("commit inflight tx", e))?;
        Ok(())
    }

    pub(crate) fn finish_entry(
        &self,
        idempotency_key: &[u8; 32],
        record_export: bool,
    ) -> Result<bool> {
        let mut tx = self
            .db
            .begin_write()
            .map_err(|e| map_redb_err("begin finish tx", e))?;
        tx.set_durability(Durability::None);

        let newly_exported = {
            let mut inflight = tx
                .open_table(INFLIGHT_TABLE)
                .map_err(|e| map_redb_err("open inflight table", e))?;
            let mut exported = tx
                .open_table(EXPORTED_TABLE)
                .map_err(|e| map_redb_err("open exported table", e))?;

            inflight
                .remove(idempotency_key)
                .map_err(|e| map_redb_err("remove inflight", e))?;

            if record_export {
                let already = exported
                    .get(idempotency_key)
                    .map_err(|e| map_redb_err("lookup exported", e))?
                    .is_some();
                if already {
                    false
                } else {
                    exported
                        .insert(idempotency_key, now_millis())
                        .map_err(|e| map_redb_err("insert exported", e))?;
                    true
                }
            } else {
                false
            }
        };
        tx.commit()
            .map_err(|e| map_redb_err("commit finish tx", e))?;
        Ok(newly_exported)
    }

    pub(crate) fn is_exported(&self, idempotency_key: &[u8; 32]) -> Result<bool> {
        let tx = self
            .db
            .begin_read()
            .map_err(|e| map_redb_err("begin exported read tx", e))?;
        let table = tx
            .open_table(EXPORTED_TABLE)
            .map_err(|e| map_redb_err("open exported read table", e))?;
        Ok(table
            .get(idempotency_key)
            .map_err(|e| map_redb_err("get exported", e))?
            .is_some())
    }

    pub(crate) fn flush_sync(&self, mark_completed: bool) -> Result<()> {
        let mut tx = self
            .db
            .begin_write()
            .map_err(|e| map_redb_err("begin sync tx", e))?;
        tx.set_durability(Durability::Immediate);
        {
            let mut meta = tx
                .open_table(META_TABLE)
                .map_err(|e| map_redb_err("open meta sync table", e))?;
            meta.insert(META_COMPLETED, u64::from(mark_completed))
                .map_err(|e| map_redb_err("write completed flag", e))?;
            meta.insert(META_NEXT_SEQ, self.next_seq.load(Ordering::Relaxed))
                .map_err(|e| map_redb_err("write next_seq", e))?;
        }
        tx.commit().map_err(|e| map_redb_err("commit sync tx", e))?;
        Ok(())
    }
}
