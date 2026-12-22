#![forbid(unsafe_code)]
//! Deterministic FIPS 180-4 SHA-256 rug-pull pinning for skills and MCP schemas.
//!
//! Reuses [`bs_core::sha256_hex`] to fingerprint `SKILL.md`, script/source files,
//! and canonicalized MCP `tools/list` JSON schemas so silent post-install edits
//! (rug pulls) are immediately surfaced as structured drift reports.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use bs_core::{BeastError, Result, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Input file captured into a [`PinSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinFileEntry {
    /// Forward-slash normalized path relative to the skill root.
    pub path: String,
    /// Raw file bytes.
    pub bytes: Vec<u8>,
}

/// Deterministic SHA-256 snapshot of a skill package and/or MCP tool schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinSnapshot {
    /// Identifier for the pinned skill or MCP server (e.g. `owner/repo` or directory name).
    pub skill_id: String,
    /// Combined SHA-256 hex digest over all pinned files and MCP schema entries.
    pub snapshot_hash: String,
    /// Per-file SHA-256 hex digests, sorted by normalized relative path.
    pub files: BTreeMap<String, String>,
    /// Optional SHA-256 hex digest of the canonicalized MCP `tools/list` schema JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_schema_hash: Option<String>,
    /// Per-tool SHA-256 hex digests keyed by tool name (from canonicalized tool JSON).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mcp_tools: BTreeMap<String, String>,
}

/// Drift report produced by comparing a current [`PinSnapshot`] against a saved baseline pin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinDrift {
    /// Identifier of the compared skill or MCP server.
    pub skill_id: String,
    /// Baseline snapshot digest.
    pub baseline_hash: String,
    /// Current snapshot digest.
    pub current_hash: String,
    /// `true` when files and MCP schema match the baseline exactly.
    pub unchanged: bool,
    /// Relative paths present in current snapshot but absent from baseline.
    pub added_files: Vec<String>,
    /// Relative paths present in baseline but absent from current snapshot.
    pub removed_files: Vec<String>,
    /// Relative paths whose SHA-256 digest changed between baseline and current.
    pub modified_files: Vec<String>,
    /// `true` when the overall canonical MCP schema hash changed.
    pub schema_changed: bool,
    /// MCP tool names added since baseline.
    pub added_tools: Vec<String>,
    /// MCP tool names removed since baseline.
    pub removed_tools: Vec<String>,
    /// MCP tool names whose canonical schema/description changed since baseline.
    pub modified_tools: Vec<String>,
    /// Concise human-readable summary of drift.
    pub summary: String,
}

/// Computes a deterministic [`PinSnapshot`] from raw files and an optional MCP `tools/list` JSON value.
#[must_use]
pub fn compute_snapshot(
    skill_id: impl Into<String>,
    files: &[PinFileEntry],
    mcp_schema: Option<&Value>,
) -> PinSnapshot {
    let skill_id = skill_id.into();
    let mut file_hashes = BTreeMap::new();
    for entry in files {
        let norm = normalize_rel_path(&entry.path);
        if norm.is_empty() {
            continue;
        }
        file_hashes.insert(norm, sha256_hex(&entry.bytes));
    }

    let (mcp_schema_hash, mcp_tools) = match mcp_schema {
        Some(value) => fingerprint_mcp_schema(value),
        None => (None, BTreeMap::new()),
    };

    let mut aggregate = String::new();
    for (path, digest) in &file_hashes {
        aggregate.push_str("file:");
        aggregate.push_str(path);
        aggregate.push(':');
        aggregate.push_str(digest);
        aggregate.push('\n');
    }
    if let Some(ref schema_hash) = mcp_schema_hash {
        aggregate.push_str("mcp_schema:");
        aggregate.push_str(schema_hash);
        aggregate.push('\n');
    }
    for (tool_name, digest) in &mcp_tools {
        aggregate.push_str("mcp_tool:");
        aggregate.push_str(tool_name);
        aggregate.push(':');
        aggregate.push_str(digest);
        aggregate.push('\n');
    }

    let snapshot_hash = sha256_hex(aggregate.as_bytes());
    PinSnapshot {
        skill_id,
        snapshot_hash,
        files: file_hashes,
        mcp_schema_hash,
        mcp_tools,
    }
}

/// Computes a deterministic [`PinSnapshot`] from `(path, content)` text pairs.
#[must_use]
pub fn compute_snapshot_from_text(
    skill_id: impl Into<String>,
    files: &[(&str, &str)],
    mcp_schema: Option<&Value>,
) -> PinSnapshot {
    let entries: Vec<PinFileEntry> = files
        .iter()
        .map(|(path, content)| PinFileEntry {
            path: (*path).to_string(),
            bytes: content.as_bytes().to_vec(),
        })
        .collect();
    compute_snapshot(skill_id, &entries, mcp_schema)
}

