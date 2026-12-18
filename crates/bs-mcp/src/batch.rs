#![forbid(unsafe_code)]
//! FastSH-style heterogeneous DAG `batch` runner for MCP and `bs batch`.
//!
//! Executes up to [`MAX_BATCH_STEPS`] heterogeneous tool steps concurrently as a
//! topological DAG with `$prev.<id>` output substitution, per-host rate-limit
//! safety, partial-failure resilience, and optional `--compact` output.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::{Mutex, Semaphore};
use tokio::task::JoinSet;
use url::Url;

use crate::cache::PageCache;
use crate::tools::{McpMode, McpServices, execute_leaf_tool};

/// Maximum number of steps accepted in a single `batch` DAG invocation.
pub const MAX_BATCH_STEPS: usize = 32;

/// Default maximum concurrent steps across distinct hosts.
pub const DEFAULT_BATCH_CONCURRENCY: usize = 8;

/// Maximum concurrent requests allowed to any single target host.
pub const MAX_CONCURRENT_PER_HOST: usize = 2;

/// Minimum spacing between consecutive requests to the same host (ms).
const PER_HOST_SPACING: Duration = Duration::from_millis(50);

/// Maximum characters per step output in `--compact` mode.
const COMPACT_PREVIEW_CHARS: usize = 320;

/// Single step in a [`BatchRequest`] DAG.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStep {
    /// Unique step identifier (auto-assigned as `step_<idx>` when empty/omitted).
    #[serde(default)]
    pub id: String,
    /// Tool name (`search`, `fetch`, `extract`, `map`, `fetch_batch`, `search_batch`).
    pub tool: String,
    /// JSON arguments object passed to the tool.
    #[serde(default)]
    pub args: Map<String, Value>,
    /// Explicit step IDs that must finish before this step runs.
    #[serde(default)]
    pub depends_on: Vec<String>,
}

/// Request payload for [`run_batch`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchRequest {
    /// Ordered list of heterogeneous DAG steps (`1..=MAX_BATCH_STEPS`).
    pub steps: Vec<BatchStep>,
    /// Emit condensed `--compact` output.
    #[serde(default)]
    pub compact: bool,
    /// Maximum concurrent steps (`1..=16`, default `8`).
    #[serde(default = "default_concurrency")]
    pub max_concurrency: usize,
}

fn default_concurrency() -> usize {
    DEFAULT_BATCH_CONCURRENCY
}

/// Execution status of a single [`BatchStepResult`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BatchStepStatus {
    /// Step executed and succeeded.
    Ok,
    /// Step executed and returned an error.
    Failed,
    /// Step was skipped because an upstream dependency failed or was skipped.
    Skipped,
}

/// Result for one step in a [`BatchOutcome`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchStepResult {
    /// Step identifier.
    pub id: String,
    /// Tool name.
    pub tool: String,
    /// Final execution status.
    pub status: BatchStepStatus,
    /// Tool text output on success.
    pub output: Option<String>,
    /// Error or skip reason on failure/skip.
    pub error: Option<String>,
    /// Wall-clock duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Aggregated result of executing a [`BatchRequest`] DAG.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchOutcome {
    /// Per-step results in original submission order.
    pub steps: Vec<BatchStepResult>,
    /// Count of steps with [`BatchStepStatus::Ok`].
    pub succeeded: usize,
    /// Count of steps with [`BatchStepStatus::Failed`].
    pub failed: usize,
    /// Count of steps with [`BatchStepStatus::Skipped`].
    pub skipped: usize,
    /// Total wall-clock duration in milliseconds.
    pub total_ms: u64,
}

