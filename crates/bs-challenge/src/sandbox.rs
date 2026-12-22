//! Hardened QuickJS-NG sandbox runtime (`rquickjs` 0.15) for untrusted scripts.
//!
//! Enforces concurrency limits (`tokio::sync::Semaphore(2)`), fresh
//! `Runtime::new()` isolation per execution, QuickJS heap caps via
//! `set_memory_limit` (with `rust-alloc` disabled), stack depth caps
//! (`256 KiB`), and wall-clock deadline enforcement via `set_interrupt_handler`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::error::{BeastError, Result};
use bs_core::traits::ChallengeRequest;
use rquickjs::context::EvalOptions;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Error, Exception, Function, Runtime};
use serde::Deserialize;
use tokio::sync::Semaphore;

use crate::crypto::register_crypto;
use crate::dom::parse_challenge_html;

/// Maximum number of concurrent QuickJS challenge VMs allowed per solver.
pub const MAX_CONCURRENT_SANDBOXES: usize = 2;

/// Maximum QuickJS heap cap permitted regardless of caller input (16 MiB).
const MAX_SANDBOX_MEMORY_BYTES: usize = 16 * 1024 * 1024;

/// Maximum wall-clock execution deadline permitted regardless of caller input (5 s).
const MAX_SANDBOX_TIMEOUT_MS: u64 = 5_000;

/// QuickJS native stack limit in bytes (256 KiB).
const MAX_STACK_BYTES: usize = 256 * 1024;

/// Maximum bounded timer callbacks executed per page before stopping.
const MAX_TIMER_TICKS: usize = 128;

/// Embedded browser-like DOM/WebCrypto shim script.
const DOM_SHIM_JS: &str = include_str!("dom_shim.js");

/// Raw navigation payload extracted from the QuickJS DOM shim.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RawNavigationOutcome {
    pub method: String,
    pub url: String,
    pub body: Option<String>,
    #[serde(rename = "contentType")]
    pub content_type: Option<String>,
    pub cookie: Option<String>,
}

/// Offline JavaScript bot-challenge solver backed by a hardened QuickJS-NG VM.
///
/// ```
/// use bs_challenge::QuickJsChallengeSolver;
///
/// let solver = QuickJsChallengeSolver::new();
/// assert_eq!(solver.max_concurrency(), 2);
/// ```
#[derive(Debug, Clone)]
pub struct QuickJsChallengeSolver {
    semaphore: Arc<Semaphore>,
}

impl Default for QuickJsChallengeSolver {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickJsChallengeSolver {
    /// Creates a new solver capped at [`MAX_CONCURRENT_SANDBOXES`] concurrent VMs.
    #[must_use]
    pub fn new() -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_SANDBOXES)),
        }
    }

    /// Returns the maximum number of concurrent QuickJS VMs allowed.
    #[must_use]
    pub const fn max_concurrency(&self) -> usize {
        MAX_CONCURRENT_SANDBOXES
    }

    /// Runs `request` inside an isolated QuickJS VM, bounded by semaphore, memory, and timeout.
    pub(crate) async fn run_sandbox(
        &self,
        request: &ChallengeRequest,
    ) -> Result<Option<RawNavigationOutcome>> {
        let permit = Arc::clone(&self.semaphore)
            .acquire_owned()
            .await
            .map_err(|_| BeastError::ChallengeFailed("sandbox semaphore closed".to_string()))?;

        let req = request.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            execute_sandbox_sync(&req)
        })
        .await
        .map_err(|err| BeastError::ChallengeFailed(format!("sandbox worker panicked: {err}")))??;

        Ok(outcome)
    }
}

