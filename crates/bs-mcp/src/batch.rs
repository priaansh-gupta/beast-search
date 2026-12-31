#![forbid(unsafe_code)]
//! FastSH-style heterogeneous DAG `batch` runner for MCP and `bs batch`.
//!
//! Executes up to [`MAX_BATCH_STEPS`] heterogeneous tool steps concurrently as a
//! topological DAG with `$prev.<id>` output substitution, per-host rate-limit
//! safety, partial-failure resilience, and optional `--compact` output.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio::task::JoinSet;
use url::Url;

pub use bs_core::MAX_CONCURRENT_PER_HOST;
use bs_core::compact::delimit_untrusted;
use bs_core::ssrf::redact_url;

use crate::cache::PageCache;
use crate::coerce::{
    check_arg_conflicts, coerce_arguments, normalize_tool_name, parse_params_json_lenient,
    sanitize_error_detail,
};
use crate::protocol::{ActionPolicy, is_external_untrusted_tool};
#[allow(deprecated)]
use crate::tools::{McpServices, execute_leaf_tool};

/// Maximum number of steps accepted in a single `batch` DAG invocation.
pub const MAX_BATCH_STEPS: usize = 32;

/// Default maximum concurrent steps across distinct hosts.
pub const DEFAULT_BATCH_CONCURRENCY: usize = 8;

/// Default total wall-clock timeout for a single `batch` DAG invocation (ms).
pub const BATCH_TOTAL_TIMEOUT_MS: u64 = 120_000;

/// Maximum aggregate bytes retained in `outputs_by_id` for `$prev.<id>` substitution (1 MiB).
pub const MAX_OUTPUTS_BY_ID_BYTES: usize = 1024 * 1024;

/// Minimum spacing between consecutive requests to the same host (ms).
const PER_HOST_SPACING: Duration = Duration::from_millis(50);

/// Maximum characters per step output in `--compact` mode.
const COMPACT_PREVIEW_CHARS: usize = 320;

/// Argument keys blocked from `$prev` substitution for `local` to prevent tainted path access.
const TAINT_BLOCKED_LOCAL_ARGS: &[&str] = &[
    "roots",
    "root",
    "path",
    "paths",
    "props",
    "scan",
    "dir",
    "file",
    "files",
    "all_drives",
    "sessions",
    "allow_local_roots",
    "query",
    "q",
    "search_query",
];

/// Argument keys blocked from `$prev` substitution for `pkg` to prevent tainted manifest reads.
const TAINT_BLOCKED_PKG_ARGS: &[&str] = &["manifest"];

/// Argument keys blocked from `$prev` substitution for `colors` to prevent tainted image reads.
const TAINT_BLOCKED_COLORS_ARGS: &[&str] = &["from_image"];

/// Argument keys blocked from `$prev` substitution for `design` to prevent tainted file reads.
const TAINT_BLOCKED_DESIGN_ARGS: &[&str] = &["lint"];

/// Argument keys blocked from `$prev` substitution for `skill_search` to prevent tainted local inspection.
const TAINT_BLOCKED_SKILL_SEARCH_ARGS: &[&str] = &[
    "target",
    "verify_pin",
    "pin",
    "local_dir",
    "zip",
    "mcp_json",
];

/// Argument keys blocked from `$prev` substitution for `git` to prevent tainted local target access.
const TAINT_BLOCKED_GIT_ARGS: &[&str] = &[
    "target",
    "subpath",
    "url",
    "query",
    "uri",
    "href",
    "link",
    "q",
    "search_query",
];

/// Security-sensitive argument keys blocked from `$prev` substitution across all tools.
const TAINT_BLOCKED_SECURITY_ARGS: &[&str] = &[
    "allow_local_roots",
    "ignore_robots",
    "no_fallbacks",
    "no_auth",
    "cdp_url",
    "allow_actions",
    "deny_actions",
    "policy_profile",
    "wrap_untrusted",
    "auth_token",
    "proxy",
    "proxy_url",
    "tls_verify",
    "insecure",
    "ssrf_bypass",
    "skip_ssrf",
    "follow_redirects",
    "cookie",
    "cookies",
    "headers",
    "authorization",
];

/// Sensitive key names whose values are scrubbed in step error messages.
const SECRET_ERROR_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "x-api-key",
    "api_key",
    "apikey",
    "api-key",
    "access_token",
    "refresh_token",
    "client_secret",
    "private_key",
    "set-cookie",
    "cookie",
    "password",
    "passwd",
    "secret",
    "token",
];

/// Well-known credential prefixes redacted in step error messages.
const SECRET_TOKEN_PREFIXES: &[&str] = &[
    "sk-",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxr-",
    "AKIA",
    "AIza",
    "glpat-",
    "hf_",
];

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
    /// Optional dot-path JSON field projections (e.g. `["items.title", "items.url"]`).
    #[serde(default, deserialize_with = "deserialize_select")]
    pub select: Vec<String>,
}

fn deserialize_select<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Value::deserialize(deserializer)?;
    match val {
        Value::Null => Ok(Vec::new()),
        Value::String(s) => Ok(s
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()),
        Value::Array(arr) => Ok(arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::trim).map(str::to_string))
            .filter(|p| !p.is_empty())
            .collect()),
        _ => Err(serde::de::Error::custom(
            "select must be a string or array of dot-path strings",
        )),
    }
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
    async fn acquire(
        &self,
        key: &str,
        max_concurrent: usize,
    ) -> Result<OwnedSemaphorePermit, String> {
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
            .map_err(|_| "host semaphore closed".to_string())?;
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
        Ok(permit)
    }

    /// Acquires permits for all unique keys in deterministic sorted order to prevent deadlocks.
    async fn acquire_all(
        &self,
        keys: &[(String, usize)],
    ) -> Result<Vec<OwnedSemaphorePermit>, String> {
        let mut deduped: BTreeMap<String, usize> = BTreeMap::new();
        for (key, cap) in keys {
            deduped
                .entry(key.clone())
                .and_modify(|existing| *existing = (*existing).min(*cap))
                .or_insert(*cap);
        }
        let mut permits = Vec::with_capacity(deduped.len());
        for (key, cap) in deduped {
            permits.push(self.acquire(&key, cap).await?);
        }
        Ok(permits)
    }
}