impl BatchOutcome {
    /// Formats the batch outcome as human-readable or `--compact` text.
    #[must_use]
    pub fn format_text(&self, compact: bool) -> String {
        if compact {
            let mut lines = Vec::with_capacity(self.steps.len() + 1);
            for step in &self.steps {
                let status = match step.status {
                    BatchStepStatus::Ok => "ok",
                    BatchStepStatus::Failed => "err",
                    BatchStepStatus::Skipped => "skip",
                };
                let body = match (&step.output, &step.error) {
                    (Some(out), _) => clip_compact(out, COMPACT_PREVIEW_CHARS),
                    (None, Some(err)) => clip_compact(err, COMPACT_PREVIEW_CHARS),
                    (None, None) => String::new(),
                };
                lines.push(format!(
                    "[{}] {} ({} {}ms): {}",
                    step.id, step.tool, status, step.elapsed_ms, body
                ));
            }
            lines.push(format!(
                "batch: {} ok, {} failed, {} skipped ({}ms)",
                self.succeeded, self.failed, self.skipped, self.total_ms
            ));
            return lines.join("\n");
        }

        let mut sections = Vec::with_capacity(self.steps.len() + 1);
        for step in &self.steps {
            let status = match step.status {
                BatchStepStatus::Ok => "ok",
                BatchStepStatus::Failed => "error",
                BatchStepStatus::Skipped => "skipped",
            };
            let body = match (&step.output, &step.error) {
                (Some(out), _) => out.clone(),
                (None, Some(err)) => format!("[{status}] {err}"),
                (None, None) => format!("[{status}]"),
            };
            sections.push(format!(
                "## [{}] {} ({}, {}ms)\n\n{}",
                step.id, step.tool, status, step.elapsed_ms, body
            ));
        }
        sections.push(format!(
            "Summary: {} succeeded, {} failed, {} skipped ({}ms)",
            self.succeeded, self.failed, self.skipped, self.total_ms
        ));
        sections.join("\n\n---\n\n")
    }
}

fn clip_compact(raw: &str, max_chars: usize) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Per-host concurrency and spacing guard to prevent rate-limit bursts.
#[derive(Debug, Default)]
struct HostRateLimiter {
    hosts: Mutex<HashMap<String, Arc<HostSlot>>>,
}

#[derive(Debug)]
struct HostSlot {
    semaphore: Arc<Semaphore>,
    last_started: Mutex<Option<Instant>>,
}

impl HostRateLimiter {
    async fn acquire(&self, key: &str, max_concurrent: usize) -> tokio::sync::OwnedSemaphorePermit {
        let slot = {
            let mut guard = self.hosts.lock().await;
            Arc::clone(guard.entry(key.to_string()).or_insert_with(|| {
                Arc::new(HostSlot {
                    semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
                    last_started: Mutex::new(None),
                })
            }))
        };
        let permit = Arc::clone(&slot.semaphore)
            .acquire_owned()
            .await
            .expect("host semaphore closed");
        {
            let mut last = slot.last_started.lock().await;
            if let Some(prev) = *last {
                let elapsed = prev.elapsed();
                if elapsed < PER_HOST_SPACING {
                    tokio::time::sleep(PER_HOST_SPACING - elapsed).await;
                }
            }
            *last = Some(Instant::now());
        }
        permit
    }
}

#[derive(Debug, Clone)]
struct NormalizedStep {
    idx: usize,
    id: String,
    tool: String,
    args: Map<String, Value>,
    deps: Vec<usize>,
}

/// Parses and validates a [`BatchRequest`] from MCP tool `arguments`.
pub fn parse_batch_request(args: &Map<String, Value>) -> Result<BatchRequest, String> {
    let raw_steps = args
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| "steps must be a non-empty array of batch step objects".to_string())?;
    let mut steps = Vec::with_capacity(raw_steps.len());
    for item in raw_steps {
        let step: BatchStep =
            serde_json::from_value(item.clone()).map_err(|e| format!("invalid batch step: {e}"))?;
        steps.push(step);
    }
    let compact = args
        .get("compact")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_concurrency = args
        .get("max_concurrency")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(DEFAULT_BATCH_CONCURRENCY);
    Ok(BatchRequest {
        steps,
        compact,
        max_concurrency,
    })
}

/// Executes a [`BatchRequest`] DAG and returns the structured [`BatchOutcome`].
pub async fn run_batch(
    req: BatchRequest,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
) -> Result<BatchOutcome, String> {
    run_batch_with_roots(req, services, cache, no_fallbacks, &[]).await
}