fn execute_sandbox_sync(req: &ChallengeRequest) -> Result<Option<RawNavigationOutcome>> {
    let parsed = parse_challenge_html(&req.html);
    if parsed.scripts.is_empty() {
        return Ok(None);
    }

    let rt = Runtime::new().map_err(|err| {
        BeastError::ChallengeFailed(format!("failed to create QuickJS runtime: {err}"))
    })?;
    let effective_mem = if req.memory_limit_bytes == 0 {
        MAX_SANDBOX_MEMORY_BYTES
    } else {
        req.memory_limit_bytes.min(MAX_SANDBOX_MEMORY_BYTES)
    };
    rt.set_memory_limit(effective_mem);
    rt.set_max_stack_size(MAX_STACK_BYTES);

    let start = Instant::now();
    let effective_timeout_ms = req.timeout_ms.clamp(1, MAX_SANDBOX_TIMEOUT_MS);
    let timeout = Duration::from_millis(effective_timeout_ms);
    rt.set_interrupt_handler(Some(Box::new(move || start.elapsed() >= timeout)));

    let ctx = Context::full(&rt).map_err(|err| {
        BeastError::ChallengeFailed(format!("failed to create QuickJS context: {err}"))
    })?;

    let raw_json: Option<String> = ctx.with(|ctx| -> Result<Option<String>> {
        register_crypto(&ctx).map_err(|err| map_qjs_err(&ctx, err))?;
        register_clock(&ctx, start).map_err(|err| map_qjs_err(&ctx, err))?;

        eval_script(&ctx, DOM_SHIM_JS, "dom_shim.js")?;

        // Capture bridge function handles before running any untrusted inline scripts
        // so hostile scripts cannot overwrite or delete globalThis.__beast_* hooks.
        let init_fn: Function<'_> = get_global_fn(&ctx, "__beast_init")?;
        let dcl_hook: Function<'_> = get_global_fn(&ctx, "__beast_dispatch_dom_content_loaded")?;
        let load_hook: Function<'_> = get_global_fn(&ctx, "__beast_dispatch_load")?;
        let timer_hook: Function<'_> = get_global_fn(&ctx, "__beast_run_next_timer")?;
        let has_nav_hook: Function<'_> = get_global_fn(&ctx, "__beast_has_navigated")?;
        let take_out_hook: Function<'_> = get_global_fn(&ctx, "__beast_take_outcome")?;

        init_fn
            .call::<_, ()>((
                req.url.as_str(),
                req.user_agent.as_deref(),
                parsed.dom_json.as_str(),
            ))
            .catch(&ctx)
            .map_err(|err| map_caught_err("init", err))?;

        for (idx, script) in parsed.scripts.iter().enumerate() {
            let label = format!("inline_{idx}.js");
            if let Err(err) = eval_sloppy_script(&ctx, script, &label)
                && is_fatal_sandbox_error(&err)
            {
                return Err(err);
            }
            drain_jobs(&ctx)?;
            if call_has_navigated(&ctx, &has_nav_hook)? {
                return call_take_outcome(&ctx, &take_out_hook);
            }
        }

        call_void_fn(&ctx, &dcl_hook, "__beast_dispatch_dom_content_loaded")?;
        drain_jobs(&ctx)?;
        if call_has_navigated(&ctx, &has_nav_hook)? {
            return call_take_outcome(&ctx, &take_out_hook);
        }

        call_void_fn(&ctx, &load_hook, "__beast_dispatch_load")?;
        drain_jobs(&ctx)?;
        if call_has_navigated(&ctx, &has_nav_hook)? {
            return call_take_outcome(&ctx, &take_out_hook);
        }

        let max_virtual_ms = effective_timeout_ms as f64;
        for _ in 0..MAX_TIMER_TICKS {
            if start.elapsed() >= timeout {
                return Err(BeastError::ChallengeFailed(
                    "challenge script timed out".to_string(),
                ));
            }
            let ran: bool = timer_hook
                .call((max_virtual_ms,))
                .catch(&ctx)
                .map_err(|err| map_caught_err("timer", err))?;
            if !ran {
                break;
            }
            drain_jobs(&ctx)?;
            if call_has_navigated(&ctx, &has_nav_hook)? {
                return call_take_outcome(&ctx, &take_out_hook);
            }
        }

        call_take_outcome(&ctx, &take_out_hook)
    })?;

    match raw_json {
        Some(json) => {
            let parsed_outcome: RawNavigationOutcome =
                serde_json::from_str(&json).map_err(|err| {
                    BeastError::ChallengeFailed(format!("invalid navigation payload: {err}"))
                })?;
            Ok(Some(parsed_outcome))
        }
        None => Ok(None),
    }
}

fn register_clock(ctx: &Ctx<'_>, start: Instant) -> rquickjs::Result<()> {
    ctx.globals().set(
        "__beast_now_ms",
        Function::new(ctx.clone(), move || start.elapsed().as_secs_f64() * 1000.0)?,
    )
}

