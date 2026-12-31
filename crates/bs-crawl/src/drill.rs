//! Multi-level row drill-down merge helpers (`--drill`).
//!
//! Enforces `MAX_DRILL_DEPTH = 2`, reports link-count preflight before fetching,
//! prefix-merges detail fields (`detail:<field>` / `detail2:<field>`), supports
//! row-1 preview mode, and flags columns empty in `>70%` of rows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Maximum supported drill-down nesting depth.
pub const MAX_DRILL_DEPTH: usize = 2;

/// Summary produced before following detail links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrillPreflight {
    /// Total parent rows inspected.
    pub total_rows: usize,
    /// Rows with a followable detail link.
    pub linked_rows: usize,
    /// Human-readable preflight summary.
    pub message: String,
}

/// Computes how many rows expose a followable HTTP/HTTPS link under `link_column`.
#[must_use]
pub fn drill_preflight(rows: &[BTreeMap<String, String>], link_column: &str) -> DrillPreflight {
    let linked_rows = rows
        .iter()
        .filter(|r| {
            r.get(link_column)
                .is_some_and(|u| u.starts_with("https://") || u.starts_with("http://"))
        })
        .count();
    let total_rows = rows.len();
    DrillPreflight {
        total_rows,
        linked_rows,
        message: format!("{linked_rows} of {total_rows} rows have followable detail links"),
    }
}

/// Returns the flat column prefix for a given 1-indexed drill level.
#[must_use]
pub fn drill_prefix(depth: usize) -> &'static str {
    if depth <= 1 { "detail:" } else { "detail2:" }
}

/// Merges extracted detail fields into a parent row using `detail:` / `detail2:` prefixes.
pub fn merge_drill_fields(
    row: &mut BTreeMap<String, String>,
    depth: usize,
    fields: &BTreeMap<String, String>,
) {
    let clamped = depth.clamp(1, MAX_DRILL_DEPTH);
    let prefix = drill_prefix(clamped);
    for (k, v) in fields {
        row.insert(format!("{prefix}{k}"), v.clone());
    }
}

/// Records a non-fatal per-row drill failure without aborting the batch.
pub fn record_drill_error(row: &mut BTreeMap<String, String>, depth: usize, err: &str) {
    let prefix = drill_prefix(depth.clamp(1, MAX_DRILL_DEPTH));
    row.insert(format!("{prefix}_error"), err.to_string());
}

/// Computes sparsity warnings for merged columns empty in `>70%` of rows.
#[must_use]
pub fn drill_sparsity_warnings(rows: &[BTreeMap<String, String>]) -> Vec<String> {
    if rows.is_empty() {
        return Vec::new();
    }
    let mut keys = Vec::new();
    for row in rows {
        for k in row.keys() {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
    }
    let total = rows.len() as f64;
    let mut warnings = Vec::new();
    for k in keys {
        let empty = rows
            .iter()
            .filter(|r| r.get(&k).is_none_or(|v| v.trim().is_empty()))
            .count();
        let ratio = (empty as f64) / total;
        if ratio > 0.70 {
            warnings.push(format!(
                "sparse column '{k}': {empty}/{} rows ({:.0}%) empty",
                rows.len(),
                ratio * 100.0
            ));
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drill_preflight_merge_and_sparsity_work() {
        let mut rows = vec![
            BTreeMap::from([
                ("title".to_string(), "A".to_string()),
                ("url".to_string(), "https://example.com/a".to_string()),
            ]),
            BTreeMap::from([
                ("title".to_string(), "B".to_string()),
                ("url".to_string(), String::new()),
            ]),
            BTreeMap::from([
                ("title".to_string(), "C".to_string()),
                ("url".to_string(), "https://example.com/c".to_string()),
            ]),
            BTreeMap::from([
                ("title".to_string(), "D".to_string()),
                ("url".to_string(), "https://example.com/d".to_string()),
            ]),
        ];
        let pre = drill_preflight(&rows, "url");
        assert_eq!(pre.linked_rows, 3);
        assert_eq!(pre.total_rows, 4);
        assert!(pre.message.contains("3 of 4 rows"));

        let detail = BTreeMap::from([("price".to_string(), "$99".to_string())]);
        merge_drill_fields(&mut rows[0], 1, &detail);
        assert_eq!(rows[0].get("detail:price").map(String::as_str), Some("$99"));
        merge_drill_fields(
            &mut rows[0],
            2,
            &BTreeMap::from([("sku".to_string(), "X1".to_string())]),
        );
        assert_eq!(rows[0].get("detail2:sku").map(String::as_str), Some("X1"));
        record_drill_error(&mut rows[1], 1, "timeout");
        assert_eq!(
            rows[1].get("detail:_error").map(String::as_str),
            Some("timeout")
        );

        let warnings = drill_sparsity_warnings(&rows);
        assert!(warnings.iter().any(|w| w.contains("detail:price")));
    }
}