/// Executes a [`BatchRequest`] DAG with `allow_local_roots` for `local` steps.
pub async fn run_batch_with_roots(
    req: BatchRequest,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[PathBuf],
) -> Result<BatchOutcome, String> {
    let started = Instant::now();
    let normalized = validate_and_build_dag(req.steps)?;
    let step_count = normalized.len();

    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); step_count];
    let mut in_degree: Vec<usize> = vec![0; step_count];
    for step in &normalized {
        in_degree[step.idx] = step.deps.len();
        for &dep in &step.deps {
            dependents[dep].push(step.idx);
        }
    }

    let concurrency = req.max_concurrency.clamp(1, 16);
    let global_sem = Arc::new(Semaphore::new(concurrency));
    let host_limiter = Arc::new(HostRateLimiter::default());

    let mut results: Vec<Option<BatchStepResult>> = vec![None; step_count];
    let mut outputs_by_id: HashMap<String, String> = HashMap::new();
    let mut failed_or_skipped: HashSet<usize> = HashSet::new();

    let mut ready: VecDeque<usize> = (0..step_count).filter(|&i| in_degree[i] == 0).collect();
    let mut join_set: JoinSet<(usize, BatchStepResult)> = JoinSet::new();

    loop {
        while let Some(idx) = ready.pop_front() {
            let step = &normalized[idx];
            if let Some(&bad_dep) = step.deps.iter().find(|d| failed_or_skipped.contains(d)) {
                let dep_id = &normalized[bad_dep].id;
                failed_or_skipped.insert(idx);
                results[idx] = Some(BatchStepResult {
                    id: step.id.clone(),
                    tool: step.tool.clone(),
                    status: BatchStepStatus::Skipped,
                    output: None,
                    error: Some(format!("dependency '{dep_id}' did not succeed")),
                    elapsed_ms: 0,
                });
                for &child in &dependents[idx] {
                    in_degree[child] -= 1;
                    if in_degree[child] == 0 {
                        ready.push_back(child);
                    }
                }
                continue;
            }

            let resolved_args = resolve_args(&step.args, &outputs_by_id)?;
            let step_id = step.id.clone();
            let tool = step.tool.clone();
            let svc = services.clone();
            let cache_clone = cache.clone();
            let sem = Arc::clone(&global_sem);
            let limiter = Arc::clone(&host_limiter);
            let local_roots = allow_local_roots.to_vec();

            join_set.spawn(async move {
                let _global_permit = sem.acquire_owned().await.expect("batch semaphore closed");
                let (host_key, host_cap) = rate_limit_key(&tool, &resolved_args);
                let _host_permit = match host_key {
                    Some(k) => Some(limiter.acquire(&k, host_cap).await),
                    None => None,
                };

                let t0 = Instant::now();
                let exec_res = execute_leaf_tool(
                    &tool,
                    &resolved_args,
                    &svc,
                    &cache_clone,
                    McpMode::Full,
                    true,
                    no_fallbacks,
                    true,
                    &local_roots,
                )
                .await;
                let elapsed_ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);

                let res = match exec_res {
                    Ok(out) => BatchStepResult {
                        id: step_id,
                        tool,
                        status: BatchStepStatus::Ok,
                        output: Some(out),
                        error: None,
                        elapsed_ms,
                    },
                    Err(err) => BatchStepResult {
                        id: step_id,
                        tool,
                        status: BatchStepStatus::Failed,
                        output: None,
                        error: Some(err),
                        elapsed_ms,
                    },
                };
                (idx, res)
            });
        }

        let Some(joined) = join_set.join_next().await else {
            break;
        };
        let (idx, res) = joined.map_err(|e| format!("batch task panicked: {e}"))?;
        if res.status == BatchStepStatus::Ok {
            if let Some(out) = &res.output {
                outputs_by_id.insert(res.id.clone(), out.clone());
            }
        } else {
            failed_or_skipped.insert(idx);
        }
        results[idx] = Some(res);

        for &child in &dependents[idx] {
            in_degree[child] -= 1;
            if in_degree[child] == 0 {
                ready.push_back(child);
            }
        }
    }

    let final_steps: Vec<BatchStepResult> = results.into_iter().flatten().collect();
    let succeeded = final_steps
        .iter()
        .filter(|s| s.status == BatchStepStatus::Ok)
        .count();
    let failed = final_steps
        .iter()
        .filter(|s| s.status == BatchStepStatus::Failed)
        .count();
    let skipped = final_steps
        .iter()
        .filter(|s| s.status == BatchStepStatus::Skipped)
        .count();
    let total_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(BatchOutcome {
        steps: final_steps,
        succeeded,
        failed,
        skipped,
        total_ms,
    })
}