#[derive(Debug, Clone)]
struct NormalizedStep {
    idx: usize,
    id: String,
    tool: String,
    args: Map<String, Value>,
    deps: Vec<usize>,
    select: Vec<String>,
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

/// Executes a [`BatchRequest`] DAG with `allow_local_roots` for `local` steps,
/// enforcing [`ActionPolicy::from_env`].
pub async fn run_batch_with_roots(
    req: BatchRequest,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[PathBuf],
) -> Result<BatchOutcome, String> {
    let policy = ActionPolicy::from_env();
    run_batch_with_policy(
        req,
        services,
        cache,
        no_fallbacks,
        allow_local_roots,
        &policy,
    )
    .await
}

/// Executes a [`BatchRequest`] DAG with `allow_local_roots` and an explicit server [`ActionPolicy`].
pub async fn run_batch_with_policy(
    req: BatchRequest,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[PathBuf],
    policy: &ActionPolicy,
) -> Result<BatchOutcome, String> {
    run_batch_with_policy_and_limits(
        req,
        services,
        cache,
        no_fallbacks,
        allow_local_roots,
        policy,
        Duration::from_millis(BATCH_TOTAL_TIMEOUT_MS),
        MAX_OUTPUTS_BY_ID_BYTES,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_batch_with_policy_and_limits(
    req: BatchRequest,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[PathBuf],
    policy: &ActionPolicy,
    total_timeout: Duration,
    max_outputs_bytes: usize,
) -> Result<BatchOutcome, String> {
    let started = Instant::now();
    let deadline = tokio::time::Instant::now() + total_timeout;
    let (normalized, referenced_ids) = validate_and_build_dag_with_policy(req.steps, policy)?;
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
    let mut outputs_bytes: usize = 0;
    let mut overflowed_outputs: HashSet<String> = HashSet::new();
    let mut failed_or_skipped: HashSet<usize> = HashSet::new();

    let mut ready: Vec<usize> = (0..step_count).filter(|&i| in_degree[i] == 0).collect();
    let mut join_set: JoinSet<(usize, BatchStepResult)> = JoinSet::new();
    let mut timed_out = false;

    loop {
        while let Some(idx) = ready.try_remove(0) {
            let step = &normalized[idx];
            if tokio::time::Instant::now() >= deadline {
                timed_out = true;
                break;
            }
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
                        ready.push(child);
                    }
                }
                continue;
            }

            let resolved_args = match resolve_args_checked(
                &step.tool,
                &step.args,
                &outputs_by_id,
                &overflowed_outputs,
                max_outputs_bytes,
            ) {
                Ok(args) => args,
                Err(err) => {
                    failed_or_skipped.insert(idx);
                    results[idx] = Some(BatchStepResult {
                        id: step.id.clone(),
                        tool: step.tool.clone(),
                        status: BatchStepStatus::Failed,
                        output: None,
                        error: Some(scrub_step_error(&err)),
                        elapsed_ms: 0,
                    });
                    for &child in &dependents[idx] {
                        in_degree[child] -= 1;
                        if in_degree[child] == 0 {
                            ready.push(child);
                        }
                    }
                    continue;
                }
            };

            if let Err(err) = check_step_arg_conflicts(&step.tool, &resolved_args) {
                failed_or_skipped.insert(idx);
                results[idx] = Some(BatchStepResult {
                    id: step.id.clone(),
                    tool: step.tool.clone(),
                    status: BatchStepStatus::Failed,
                    output: None,
                    error: Some(scrub_step_error(&err)),
                    elapsed_ms: 0,
                });
                for &child in &dependents[idx] {
                    in_degree[child] -= 1;
                    if in_degree[child] == 0 {
                        ready.push(child);
                    }
                }
                continue;
            }

            let step_id = step.id.clone();
            let tool = step.tool.clone();
            let select = step.select.clone();
            let wrap_untrusted = resolved_args
                .get("wrap_untrusted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let svc = services.clone();
            let cache_clone = cache.clone();
            let sem = Arc::clone(&global_sem);
            let limiter = Arc::clone(&host_limiter);
            let local_roots = allow_local_roots.to_vec();
            let policy_clone = policy.clone();

            join_set.spawn(async move {
                let Ok(_global_permit) = sem.acquire_owned().await else {
                    return (
                        idx,
                        BatchStepResult {
                            id: step_id,
                            tool,
                            status: BatchStepStatus::Failed,
                            output: None,
                            error: Some("batch semaphore closed".to_string()),
                            elapsed_ms: 0,
                        },
                    );
                };
                if !policy_clone.is_allowed(&tool) {
                    return (
                        idx,
                        BatchStepResult {
                            id: step_id,
                            tool: tool.clone(),
                            status: BatchStepStatus::Failed,
                            output: None,
                            error: Some(scrub_step_error(&format!(
                                "ACTION_DENIED_BY_POLICY: {}",
                                policy_clone.denial_reason(&tool)
                            ))),
                            elapsed_ms: 0,
                        },
                    );
                }
                let host_keys = rate_limit_keys(&tool, &resolved_args);
                let _host_permits = if host_keys.is_empty() {
                    Vec::new()
                } else {
                    match limiter.acquire_all(&host_keys).await {
                        Ok(p) => p,
                        Err(err) => {
                            return (
                                idx,
                                BatchStepResult {
                                    id: step_id,
                                    tool,
                                    status: BatchStepStatus::Failed,
                                    output: None,
                                    error: Some(scrub_step_error(&err)),
                                    elapsed_ms: 0,
                                },
                            );
                        }
                    }
                };

                let t0 = Instant::now();
                // Policy enforcement happens above via `ActionPolicy`; `execute_leaf_tool`
                // still requires the deprecated `McpMode` parameter until `tools.rs` retires it.
                #[allow(deprecated)]
                let exec_res = execute_leaf_tool(
                    &tool,
                    &resolved_args,
                    &svc,
                    &cache_clone,
                    crate::tools::McpMode::Full,
                    true,
                    no_fallbacks,
                    true,
                    &local_roots,
                )
                .await;
                let elapsed_ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);

                let res = match exec_res {
                    Ok(out) => {
                        let projected = if select.is_empty() {
                            out
                        } else {
                            project_json_output(&out, &select)
                        };
                        let scrubbed = scrub_step_output(&projected);
                        let final_output = if wrap_untrusted && is_external_untrusted_tool(&tool) {
                            delimit_untrusted(&tool, &scrubbed)
                        } else {
                            scrubbed
                        };
                        BatchStepResult {
                            id: step_id,
                            tool,
                            status: BatchStepStatus::Ok,
                            output: Some(final_output),
                            error: None,
                            elapsed_ms,
                        }
                    }
                    Err(err) => BatchStepResult {
                        id: step_id,
                        tool,
                        status: BatchStepStatus::Failed,
                        output: None,
                        error: Some(scrub_step_error(&err)),
                        elapsed_ms,
                    },
                };
                (idx, res)
            });
        }

        if timed_out {
            join_set.abort_all();
            break;
        }
        if join_set.is_empty() {
            break;
        }

        let joined = match tokio::time::timeout_at(deadline, join_set.join_next()).await {
            Ok(Some(res)) => res,
            Ok(None) => break,
            Err(_) => {
                timed_out = true;
                join_set.abort_all();
                break;
            }
        };
        let (idx, res) = joined
            .map_err(|e| format!("batch task panicked: {}", scrub_step_error(&e.to_string())))?;
        if res.status == BatchStepStatus::Ok {
            if let Some(out) = &res.output
                && referenced_ids.contains(&res.id)
                && insert_bounded_output(
                    &mut outputs_by_id,
                    &mut outputs_bytes,
                    res.id.clone(),
                    out.clone(),
                    max_outputs_bytes,
                )
                .is_err()
            {
                overflowed_outputs.insert(res.id.clone());
            }
        } else {
            failed_or_skipped.insert(idx);
        }
        results[idx] = Some(res);

        for &child in &dependents[idx] {
            in_degree[child] -= 1;
            if in_degree[child] == 0 {
                ready.push(child);
            }
        }
    }