fn eval_script(ctx: &Ctx<'_>, source: &str, filename: &str) -> Result<()> {
    let mut opts = EvalOptions::default();
    opts.global = true;
    opts.strict = true;
    opts.filename = Some(filename.to_string());
    ctx.eval_with_options::<(), _>(source, opts)
        .catch(ctx)
        .map_err(|err| map_caught_err(filename, err))
}

fn eval_sloppy_script(ctx: &Ctx<'_>, source: &str, filename: &str) -> Result<()> {
    let mut opts = EvalOptions::default();
    opts.global = true;
    opts.strict = false;
    opts.filename = Some(filename.to_string());
    ctx.eval_with_options::<(), _>(source, opts)
        .catch(ctx)
        .map_err(|err| map_caught_err(filename, err))
}

fn drain_jobs(ctx: &Ctx<'_>) -> Result<()> {
    // `ctx.drain_jobs()` drains the runtime job queue without re-locking `Runtime::inner`
    // (which is already borrowed by `ctx.with(...)`).
    for _ in 0..1024 {
        match ctx.drain_jobs() {
            Ok(()) => return Ok(()),
            Err(job_err) => {
                let err_msg = match job_err.into_value(ctx) {
                    Ok(val) => val
                        .into_object()
                        .and_then(Exception::from_object)
                        .and_then(|exc| exc.message())
                        .unwrap_or_else(|| "pending job exception".to_string()),
                    Err(e) => format!("{e}"),
                };
                if is_fatal_message(&err_msg) {
                    return Err(BeastError::ChallengeFailed(err_msg));
                }
            }
        }
    }
    Ok(())
}

fn get_global_fn<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Function<'js>> {
    ctx.globals().get(name).map_err(|err| map_qjs_err(ctx, err))
}

fn call_void_fn(ctx: &Ctx<'_>, hook: &Function<'_>, name: &str) -> Result<()> {
    if let Err(err) = hook.call::<_, ()>(()).catch(ctx) {
        let mapped = map_caught_err(name, err);
        if is_fatal_sandbox_error(&mapped) {
            return Err(mapped);
        }
    }
    Ok(())
}

fn call_has_navigated(ctx: &Ctx<'_>, hook: &Function<'_>) -> Result<bool> {
    hook.call(())
        .catch(ctx)
        .map_err(|err| map_caught_err("has_navigated", err))
}

fn call_take_outcome(ctx: &Ctx<'_>, hook: &Function<'_>) -> Result<Option<String>> {
    hook.call(())
        .catch(ctx)
        .map_err(|err| map_caught_err("take_outcome", err))
}

fn map_qjs_err(ctx: &Ctx<'_>, err: Error) -> BeastError {
    match err {
        Error::Allocation => BeastError::ChallengeFailed("out of memory".to_string()),
        Error::Exception => {
            let val = ctx.catch();
            BeastError::ChallengeFailed(format!("JS exception: {val:?}"))
        }
        other => BeastError::ChallengeFailed(other.to_string()),
    }
}

fn map_caught_err(stage: &str, err: CaughtError<'_>) -> BeastError {
    match err {
        CaughtError::Error(Error::Allocation) => {
            BeastError::ChallengeFailed(format!("{stage}: out of memory"))
        }
        CaughtError::Error(other) => BeastError::ChallengeFailed(format!("{stage}: {other}")),
        CaughtError::Exception(exc) => {
            let msg = exc.message().unwrap_or_else(|| format!("{exc:?}"));
            let stack = exc.stack().unwrap_or_default();
            if stack.is_empty() {
                BeastError::ChallengeFailed(format!("{stage}: {msg}"))
            } else {
                BeastError::ChallengeFailed(format!("{stage}: {msg}\n{stack}"))
            }
        }
        CaughtError::Value(val) => BeastError::ChallengeFailed(format!("{stage}: {val:?}")),
    }
}

fn is_fatal_sandbox_error(err: &BeastError) -> bool {
    match err {
        BeastError::ChallengeFailed(msg) => is_fatal_message(msg),
        _ => false,
    }
}

fn is_fatal_message(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("out of memory")
        || lower.contains("interrupted")
        || lower.contains("maximum call stack")
        || lower.contains("allocation")
}