fn validate_and_build_dag(steps: Vec<BatchStep>) -> Result<Vec<NormalizedStep>, String> {
    if steps.is_empty() {
        return Err("steps must not be empty".to_string());
    }
    if steps.len() > MAX_BATCH_STEPS {
        return Err(format!(
            "steps exceeds maximum of {MAX_BATCH_STEPS} per batch"
        ));
    }

    let mut id_to_idx: HashMap<String, usize> = HashMap::with_capacity(steps.len());
    let mut ids: Vec<String> = Vec::with_capacity(steps.len());
    for (idx, step) in steps.iter().enumerate() {
        let id = if step.id.trim().is_empty() {
            format!("step_{idx}")
        } else {
            step.id.trim().to_string()
        };
        if !is_valid_step_id(&id) {
            return Err(format!("invalid step id '{id}': expected [A-Za-z0-9_-]+"));
        }
        if id_to_idx.insert(id.clone(), idx).is_some() {
            return Err(format!("duplicate step id '{id}'"));
        }
        ids.push(id);
    }

    let mut normalized = Vec::with_capacity(steps.len());
    for (idx, step) in steps.into_iter().enumerate() {
        let tool = step.tool.trim().to_ascii_lowercase().replace('-', "_");
        if tool == "batch" {
            return Err(format!(
                "step '{}' cannot invoke 'batch' recursively",
                ids[idx]
            ));
        }
        if !matches!(
            tool.as_str(),
            "search"
                | "fetch"
                | "extract"
                | "map"
                | "fetch_batch"
                | "search_batch"
                | "news"
                | "reddit"
                | "youtube"
                | "doomscroll"
                | "intent"
                | "media"
                | "papers"
                | "startups"
                | "maps"
                | "social"
                | "git"
                | "design"
                | "audit"
                | "local"
        ) {
            return Err(format!(
                "step '{}' references unknown tool '{}'",
                ids[idx], step.tool
            ));
        }

        let mut dep_indices = HashSet::new();
        for dep in &step.depends_on {
            let dep_id = dep.trim();
            let &dep_idx = id_to_idx
                .get(dep_id)
                .ok_or_else(|| format!("step '{}' depends_on unknown step '{dep_id}'", ids[idx]))?;
            if dep_idx == idx {
                return Err(format!("step '{}' cannot depend on itself", ids[idx]));
            }
            dep_indices.insert(dep_idx);
        }

        let mut refs = Vec::new();
        collect_prev_refs_in_map(&step.args, &mut refs);
        for ref_id in refs {
            let &dep_idx = id_to_idx.get(&ref_id).ok_or_else(|| {
                format!("step '{}' references unknown '$prev.{ref_id}'", ids[idx])
            })?;
            if dep_idx == idx {
                return Err(format!(
                    "step '{}' cannot reference itself via '$prev.{ref_id}'",
                    ids[idx]
                ));
            }
            dep_indices.insert(dep_idx);
        }

        let mut deps: Vec<usize> = dep_indices.into_iter().collect();
        deps.sort_unstable();
        normalized.push(NormalizedStep {
            idx,
            id: ids[idx].clone(),
            tool,
            args: step.args,
            deps,
        });
    }

    // Kahn's topological cycle check.
    let n = normalized.len();
    let mut in_deg = vec![0usize; n];
    let mut children = vec![Vec::new(); n];
    for s in &normalized {
        in_deg[s.idx] = s.deps.len();
        for &d in &s.deps {
            children[d].push(s.idx);
        }
    }
    let mut queue: VecDeque<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
    let mut visited = 0usize;
    while let Some(u) = queue.pop_front() {
        visited += 1;
        for &v in &children[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                queue.push_back(v);
            }
        }
    }
    if visited != n {
        return Err("batch DAG contains a dependency cycle".to_string());
    }

    Ok(normalized)
}

fn is_valid_step_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn rate_limit_key(tool: &str, args: &Map<String, Value>) -> (Option<String>, usize) {
    match tool {
        "search" | "search_batch" => (Some("__search__".to_string()), 1),
        "fetch" | "extract" | "map" | "design" | "audit" => {
            let host = args
                .get("url")
                .and_then(Value::as_str)
                .and_then(|u| Url::parse(u.trim()).ok())
                .and_then(|u| u.host_str().map(str::to_ascii_lowercase));
            (host, MAX_CONCURRENT_PER_HOST)
        }
        "fetch_batch" => {
            let host = args
                .get("urls")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .and_then(|u| Url::parse(u.trim()).ok())
                .and_then(|u| u.host_str().map(str::to_ascii_lowercase));
            (host, MAX_CONCURRENT_PER_HOST)
        }
        _ => (None, MAX_CONCURRENT_PER_HOST),
    }
}

fn collect_prev_refs_in_map(map: &Map<String, Value>, out: &mut Vec<String>) {
    for val in map.values() {
        collect_prev_refs_in_value(val, out);
    }
}

fn collect_prev_refs_in_value(val: &Value, out: &mut Vec<String>) {
    match val {
        Value::String(s) => scan_prev_refs(s, out),
        Value::Array(arr) => {
            for item in arr {
                collect_prev_refs_in_value(item, out);
            }
        }
        Value::Object(obj) => collect_prev_refs_in_map(obj, out),
        _ => {}
    }
}

