//! `redb`-backed link graph, 25-line power-iteration PageRank, and AIMD politeness.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::Duration,
};

use bs_core::{BeastError, Result};
use redb::{Database, ReadableTable, TableDefinition};

const EDGES_TABLE: TableDefinition<&str, &str> = TableDefinition::new("link_edges");

/// AIMD (Additive Increase / Multiplicative Decrease) politeness controller.
#[derive(Debug, Clone)]
pub struct AimdPacer {
    /// Current inter-request delay in milliseconds.
    pub delay_ms: u64,
    /// Minimum delay floor in milliseconds.
    pub min_delay_ms: u64,
    /// Maximum delay ceiling in milliseconds.
    pub max_delay_ms: u64,
}

impl Default for AimdPacer {
    fn default() -> Self {
        Self {
            delay_ms: 150,
            min_delay_ms: 50,
            max_delay_ms: 10_000,
        }
    }
}

impl AimdPacer {
    /// Additive decrease in delay (faster crawl) on healthy `2xx` responses.
    pub fn on_success(&mut self) {
        self.delay_ms = self.delay_ms.saturating_sub(25).max(self.min_delay_ms);
    }

    /// Multiplicative increase in delay (backoff) on `429`/`503` or slow responses.
    pub fn on_throttle(&mut self) {
        self.delay_ms = (self.delay_ms.saturating_mul(2)).min(self.max_delay_ms);
    }

    /// Returns the current [`Duration`] to wait before the next request.
    #[must_use]
    pub const fn current_delay(&self) -> Duration {
        Duration::from_millis(self.delay_ms)
    }
}

/// Persists `(source, target)` link edges into `redb` and computes power-iteration PageRank.
pub fn compute_redb_pagerank(
    db_path: &Path,
    edges: &[(String, String)],
) -> Result<BTreeMap<String, f64>> {
    let db = Database::create(db_path)
        .map_err(|e| BeastError::ExtractionFailed(format!("redb open error: {e}")))?;

    let mut grouped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut all_nodes: BTreeSet<String> = BTreeSet::new();
    for (src, dst) in edges {
        all_nodes.insert(src.clone());
        all_nodes.insert(dst.clone());
        grouped.entry(src.clone()).or_default().insert(dst.clone());
    }

    let write_txn = db
        .begin_write()
        .map_err(|e| BeastError::ExtractionFailed(format!("redb write txn error: {e}")))?;
    {
        let mut table = write_txn
            .open_table(EDGES_TABLE)
            .map_err(|e| BeastError::ExtractionFailed(format!("redb open table error: {e}")))?;
        for (src, targets) in &grouped {
            let joined = targets.iter().cloned().collect::<Vec<_>>().join("\n");
            table
                .insert(src.as_str(), joined.as_str())
                .map_err(|e| BeastError::ExtractionFailed(format!("redb insert error: {e}")))?;
        }
    }
    write_txn
        .commit()
        .map_err(|e| BeastError::ExtractionFailed(format!("redb commit error: {e}")))?;

    let read_txn = db
        .begin_read()
        .map_err(|e| BeastError::ExtractionFailed(format!("redb read txn error: {e}")))?;
    let table = read_txn
        .open_table(EDGES_TABLE)
        .map_err(|e| BeastError::ExtractionFailed(format!("redb open read table error: {e}")))?;

    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in table
        .iter()
        .map_err(|e| BeastError::ExtractionFailed(format!("redb iter error: {e}")))?
    {
        let (k, v) =
            entry.map_err(|e| BeastError::ExtractionFailed(format!("redb entry error: {e}")))?;
        let targets = v
            .value()
            .lines()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        adj.insert(k.value().to_string(), targets);
    }

    let nodes: Vec<String> = all_nodes.into_iter().collect();
    Ok(power_iteration_pagerank(&nodes, &adj, 0.85, 25))
}

/// 25-line power-iteration PageRank over an adjacency list.
#[must_use]
pub fn power_iteration_pagerank(
    nodes: &[String],
    adj: &BTreeMap<String, Vec<String>>,
    damping: f64,
    iterations: usize,
) -> BTreeMap<String, f64> {
    let n = nodes.len();
    if n == 0 {
        return BTreeMap::new();
    }
    let idx: BTreeMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut rank = vec![1.0 / n as f64; n];
    for _ in 0..iterations {
        let mut next = vec![(1.0 - damping) / n as f64; n];
        let mut dangling_sum = 0.0;
        for (i, node) in nodes.iter().enumerate() {
            let outs = adj.get(node).map(Vec::as_slice).unwrap_or(&[]);
            if outs.is_empty() {
                dangling_sum += rank[i];
            } else {
                let share = damping * rank[i] / outs.len() as f64;
                for target in outs {
                    if let Some(&j) = idx.get(target.as_str()) {
                        next[j] += share;
                    }
                }
            }
        }
        let dangling_share = damping * dangling_sum / n as f64;
        for v in &mut next {
            *v += dangling_share;
        }
        rank = next;
    }
    nodes.iter().cloned().zip(rank).collect()
}