    if timed_out {
        let msg = format!(
            "batch total timeout ({}ms) exceeded",
            total_timeout.as_millis()
        );
        for (idx, slot) in results.iter_mut().enumerate() {
            if slot.is_none() {
                let step = &normalized[idx];
                *slot = Some(BatchStepResult {
                    id: step.id.clone(),
                    tool: step.tool.clone(),
                    status: BatchStepStatus::Failed,
                    output: None,
                    error: Some(msg.clone()),
                    elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                });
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

fn insert_bounded_output(
    outputs: &mut HashMap<String, String>,
    current_bytes: &mut usize,
    id: String,
    out: String,
    max_bytes: usize,
) -> Result<(), String> {
    let added = out.len();
    let existing = outputs.get(&id).map_or(0, String::len);
    let projected = current_bytes.saturating_sub(existing).saturating_add(added);
    if projected > max_bytes {
        return Err(format!(
            "output for step '{id}' exceeds outputs_by_id cap ({max_bytes} bytes)"
        ));
    }
    *current_bytes = projected;
    outputs.insert(id, out);
    Ok(())
}

fn validate_and_build_dag_with_policy(
    steps: Vec<BatchStep>,
    policy: &ActionPolicy,
) -> Result<(Vec<NormalizedStep>, HashSet<String>), String> {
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
    let mut referenced_ids: HashSet<String> = HashSet::new();
    for (idx, step) in steps.into_iter().enumerate() {
        let tool = normalize_tool_name(&step.tool);
        if tool == "batch" {
            return Err(format!(
                "step '{}' cannot invoke 'batch' recursively",
                ids[idx]
            ));
        }
        if !crate::tools::is_leaf_tool(&tool) {
            return Err(format!(
                "step '{}' references unknown tool '{}'",
                ids[idx], step.tool
            ));
        }
        if !policy.is_allowed(&tool) {
            return Err(format!(
                "ACTION_DENIED_BY_POLICY: {}",
                policy.denial_reason(&tool)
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
        collect_prev_refs_and_check_taint(&tool, &step.args, &mut refs)?;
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
            referenced_ids.insert(ref_id);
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
            select: step.select,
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
    let mut queue: Vec<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
    let mut visited = 0usize;
    while let Some(u) = queue.try_remove(0) {
        visited += 1;
        for &v in &children[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                queue.push(v);
            }
        }
    }
    if visited != n {
        return Err("batch DAG contains a dependency cycle".to_string());
    }

    Ok((normalized, referenced_ids))
}

fn is_valid_step_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_taint_blocked_arg(tool: &str, key: &str) -> bool {
    let norm_tool = normalize_tool_name(tool);
    let norm_key = key.trim().to_ascii_lowercase().replace('-', "_");
    if TAINT_BLOCKED_SECURITY_ARGS.contains(&norm_key.as_str()) {
        return true;
    }
    match norm_tool.as_str() {
        "local" => TAINT_BLOCKED_LOCAL_ARGS.contains(&norm_key.as_str()),
        "pkg" => TAINT_BLOCKED_PKG_ARGS.contains(&norm_key.as_str()),
        "colors" => TAINT_BLOCKED_COLORS_ARGS.contains(&norm_key.as_str()),
        "design" => TAINT_BLOCKED_DESIGN_ARGS.contains(&norm_key.as_str()),
        "skill_search" => TAINT_BLOCKED_SKILL_SEARCH_ARGS.contains(&norm_key.as_str()),
        "git" => TAINT_BLOCKED_GIT_ARGS.contains(&norm_key.as_str()),
        _ => false,
    }
}

fn check_step_arg_conflicts(tool: &str, args: &Map<String, Value>) -> Result<(), String> {
    check_arg_conflicts(tool, args)?;
    let mut merged = Map::new();
    if let Some(params_val) = args.get("params_json")
        && !params_val.is_null()
    {
        let parsed = parse_params_json_lenient(params_val)?;
        check_arg_conflicts(tool, &parsed)?;
        for (k, v) in parsed {
            merged.insert(k, v);
        }
    }
    for (k, v) in args {
        if k != "params_json" && !v.is_null() {
            merged.insert(k.clone(), v.clone());
        }
    }
    let coerced = coerce_arguments(tool, &merged);
    check_arg_conflicts(tool, &coerced)?;
    Ok(())
}

/// Collects all unique rate-limit `(key, max_concurrent)` pairs for a step,
/// ensuring EVERY URL in `fetch_batch` (including CSV/JSON-array strings and
/// `params_json` payloads) and URL aliases on single-URL tools are rate-limited.
fn rate_limit_keys(tool: &str, args: &Map<String, Value>) -> Vec<(String, usize)> {
    let parsed_params = args
        .get("params_json")
        .filter(|v| !v.is_null())
        .and_then(|v| parse_params_json_lenient(v).ok());

    match tool {
        "search" | "search_batch" => vec![("__search__".to_string(), 1)],
        "fetch" | "extract" | "map" | "design" | "audit" => {
            let mut hosts = BTreeSet::new();
            for key in ["url", "uri", "href", "link"] {
                for candidate in [
                    args.get(key),
                    parsed_params.as_ref().and_then(|m| m.get(key)),
                ]
                .into_iter()
                .flatten()
                {
                    if let Some(host) = extract_url_host(candidate) {
                        hosts.insert(host);
                    }
                }
            }
            hosts
                .into_iter()
                .map(|h| (h, MAX_CONCURRENT_PER_HOST))
                .collect()
        }
        "fetch_batch" => {
            let mut hosts = BTreeSet::new();
            for candidate in [
                args.get("urls"),
                parsed_params.as_ref().and_then(|m| m.get("urls")),
            ]
            .into_iter()
            .flatten()
            {
                collect_hosts_from_urls_value(candidate, &mut hosts);
            }
            hosts
                .into_iter()
                .map(|h| (h, MAX_CONCURRENT_PER_HOST))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn collect_hosts_from_urls_value(val: &Value, hosts: &mut BTreeSet<String>) {
    match val {
        Value::Array(arr) => {
            for item in arr {
                if let Some(host) = extract_url_host(item) {
                    hosts.insert(host);
                }
            }
        }
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.starts_with('[')
                && trimmed.ends_with(']')
                && let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(trimmed)
            {
                collect_hosts_from_urls_value(&Value::Array(arr), hosts);
                return;
            }
            for part in trimmed.split(',') {
                if let Some(host) = Url::parse(part.trim())
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                {
                    hosts.insert(host);
                }
            }
        }
        _ => {}
    }
}

fn extract_url_host(val: &Value) -> Option<String> {
    val.as_str()
        .and_then(|u| Url::parse(u.trim()).ok())
        .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
}

fn collect_prev_refs_and_check_taint(
    tool: &str,
    map: &Map<String, Value>,
    out: &mut Vec<String>,
) -> Result<(), String> {
    for (k, val) in map {
        if k == "params_json" && !val.is_null() {
            let parsed = parse_params_json_lenient(val)?;
            collect_prev_refs_and_check_taint(tool, &parsed, out)?;
            continue;
        }
        let mut local_refs = Vec::new();
        collect_prev_refs_in_value(val, &mut local_refs);
        if !local_refs.is_empty() && is_taint_blocked_arg(tool, k) {
            return Err(format!(
                "tainted '$prev' substitution is blocked for '{tool}.{k}'"
            ));
        }
        if let Value::Object(obj) = val {
            collect_prev_refs_and_check_taint(tool, obj, out)?;
        } else if let Value::Array(arr) = val {
            for item in arr {
                collect_prev_refs_and_check_taint_value(tool, item, out)?;
            }
        } else {
            out.extend(local_refs);
        }
    }
    Ok(())
}

fn collect_prev_refs_and_check_taint_value(
    tool: &str,
    val: &Value,
    out: &mut Vec<String>,
) -> Result<(), String> {
    match val {
        Value::Object(obj) => collect_prev_refs_and_check_taint(tool, obj, out),
        Value::Array(arr) => {
            for item in arr {
                collect_prev_refs_and_check_taint_value(tool, item, out)?;
            }
            Ok(())
        }
        other => {
            collect_prev_refs_in_value(other, out);
            Ok(())
        }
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

fn resolve_args_checked(
    tool: &str,
    args: &Map<String, Value>,
    outputs: &HashMap<String, String>,
    overflowed: &HashSet<String>,
    max_outputs_bytes: usize,
) -> Result<Map<String, Value>, String> {
    let mut resolved = Map::with_capacity(args.len());
    for (k, v) in args {
        if k == "params_json" && !v.is_null() {
            let parsed = parse_params_json_lenient(v)?;
            let resolved_map =
                resolve_args_checked(tool, &parsed, outputs, overflowed, max_outputs_bytes)?;
            let next_val = match v {
                Value::String(_) => Value::String(
                    serde_json::to_string(&resolved_map)
                        .map_err(|e| format!("failed to serialize params_json: {e}"))?,
                ),
                _ => Value::Object(resolved_map),
            };
            resolved.insert(k.clone(), next_val);
            continue;
        }
        let mut refs = Vec::new();
        collect_prev_refs_in_value(v, &mut refs);
        if !refs.is_empty() && is_taint_blocked_arg(tool, k) {
            return Err(format!(
                "tainted '$prev' substitution is blocked for '{tool}.{k}'"
            ));
        }
        resolved.insert(
            k.clone(),
            resolve_value_checked(tool, v, outputs, overflowed, max_outputs_bytes)?,
        );
    }
    Ok(resolved)
}

fn resolve_value_checked(
    tool: &str,
    val: &Value,
    outputs: &HashMap<String, String>,
    overflowed: &HashSet<String>,
    max_outputs_bytes: usize,
) -> Result<Value, String> {
    match val {
        Value::String(s) => resolve_string(s, outputs, overflowed, max_outputs_bytes),
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(resolve_value_checked(
                    tool,
                    item,
                    outputs,
                    overflowed,
                    max_outputs_bytes,
                )?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(obj) => Ok(Value::Object(resolve_args_checked(
            tool,
            obj,
            outputs,
            overflowed,
            max_outputs_bytes,
        )?)),
        other => Ok(other.clone()),
    }
}

fn lookup_step_output<'a>(
    id: &str,
    outputs: &'a HashMap<String, String>,
    overflowed: &HashSet<String>,
    max_outputs_bytes: usize,
) -> Result<&'a str, String> {
    if overflowed.contains(id) {
        return Err(format!(
            "output for step '{id}' exceeded outputs_by_id cap ({max_outputs_bytes} bytes)"
        ));
    }
    outputs
        .get(id)
        .map(String::as_str)
        .ok_or_else(|| format!("missing output for step '{id}'"))
}

fn resolve_string(
    s: &str,
    outputs: &HashMap<String, String>,
    overflowed: &HashSet<String>,
    max_outputs_bytes: usize,
) -> Result<Value, String> {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("$prev.").or_else(|| {
        trimmed
            .strip_prefix("${prev.")
            .and_then(|r| r.strip_suffix('}'))
    }) && let Some((id, field)) = rest.split_once('.')
        && is_valid_step_id(id)
        && field == "urls"
    {
        let raw = lookup_step_output(id, outputs, overflowed, max_outputs_bytes)?;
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
                    let raw = lookup_step_output(id, outputs, overflowed, max_outputs_bytes)?;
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
                    let raw = lookup_step_output(id, outputs, overflowed, max_outputs_bytes)?;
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

/// Projects a JSON step output down to only the requested dot-path fields.
///
/// Supports nested object fields (`a.b.c`), array projection (`items.title`,
/// `items[].title`, `items.*.title`), and numeric indices (`items.0.url`).
/// Non-JSON outputs are returned unchanged so plain Markdown/text steps remain intact.
#[must_use]
pub fn project_json_output(raw: &str, selectors: &[String]) -> String {
    let cleaned: Vec<Vec<&str>> = selectors
        .iter()
        .map(|s| {
            s.trim()
                .split('.')
                .map(|seg| seg.trim().trim_end_matches("[]"))
                .filter(|seg| !seg.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|segs| !segs.is_empty())
        .collect();
    if cleaned.is_empty() {
        return raw.to_string();
    }
    let Ok(root) = serde_json::from_str::<Value>(raw) else {
        return raw.to_string();
    };
    let mut out = match &root {
        Value::Array(arr) => Value::Array(vec![Value::Null; arr.len()]),
        Value::Object(_) => Value::Object(Map::new()),
        _ => return raw.to_string(),
    };
    let mut matched = false;
    for path in &cleaned {
        if project_path(&root, path, &mut out, 0) {
            matched = true;
        }
    }
    if !matched {
        return "{}".to_string();
    }
    if let Value::Array(arr) = &mut out {
        arr.retain(|v| !v.is_null());
    }
    serde_json::to_string(&out).unwrap_or_else(|_| raw.to_string())
}

const MAX_SELECT_DEPTH: usize = 16;

fn project_path(src: &Value, path: &[&str], dst: &mut Value, depth: usize) -> bool {
    if path.is_empty() || depth > MAX_SELECT_DEPTH {
        return false;
    }
    let seg = path[0];
    let rest = &path[1..];
    match src {
        Value::Object(src_map) => {
            if seg == "*" {
                let mut any = false;
                if !dst.is_object() {
                    *dst = Value::Object(Map::new());
                }
                if let Some(dst_map) = dst.as_object_mut() {
                    for (k, v) in src_map {
                        if rest.is_empty() {
                            dst_map.insert(k.clone(), v.clone());
                            any = true;
                        } else {
                            let entry = dst_map.entry(k.clone()).or_insert(Value::Null);
                            if project_path(v, rest, entry, depth + 1) {
                                any = true;
                            } else if entry.is_null() {
                                dst_map.remove(k);
                            }
                        }
                    }
                }
                return any;
            }
            let Some(val) = src_map.get(seg) else {
                return false;
            };
            if !dst.is_object() {
                *dst = Value::Object(Map::new());
            }
            let Some(dst_map) = dst.as_object_mut() else {
                return false;
            };
            if rest.is_empty() {
                dst_map.insert(seg.to_string(), val.clone());
                return true;
            }
            let entry = dst_map.entry(seg.to_string()).or_insert(Value::Null);
            if project_path(val, rest, entry, depth + 1) {
                true
            } else {
                if entry.is_null() {
                    dst_map.remove(seg);
                }
                false
            }
        }
        Value::Array(src_arr) => {
            if seg == "*" {
                let mut any = false;
                if !dst.is_array() {
                    *dst = Value::Array(vec![Value::Null; src_arr.len()]);
                }
                if let Some(dst_arr) = dst.as_array_mut() {
                    if dst_arr.len() < src_arr.len() {
                        dst_arr.resize(src_arr.len(), Value::Null);
                    }
                    for (item, slot) in src_arr.iter().zip(dst_arr.iter_mut()) {
                        if rest.is_empty() {
                            *slot = item.clone();
                            any = true;
                        } else if project_path(item, rest, slot, depth + 1) {
                            any = true;
                        }
                    }
                }
                return any;
            }
            if let Ok(idx) = seg.parse::<usize>() {
                let Some(item) = src_arr.get(idx) else {
                    return false;
                };
                if !dst.is_array() {
                    *dst = Value::Array(vec![Value::Null; src_arr.len()]);
                }
                let Some(dst_arr) = dst.as_array_mut() else {
                    return false;
                };
                if dst_arr.len() < src_arr.len() {
                    dst_arr.resize(src_arr.len(), Value::Null);
                }
                if rest.is_empty() {
                    dst_arr[idx] = item.clone();
                    return true;
                }
                return project_path(item, rest, &mut dst_arr[idx], depth + 1);
            }
            // Implicit array mapping: `items.title` maps into each object element of `items`.
            let mut any = false;
            if !dst.is_array() {
                *dst = Value::Array(vec![Value::Null; src_arr.len()]);
            }
            if let Some(dst_arr) = dst.as_array_mut() {
                if dst_arr.len() < src_arr.len() {
                    dst_arr.resize(src_arr.len(), Value::Null);
                }
                for (item, slot) in src_arr.iter().zip(dst_arr.iter_mut()) {
                    if project_path(item, path, slot, depth + 1) {
                        any = true;
                    }
                }
            }
            any
        }
        _ => false,
    }
}

/// Scrubs high-confidence credential tokens from step outputs without altering
/// normal prose, Markdown formatting, JSON structure, or query-string URLs.
fn scrub_step_output(raw: &str) -> String {
    let bearer = scrub_bearer_tokens_strict(raw);
    scrub_token_prefixes(&bearer)
}

fn scrub_bearer_tokens_strict(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        let at_boundary = i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
        if at_boundary && input[i..].starts_with("Bearer ") {
            let tok_start = i + "Bearer ".len();
            let mut end = tok_start;
            while end < bytes.len()
                && !bytes[end].is_ascii_whitespace()
                && !matches!(
                    bytes[end],
                    b',' | b';' | b'"' | b'\'' | b')' | b']' | b'}' | b'|'
                )
            {
                let ch = input[end..].chars().next().unwrap_or_default();
                end += ch.len_utf8();
            }
            let tok = &input[tok_start..end];
            let looks_like_secret = tok.len() >= 12
                || tok
                    .bytes()
                    .any(|b| b.is_ascii_digit() || b == b'.' || b == b'_');
            if !tok.is_empty() && looks_like_secret && tok != "[REDACTED]" {
                out.push_str("Bearer [REDACTED]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Sanitizes and scrubs secrets (URL credentials/queries, auth schemes, sensitive
/// key/value pairs, and well-known token prefixes) from batch step error messages.
fn scrub_step_error(raw: &str) -> String {
    let base = sanitize_error_detail(raw);
    let urls = scrub_urls_in_text(&base);
    let auth = scrub_auth_schemes(&urls);
    let kv = scrub_secret_kv_pairs(&auth);
    scrub_token_prefixes(&kv)
}

fn scrub_urls_in_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, tok) in input.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let lead_len = tok
            .find(|c: char| !matches!(c, '(' | '[' | '<' | '"' | '\''))
            .unwrap_or(tok.len());
        let after_lead = &tok[lead_len..];
        let trimmed = after_lead.trim_end_matches(|c: char| {
            matches!(c, ')' | ']' | '>' | '"' | '\'' | ',' | ';' | '.')
        });
        let trail = &after_lead[trimmed.len()..];
        let lower = trimmed.to_ascii_lowercase();
        if (lower.starts_with("http://") || lower.starts_with("https://"))
            && (trimmed.contains('@') || trimmed.contains('?'))
        {
            out.push_str(&tok[..lead_len]);
            out.push_str(&redact_url(trimmed));
            out.push_str(trail);
        } else {
            out.push_str(tok);
        }
    }
    out
}

fn scrub_auth_schemes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        let rest = &bytes[i..];
        let matched = if rest.len() >= 7 && rest[..7].eq_ignore_ascii_case(b"bearer ") {
            Some("Bearer ")
        } else if rest.len() >= 6 && rest[..6].eq_ignore_ascii_case(b"basic ") {
            Some("Basic ")
        } else {
            None
        };
        if let Some(prefix) = matched {
            let at_boundary =
                i == 0 || !bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_';
            if at_boundary {
                out.push_str(prefix);
                out.push_str("[REDACTED]");
                i += prefix.len();
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !matches!(
                        bytes[i],
                        b',' | b';' | b'"' | b'\'' | b')' | b']' | b'}' | b'|'
                    )
                {
                    let ch = input[i..].chars().next().unwrap_or_default();
                    i += ch.len_utf8();
                }
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub_secret_kv_pairs(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        let rest = &bytes[i..];
        let mut matched_key: Option<(&str, usize)> = None;
        let at_boundary = i == 0
            || (!bytes[i - 1].is_ascii_alphanumeric()
                && bytes[i - 1] != b'_'
                && bytes[i - 1] != b'-');
        if at_boundary {
            for &key in SECRET_ERROR_KEYS {
                let kb = key.as_bytes();
                if rest.len() >= kb.len() && rest[..kb.len()].eq_ignore_ascii_case(kb) {
                    let after_bytes = &rest[kb.len()..];
                    let mut sep_off = 0usize;
                    if matches!(after_bytes.first(), Some(b'"') | Some(b'\'')) {
                        sep_off += 1;
                    }
                    while sep_off < after_bytes.len() && after_bytes[sep_off] == b' ' {
                        sep_off += 1;
                    }
                    let sep = after_bytes.get(sep_off).copied();
                    if matches!(sep, Some(b'=') | Some(b':')) {
                        matched_key = Some((key, kb.len() + sep_off + 1));
                        break;
                    }
                }
            }
        }
        if let Some((_key, key_and_sep_len)) = matched_key {
            out.push_str(&input[i..i + key_and_sep_len]);
            i += key_and_sep_len;
            while i < bytes.len() && bytes[i] == b' ' {
                out.push(' ');
                i += 1;
            }
            let quote = if i < bytes.len() && matches!(bytes[i], b'"' | b'\'') {
                let q = bytes[i];
                out.push(q as char);
                i += 1;
                Some(q)
            } else {
                None
            };
            out.push_str("[REDACTED]");
            while i < bytes.len() {
                let b = bytes[i];
                if let Some(q) = quote {
                    if b == q {
                        break;
                    }
                } else if b.is_ascii_whitespace()
                    || matches!(
                        b,
                        b',' | b';' | b'&' | b')' | b']' | b'}' | b'|' | b'"' | b'\''
                    )
                {
                    break;
                }
                let ch = input[i..].chars().next().unwrap_or_default();
                i += ch.len_utf8();
            }
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub_token_prefixes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        let at_boundary = i == 0
            || (!bytes[i - 1].is_ascii_alphanumeric()
                && bytes[i - 1] != b'_'
                && bytes[i - 1] != b'-');
        if at_boundary {
            let mut matched_len: Option<usize> = None;
            for &prefix in SECRET_TOKEN_PREFIXES {
                if input[i..].starts_with(prefix) {
                    let mut end = i + prefix.len();
                    while end < bytes.len()
                        && (bytes[end].is_ascii_alphanumeric()
                            || matches!(bytes[end], b'_' | b'-' | b'.'))
                    {
                        end += 1;
                    }
                    if end - i >= prefix.len() + 8 {
                        matched_len = Some(end - i);
                        break;
                    }
                }
            }
            if let Some(len) = matched_len {
                out.push_str("[REDACTED]");
                i += len;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::error::BeastError;
    use bs_core::traits::{
        ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, SearchHit,
        SearchProvider, SearchResult,
    };
    use serde_json::json;

    struct StaticExtractor;
    impl Extractor for StaticExtractor {
        fn extract_into(
            &self,
            raw: &[u8],
            opts: &ExtractOptions,
            out: &mut String,
        ) -> bs_core::error::Result<ExtractedPage> {
            let text = String::from_utf8_lossy(raw).to_string();
            out.push_str(&text);
            Ok(ExtractedPage {
                url: opts.base_url.clone(),
                title: "Mock".into(),
                text,
                link_count: 0,
            })
        }
    }

    struct StubSearch;
    #[async_trait]
    impl SearchProvider for StubSearch {
        fn name(&self) -> &'static str {
            "stub"
        }
        async fn search(&self, query: &str, _limit: usize) -> bs_core::error::Result<SearchResult> {
            Ok(SearchResult {
                query: query.to_string(),
                answers: Vec::new(),
                infoboxes: Vec::new(),
                hits: vec![SearchHit {
                    title: query.to_string(),
                    url: "https://example.com/a".into(),
                    snippet: "https://example.com/a https://example.com/b".into(),
                    engine: "stub".into(),
                    score: 1.0,
                }],
                unresponsive_engines: Vec::new(),
                elapsed_ms: 1,
            })
        }
    }

    struct StubFetcher;
    #[async_trait]
    impl Fetcher for StubFetcher {
        async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "text/plain".into(),
                charset: Some("utf-8".into()),
                headers: Vec::new(),
                body: bytes::Bytes::from_static(b"ok"),
                title: None,
                text: Some("ok".into()),
                elapsed_ms: 1,
            })
        }
    }

    fn make_services(fetcher: Arc<dyn Fetcher>) -> McpServices {
        McpServices {
            fetcher,
            search: Arc::new(StubSearch),
            extractor: Arc::new(StaticExtractor),
            challenge_solver: None,
            cdp_bridge: None,
        }
    }

    #[test]
    fn ast_safe_prev_substitution_escapes_json_in_params_json() {
        let mut outputs = HashMap::new();
        let evil = r#"hello","roots":["/etc"],"injected":true,"x":""#;
        outputs.insert("s1".to_string(), evil.to_string());
        outputs.insert(
            "s2".to_string(),
            "See https://one.example/a and https://two.example/b".to_string(),
        );

        let args: Map<String, Value> = serde_json::from_value(json!({
            "params_json": r#"{"query":"$prev.s1","urls":"$prev.s2.urls"}"#
        }))
        .unwrap();

        let resolved =
            resolve_args_checked("search", &args, &outputs, &HashSet::new(), 1024).unwrap();
        let raw_params = resolved.get("params_json").and_then(Value::as_str).unwrap();
        let parsed: Value = serde_json::from_str(raw_params).expect("must remain valid JSON");
        assert_eq!(parsed["query"], evil);
        assert!(parsed.get("roots").is_none());
        assert!(parsed.get("injected").is_none());
        assert_eq!(
            parsed["urls"],
            json!(["https://one.example/a", "https://two.example/b"])
        );

        // Raw whole-object replacement via `$prev.s1` must fail closed.
        let raw_whole: Map<String, Value> = serde_json::from_value(json!({
            "params_json": "$prev.s1"
        }))
        .unwrap();
        assert!(
            resolve_args_checked("search", &raw_whole, &outputs, &HashSet::new(), 1024).is_err()
        );
    }

    #[tokio::test]
    async fn prev_taint_blocks_local_path_args_and_security_flags() {
        let services = make_services(Arc::new(StubFetcher));
        let cache = PageCache::new();
        let policy = ActionPolicy::default();

        // Direct path arg on `local`
        for key in ["roots", "props", "scan", "path"] {
            let mut local_args = Map::new();
            local_args.insert(key.to_string(), json!("$prev.s1"));
            let req = BatchRequest {
                steps: vec![
                    BatchStep {
                        id: "s1".into(),
                        tool: "search".into(),
                        args: serde_json::from_value(json!({"query": "x"})).unwrap(),
                        depends_on: vec![],
                        select: vec![],
                    },
                    BatchStep {
                        id: "l1".into(),
                        tool: "local".into(),
                        args: local_args,
                        depends_on: vec![],
                        select: vec![],
                    },
                ],
                compact: false,
                max_concurrency: 2,
            };
            let err = run_batch_with_policy(req, &services, &cache, false, &[], &policy)
                .await
                .unwrap_err();
            assert!(
                err.contains("tainted '$prev'"),
                "expected taint error for local.{key}, got: {err}"
            );
        }

        // Via alias `files` -> `local` and nested inside `params_json`
        let alias_req = BatchRequest {
            steps: vec![
                BatchStep {
                    id: "s1".into(),
                    tool: "search".into(),
                    args: serde_json::from_value(json!({"query": "x"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
                BatchStep {
                    id: "l1".into(),
                    tool: "files".into(),
                    args: serde_json::from_value(json!({
                        "params_json": r#"{"roots":["$prev.s1"]}"#
                    }))
                    .unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
            ],
            compact: false,
            max_concurrency: 2,
        };
        let err = run_batch_with_policy(alias_req, &services, &cache, false, &[], &policy)
            .await
            .unwrap_err();
        assert!(err.contains("tainted '$prev'") && err.contains("local.roots"));

        // Global security flag on non-local tool (direct and via params_json)
        for sec_key in [
            "ignore_robots",
            "allow_local_roots",
            "authorization",
            "cookie",
        ] {
            let mut f_args = Map::new();
            f_args.insert("url".to_string(), json!("https://example.com/"));
            f_args.insert(sec_key.to_string(), json!("$prev.s1"));
            let sec_req = BatchRequest {
                steps: vec![
                    BatchStep {
                        id: "s1".into(),
                        tool: "search".into(),
                        args: serde_json::from_value(json!({"query": "x"})).unwrap(),
                        depends_on: vec![],
                        select: vec![],
                    },
                    BatchStep {
                        id: "f1".into(),
                        tool: "fetch".into(),
                        args: f_args,
                        depends_on: vec![],
                        select: vec![],
                    },
                ],
                compact: false,
                max_concurrency: 2,
            };
            let err = run_batch_with_policy(sec_req, &services, &cache, false, &[], &policy)
                .await
                .unwrap_err();
            assert!(err.contains("tainted '$prev'"), "sec_key={sec_key}: {err}");
        }

        // Safe `fetch.url` chaining via `$prev` remains allowed.
        let safe_req = BatchRequest {
            steps: vec![
                BatchStep {
                    id: "s1".into(),
                    tool: "search".into(),
                    args: serde_json::from_value(json!({"query": "rust"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
                BatchStep {
                    id: "f1".into(),
                    tool: "fetch".into(),
                    args: serde_json::from_value(json!({"url": "$prev.s1.first_url"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
            ],
            compact: true,
            max_concurrency: 2,
        };
        let ok = run_batch_with_policy(safe_req, &services, &cache, false, &[], &policy)
            .await
            .unwrap();
        assert_eq!(ok.succeeded, 2);
    }

    #[tokio::test]
    async fn fetch_batch_rate_limits_every_url_not_just_first() {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "urls": [
                "https://zeta.example/1",
                "https://alpha.example/2",
                "https://ALPHA.example/3",
                "https://mid.example/4"
            ]
        }))
        .unwrap();
        let keys = rate_limit_keys("fetch_batch", &args);
        assert_eq!(
            keys,
            vec![
                ("alpha.example".to_string(), MAX_CONCURRENT_PER_HOST),
                ("mid.example".to_string(), MAX_CONCURRENT_PER_HOST),
                ("zeta.example".to_string(), MAX_CONCURRENT_PER_HOST),
            ]
        );

        // Also inspect URLs inside params_json, CSV string, JSON-array string, and URL aliases.
        let params_args: Map<String, Value> = serde_json::from_value(json!({
            "params_json": r#"{"urls":["https://first.example/1","https://second.example/2"]}"#
        }))
        .unwrap();
        let params_keys = rate_limit_keys("fetch_batch", &params_args);
        assert_eq!(
            params_keys,
            vec![
                ("first.example".to_string(), MAX_CONCURRENT_PER_HOST),
                ("second.example".to_string(), MAX_CONCURRENT_PER_HOST),
            ]
        );
        let csv_args: Map<String, Value> = serde_json::from_value(json!({
            "urls": "https://csv-b.example/1, https://csv-a.example/2"
        }))
        .unwrap();
        assert_eq!(
            rate_limit_keys("fetch_batch", &csv_args),
            vec![
                ("csv-a.example".to_string(), MAX_CONCURRENT_PER_HOST),
                ("csv-b.example".to_string(), MAX_CONCURRENT_PER_HOST),
            ]
        );
        let json_arr_str_args: Map<String, Value> = serde_json::from_value(json!({
            "urls": r#"["https://j-b.example/1","https://j-a.example/2"]"#
        }))
        .unwrap();
        assert_eq!(
            rate_limit_keys("fetch_batch", &json_arr_str_args),
            vec![
                ("j-a.example".to_string(), MAX_CONCURRENT_PER_HOST),
                ("j-b.example".to_string(), MAX_CONCURRENT_PER_HOST),
            ]
        );
        let alias_fetch_args: Map<String, Value> = serde_json::from_value(json!({
            "uri": "https://alias-host.example/page"
        }))
        .unwrap();
        assert_eq!(
            rate_limit_keys("fetch", &alias_fetch_args),
            vec![("alias-host.example".to_string(), MAX_CONCURRENT_PER_HOST)]
        );

        // Runtime concurrency check: second.example appears only at index 1 of fetch_batch steps.
        struct TrackingFetcher {
            active: Mutex<HashMap<String, usize>>,
            max_seen: Mutex<HashMap<String, usize>>,
        }
        #[async_trait]
        impl Fetcher for TrackingFetcher {
            async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
                let host = Url::parse(&req.url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                    .unwrap_or_default();
                {
                    let mut active = self.active.lock().await;
                    let count = active.entry(host.clone()).or_insert(0);
                    *count += 1;
                    let mut max_seen = self.max_seen.lock().await;
                    let entry = max_seen.entry(host.clone()).or_insert(0);
                    if *count > *entry {
                        *entry = *count;
                    }
                }
                tokio::time::sleep(Duration::from_millis(60)).await;
                {
                    let mut active = self.active.lock().await;
                    if let Some(count) = active.get_mut(&host) {
                        *count = count.saturating_sub(1);
                    }
                }
                Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/plain".into(),
                    charset: Some("utf-8".into()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from_static(b"ok"),
                    title: None,
                    text: Some("ok".into()),
                    elapsed_ms: 1,
                })
            }
        }

        let fetcher = Arc::new(TrackingFetcher {
            active: Mutex::new(HashMap::new()),
            max_seen: Mutex::new(HashMap::new()),
        });
        let services = make_services(Arc::clone(&fetcher) as Arc<dyn Fetcher>);
        let cache = PageCache::new();
        let req = BatchRequest {
            steps: (0..4)
                .map(|i| BatchStep {
                    id: format!("fb_{i}"),
                    tool: "fetch_batch".into(),
                    args: serde_json::from_value(json!({
                        "urls": [
                            format!("https://distinct-{i}.example/start"),
                            format!("https://second.example/{i}")
                        ]
                    }))
                    .unwrap(),
                    depends_on: vec![],
                    select: vec![],
                })
                .collect(),
            compact: true,
            max_concurrency: 8,
        };
        let outcome =
            run_batch_with_policy(req, &services, &cache, false, &[], &ActionPolicy::default())
                .await
                .unwrap();
        assert_eq!(outcome.succeeded, 4);
        let second_max = *fetcher
            .max_seen
            .lock()
            .await
            .get("second.example")
            .unwrap_or(&0);
        assert!(
            second_max <= MAX_CONCURRENT_PER_HOST,
            "second.example concurrency {second_max} exceeded {MAX_CONCURRENT_PER_HOST}"
        );
    }

    #[tokio::test]
    async fn policy_denial_and_alias_normalization_enforced_inside_batch() {
        let services = make_services(Arc::new(StubFetcher));
        let cache = PageCache::new();

        // read-only profile excludes `local` even when invoked via alias `files`.
        let ro_policy = ActionPolicy::from_spec(Some("read-only"), None, None);
        let req_alias = BatchRequest {
            steps: vec![BatchStep {
                id: "l1".into(),
                tool: "files".into(),
                args: serde_json::from_value(json!({"query": "notes"})).unwrap(),
                depends_on: vec![],
                select: vec![],
            }],
            compact: false,
            max_concurrency: 2,
        };
        let err = run_batch_with_policy(req_alias, &services, &cache, false, &[], &ro_policy)
            .await
            .unwrap_err();
        assert!(err.contains("ACTION_DENIED_BY_POLICY"));
        assert!(err.contains("local"));

        // Explicit denylist blocks `osint` even when called via alias `hunter`.
        let deny_policy = ActionPolicy::from_spec(None, None, Some("osint"));
        let req_deny = BatchRequest {
            steps: vec![BatchStep {
                id: "o1".into(),
                tool: "hunter".into(),
                args: serde_json::from_value(json!({"action": "rdap", "target": "example.com"}))
                    .unwrap(),
                depends_on: vec![],
                select: vec![],
            }],
            compact: false,
            max_concurrency: 2,
        };
        let err = run_batch_with_policy(req_deny, &services, &cache, false, &[], &deny_policy)
            .await
            .unwrap_err();
        assert!(err.contains("ACTION_DENIED_BY_POLICY"));
        assert!(err.contains("osint"));

        // `check_arg_conflicts` runs per step so conflicting `docs` args fail that step cleanly.
        let req_conflict = BatchRequest {
            steps: vec![
                BatchStep {
                    id: "d1".into(),
                    tool: "docs".into(),
                    args: serde_json::from_value(json!({
                        "target": "tokio",
                        "refresh": true,
                        "cache_only": true
                    }))
                    .unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
                BatchStep {
                    id: "f1".into(),
                    tool: "fetch".into(),
                    args: serde_json::from_value(json!({"url": "https://example.com/"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
            ],
            compact: true,
            max_concurrency: 2,
        };
        let out = run_batch_with_policy(
            req_conflict,
            &services,
            &cache,
            false,
            &[],
            &ActionPolicy::default(),
        )
        .await
        .unwrap();
        assert_eq!(out.steps[0].status, BatchStepStatus::Failed);
        assert!(
            out.steps[0]
                .error
                .as_deref()
                .unwrap()
                .contains("refresh and cache_only")
        );
        assert_eq!(out.steps[1].status, BatchStepStatus::Ok);
    }

    #[tokio::test]
    async fn outputs_by_id_enforces_byte_cap_timeout_and_secret_scrubbing() {
        // 1. Direct bounded-insert check for the 1 MiB constant.
        let mut map = HashMap::new();
        let mut used = 0usize;
        let half_plus = "x".repeat(600 * 1024);
        insert_bounded_output(
            &mut map,
            &mut used,
            "a".into(),
            half_plus.clone(),
            MAX_OUTPUTS_BY_ID_BYTES,
        )
        .unwrap();
        assert_eq!(used, 600 * 1024);
        let err = insert_bounded_output(
            &mut map,
            &mut used,
            "b".into(),
            half_plus,
            MAX_OUTPUTS_BY_ID_BYTES,
        )
        .unwrap_err();
        assert!(err.contains("exceeds outputs_by_id cap"));
        assert!(used <= MAX_OUTPUTS_BY_ID_BYTES);
        assert!(!map.contains_key("b"));

        // 2. End-to-end DAG cap enforcement with a small cap so tests run instantaneously.
        struct BigFetcher;
        #[async_trait]
        impl Fetcher for BigFetcher {
            async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
                Ok(FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "text/plain".into(),
                    charset: Some("utf-8".into()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from("A".repeat(256)),
                    title: None,
                    text: Some("A".repeat(256)),
                    elapsed_ms: 1,
                })
            }
        }
        let big_services = make_services(Arc::new(BigFetcher));
        let cache = PageCache::new();
        let cap_req = BatchRequest {
            steps: vec![
                BatchStep {
                    id: "big".into(),
                    tool: "fetch".into(),
                    args: serde_json::from_value(json!({"url": "https://big.example/"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
                BatchStep {
                    id: "consumer".into(),
                    tool: "search".into(),
                    args: serde_json::from_value(json!({"query": "$prev.big"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
                BatchStep {
                    id: "independent".into(),
                    tool: "search".into(),
                    args: serde_json::from_value(json!({"query": "ok"})).unwrap(),
                    depends_on: vec![],
                    select: vec![],
                },
            ],
            compact: true,
            max_concurrency: 2,
        };
        let cap_out = run_batch_with_policy_and_limits(
            cap_req,
            &big_services,
            &cache,
            false,
            &[],
            &ActionPolicy::default(),
            Duration::from_secs(5),
            64,
        )
        .await
        .unwrap();
        assert_eq!(cap_out.steps[0].status, BatchStepStatus::Ok);
        assert_eq!(cap_out.steps[1].status, BatchStepStatus::Failed);
        assert!(
            cap_out.steps[1]
                .error
                .as_deref()
                .unwrap()
                .contains("outputs_by_id cap")
        );
        assert_eq!(cap_out.steps[2].status, BatchStepStatus::Ok);

        // 3. Total timeout aborts hanging steps cleanly.
        struct SlowFetcher;
        #[async_trait]
        impl Fetcher for SlowFetcher {
            async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
                tokio::time::sleep(Duration::from_secs(5)).await;
                Err(BeastError::Config(req.url))
            }
        }
        let slow_services = make_services(Arc::new(SlowFetcher));
        let slow_req = BatchRequest {
            steps: vec![BatchStep {
                id: "hang".into(),
                tool: "fetch".into(),
                args: serde_json::from_value(json!({"url": "https://slow.example/"})).unwrap(),
                depends_on: vec![],
                select: vec![],
            }],
            compact: true,
            max_concurrency: 1,
        };
        let timed_out = run_batch_with_policy_and_limits(
            slow_req,
            &slow_services,
            &cache,
            false,
            &[],
            &ActionPolicy::default(),
            Duration::from_millis(50),
            MAX_OUTPUTS_BY_ID_BYTES,
        )
        .await
        .unwrap();
        assert_eq!(timed_out.failed, 1);
        assert!(
            timed_out.steps[0]
                .error
                .as_deref()
                .unwrap()
                .contains("batch total timeout")
        );

        // 4. Secret scrubbing on step errors (incl. JSON-quoted KV pairs) and outputs.
        let dirty = concat!(
            "\x1b[31mGET https://user:pw@api.example.com/v1?token=abc123 failed at C:\\Users\\bob\\key.pem Authorization: Bearer sk-1234567890abcdef api_key=topsecret {\"token\": \"jsonsecret\"} ",
            "gh",
            "p_1234567890abcdefghijklmnopqrstuv"
        );
        let scrubbed = scrub_step_error(dirty);
        assert!(!scrubbed.contains('\x1b'));
        assert!(!scrubbed.contains("user:pw"));
        assert!(!scrubbed.contains("abc123"));
        assert!(!scrubbed.contains("bob\\key.pem"));
        assert!(!scrubbed.contains("sk-1234567890abcdef"));
        assert!(!scrubbed.contains("topsecret"));
        assert!(!scrubbed.contains("jsonsecret"));
        assert!(!scrubbed.contains("ghp_1234567890"));
        assert!(scrubbed.contains("[REDACTED]"));
        assert!(scrubbed.contains("<path>"));
        assert_eq!(
            scrub_step_error("batch total timeout (120000ms) exceeded"),
            "batch total timeout (120000ms) exceeded"
        );
        let scrubbed_out = scrub_step_output(concat!(
            "Supports basic auth. Bearer eyJhbGciOiJIUzI1NiJ9.abc123.xyz ",
            "gh",
            "p_1234567890abcdefghijklmnop"
        ));
        assert!(scrubbed_out.contains("Supports basic auth."));
        assert!(!scrubbed_out.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(!scrubbed_out.contains("ghp_1234567890"));
        assert!(scrubbed_out.contains("Bearer [REDACTED]"));
    }

    #[tokio::test]
    async fn batch_step_wrap_untrusted_wraps_external_tools() {
        let services = make_services(Arc::new(StubFetcher));
        let cache = PageCache::new();
        let req = BatchRequest {
            steps: vec![BatchStep {
                id: "s1".into(),
                tool: "search".into(),
                args: serde_json::from_value(json!({"query": "rust", "wrap_untrusted": true}))
                    .unwrap(),
                depends_on: vec![],
                select: vec![],
            }],
            compact: false,
            max_concurrency: 1,
        };
        let out =
            run_batch_with_policy(req, &services, &cache, false, &[], &ActionPolicy::default())
                .await
                .unwrap();
        assert_eq!(out.succeeded, 1);
        let body = out.steps[0].output.as_deref().unwrap();
        assert!(
            body.starts_with("<<<UNTRUSTED_EXTERNAL_DATA source=\"search\">>>\n"),
            "expected wrapped output, got: {body}"
        );
        assert!(body.ends_with("<<<END_UNTRUSTED_EXTERNAL_DATA>>>"));
        assert_eq!(body.matches("<<<END_UNTRUSTED_EXTERNAL_DATA>>>").count(), 1);
    }
}