fn scan_prev_refs(s: &str, out: &mut Vec<String>) {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if s[i..].starts_with("$prev.") {
                let start = i + "$prev.".len();
                let end = scan_id_end(bytes, start);
                if end > start {
                    out.push(s[start..end].to_string());
                    i = end;
                    continue;
                }
            } else if s[i..].starts_with("${prev.") {
                let start = i + "${prev.".len();
                let end = scan_id_end(bytes, start);
                if end > start {
                    out.push(s[start..end].to_string());
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn scan_id_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
            end += 1;
        } else {
            break;
        }
    }
    end
}

fn resolve_args(
    args: &Map<String, Value>,
    outputs: &HashMap<String, String>,
) -> Result<Map<String, Value>, String> {
    let mut resolved = Map::with_capacity(args.len());
    for (k, v) in args {
        resolved.insert(k.clone(), resolve_value(v, outputs)?);
    }
    Ok(resolved)
}

fn resolve_value(val: &Value, outputs: &HashMap<String, String>) -> Result<Value, String> {
    match val {
        Value::String(s) => resolve_string(s, outputs),
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(resolve_value(item, outputs)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(obj) => Ok(Value::Object(resolve_args(obj, outputs)?)),
        other => Ok(other.clone()),
    }
}

fn resolve_string(s: &str, outputs: &HashMap<String, String>) -> Result<Value, String> {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("$prev.").or_else(|| {
        trimmed
            .strip_prefix("${prev.")
            .and_then(|r| r.strip_suffix('}'))
    }) && let Some((id, field)) = rest.split_once('.')
        && is_valid_step_id(id)
        && field == "urls"
    {
        let raw = outputs
            .get(id)
            .ok_or_else(|| format!("missing output for step '{id}'"))?;
        let urls: Vec<Value> = extract_urls(raw).into_iter().map(Value::String).collect();
        return Ok(Value::Array(urls));
    }

    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' {
            if s[i..].starts_with("$prev.") {
                let start = i + "$prev.".len();
                let end = scan_id_end(bytes, start);
                if end > start {
                    let id = &s[start..end];
                    let raw = outputs
                        .get(id)
                        .ok_or_else(|| format!("missing output for step '{id}'"))?;
                    let (replacement, next_i) = apply_field_suffix(s, end, raw, false)?;
                    out.push_str(&replacement);
                    i = next_i;
                    continue;
                }
            } else if s[i..].starts_with("${prev.") {
                let start = i + "${prev.".len();
                let end = scan_id_end(bytes, start);
                if end > start {
                    let id = &s[start..end];
                    let raw = outputs
                        .get(id)
                        .ok_or_else(|| format!("missing output for step '{id}'"))?;
                    let (replacement, next_i) = apply_field_suffix(s, end, raw, true)?;
                    out.push_str(&replacement);
                    i = next_i;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(Value::String(out))
}

fn apply_field_suffix(
    s: &str,
    id_end: usize,
    raw: &str,
    braced: bool,
) -> Result<(String, usize), String> {
    let after_id = &s[id_end..];
    if let Some(rest) = after_id.strip_prefix(".first_url") {
        let next = if braced {
            rest.strip_prefix('}')
                .ok_or_else(|| "unclosed ${prev...} placeholder".to_string())?;
            id_end + ".first_url}".len()
        } else {
            id_end + ".first_url".len()
        };
        let url = extract_urls(raw)
            .into_iter()
            .next()
            .ok_or_else(|| "no URL found in upstream step output".to_string())?;
        return Ok((url, next));
    }
    if let Some(rest) = after_id.strip_prefix(".url") {
        let next = if braced {
            rest.strip_prefix('}')
                .ok_or_else(|| "unclosed ${prev...} placeholder".to_string())?;
            id_end + ".url}".len()
        } else {
            id_end + ".url".len()
        };
        let url = extract_urls(raw)
            .into_iter()
            .next()
            .ok_or_else(|| "no URL found in upstream step output".to_string())?;
        return Ok((url, next));
    }
    if braced {
        let next = if after_id.starts_with('}') {
            id_end + 1
        } else {
            return Err("unclosed ${prev...} placeholder".to_string());
        };
        return Ok((raw.to_string(), next));
    }
    Ok((raw.to_string(), id_end))
}

fn extract_urls(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| {
            matches!(
                c,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';'
            )
        });
        if (cleaned.starts_with("http://") || cleaned.starts_with("https://"))
            && Url::parse(cleaned).is_ok()
            && seen.insert(cleaned.to_string())
        {
            urls.push(cleaned.to_string());
        }
    }
    urls
}