/// Compares `current` against a saved `baseline` pin and returns a structured [`PinDrift`].
#[must_use]
pub fn compare_snapshots(baseline: &PinSnapshot, current: &PinSnapshot) -> PinDrift {
    let (added_files, removed_files, modified_files) = diff_maps(&baseline.files, &current.files);
    let (added_tools, removed_tools, modified_tools) =
        diff_maps(&baseline.mcp_tools, &current.mcp_tools);
    let schema_changed = baseline.mcp_schema_hash != current.mcp_schema_hash;

    let unchanged = added_files.is_empty()
        && removed_files.is_empty()
        && modified_files.is_empty()
        && !schema_changed
        && added_tools.is_empty()
        && removed_tools.is_empty()
        && modified_tools.is_empty()
        && baseline.snapshot_hash == current.snapshot_hash;

    let summary = if unchanged {
        format!("pin unchanged ({})", short_hash(&current.snapshot_hash))
    } else {
        let mut parts = Vec::new();
        if !added_files.is_empty() {
            parts.push(format!("+{} file(s)", added_files.len()));
        }
        if !removed_files.is_empty() {
            parts.push(format!("-{} file(s)", removed_files.len()));
        }
        if !modified_files.is_empty() {
            parts.push(format!("~{} file(s)", modified_files.len()));
        }
        if schema_changed {
            parts.push("MCP schema changed".to_string());
        }
        if !added_tools.is_empty() {
            parts.push(format!("+{} tool(s)", added_tools.len()));
        }
        if !removed_tools.is_empty() {
            parts.push(format!("-{} tool(s)", removed_tools.len()));
        }
        if !modified_tools.is_empty() {
            parts.push(format!("~{} tool(s)", modified_tools.len()));
        }
        format!(
            "pin drift detected ({} -> {}): {}",
            short_hash(&baseline.snapshot_hash),
            short_hash(&current.snapshot_hash),
            parts.join(", ")
        )
    };

    PinDrift {
        skill_id: current.skill_id.clone(),
        baseline_hash: baseline.snapshot_hash.clone(),
        current_hash: current.snapshot_hash.clone(),
        unchanged,
        added_files,
        removed_files,
        modified_files,
        schema_changed,
        added_tools,
        removed_tools,
        modified_tools,
        summary,
    }
}

/// Saves a [`PinSnapshot`] as pretty-printed JSON to `path`.
pub fn save_pin_file(path: &Path, snapshot: &PinSnapshot) -> Result<()> {
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|e| BeastError::Config(format!("failed to serialize pin snapshot: {e}")))?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, json)?;
    Ok(())
}

/// Loads a [`PinSnapshot`] from a JSON file at `path`.
pub fn load_pin_file(path: &Path) -> Result<PinSnapshot> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str(&raw)
        .map_err(|e| BeastError::Config(format!("invalid pin file {}: {e}", path.display())))
}

/// Canonicalizes JSON so object keys are sorted deterministically regardless of source order.
#[must_use]
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if let Ok(encoded) = serde_json::to_string(key) {
                    out.push_str(&encoded);
                }
                out.push(':');
                write_canonical(&map[*key], out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        other => {
            if let Ok(encoded) = serde_json::to_string(other) {
                out.push_str(&encoded);
            }
        }
    }
}

fn fingerprint_mcp_schema(value: &Value) -> (Option<String>, BTreeMap<String, String>) {
    let canonical = canonical_json(value);
    let schema_hash = sha256_hex(canonical.as_bytes());
    let mut tools = BTreeMap::new();

    // Support both `{ "tools": [...] }` (MCP tools/list) and raw `[...]`.
    let tool_array = value
        .get("tools")
        .and_then(Value::as_array)
        .or_else(|| value.as_array());

    if let Some(items) = tool_array {
        for item in items {
            if let Some(name) = item.get("name").and_then(Value::as_str) {
                let tool_canonical = canonical_json(item);
                tools.insert(name.to_string(), sha256_hex(tool_canonical.as_bytes()));
            }
        }
    }

    (Some(schema_hash), tools)
}

fn diff_maps(
    baseline: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let keys: BTreeSet<&String> = baseline.keys().chain(current.keys()).collect();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();

    for key in keys {
        match (baseline.get(key), current.get(key)) {
            (None, Some(_)) => added.push(key.clone()),
            (Some(_), None) => removed.push(key.clone()),
            (Some(old), Some(new)) if old != new => modified.push(key.clone()),
            _ => {}
        }
    }

    (added, removed, modified)
}

fn normalize_rel_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    normalized
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string()
}

fn short_hash(hash: &str) -> &str {
    hash.get(..12).unwrap_or(hash)
}
