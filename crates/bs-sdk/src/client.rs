#![forbid(unsafe_code)]
//! `BeastClient`: binary resolution, typed command builders, hooks, and execution.
//!
//! Note on CLI omission: MCP action `fetch_batch` (`bs_run(action="fetch_batch")`)
//! intentionally has no standalone CLI subcommand; use [`BeastClient::fetch`] or
//! [`BeastClient::batch`] when invoking `bs` directly.

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::hooks::SdkHook;
use crate::types::{
    AcademiaExchangesOptions, AcademiaScholarshipsOptions, AcademiaTestsOptions,
    AcademiaUniOptions, AcademiaVisaOptions, AnalyticsOptions, ApisOptions, AuditOptions,
    AuthOptions, BatchOptions, BeastSdkError, BooksOptions, ColorsOptions, CommandRequest,
    CommandResponse, CommunitiesOptions, CrawlOptions, DatasetOptions, DealsOptions, DesignOptions,
    DocsOptions, DoomscrollOptions, ErrorEnvelope, ExtractOptions, FacebookOptions, FetchOptions,
    FontsOptions, FreeOptions, GitOptions, HookOptions, HunterOptions, InstaOptions, IntentOptions,
    InvestorsOptions, JobsOptions, LegalOptions, LinkedinOptions, LocalOptions, MapOptions,
    MapsOptions, MarketsOptions, MediaOptions, MusicOptions, NewsOptions, PapersOptions,
    PatentsOptions, PkgOptions, ProspectsOptions, RedditOptions, ResearchOptions,
    RuntimeAssetsStatus, SafetyOptions, SearchBatchOptions, SearchOptions, ShopOptions,
    SiteCheckOptions, SkillSearchOptions, SourcesOptions, SponsorsOptions, StartupsOptions,
    TiktokOptions, UiOptions, VisasOptions, VulnOptions, WatchPageOptions, WatchPriceOptions,
    WatchStatusOptions, XOptions, YoutubeOptions,
};

/// Environment variable overriding the `bs` executable path.
pub const BS_BIN_ENV: &str = "BS_BIN";

/// Fallback environment variable overriding the `bs` executable path when `BS_BIN` is unset.
pub const BS_BINARY_PATH_ENV: &str = "BS_BINARY_PATH";

/// Default per-command subprocess timeout applied by [`BeastClient`] (unified across all SDKs).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default maximum captured stdout buffer size in bytes (16 MiB, unified across all SDKs).
pub const DEFAULT_MAX_STDOUT_BYTES: usize = 16 * 1024 * 1024;

fn read_pipe_capped<R: std::io::Read>(
    mut pipe: R,
    max_bytes: usize,
) -> Result<Vec<u8>, std::io::Error> {
    use std::io::Read;
    let limit = u64::try_from(max_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut buf = Vec::new();
    pipe.by_ref().take(limit).read_to_end(&mut buf)?;
    if buf.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("stdout exceeded max buffer size ({max_bytes} bytes)"),
        ));
    }
    Ok(buf)
}

/// Raw output returned by a [`CommandRunner`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawProcessOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub elapsed_ms: u64,
}

/// Pluggable runner abstraction executing a [`CommandRequest`] against a resolved binary.
pub trait CommandRunner: Send + Sync {
    fn run(&self, binary: &Path, req: &CommandRequest) -> Result<RawProcessOutput, BeastSdkError>;
}

/// Default runner that invokes the local `bs` / `bs.exe` executable via `std::process::Command`.
#[derive(Debug, Default)]
pub struct StdProcessRunner;

impl CommandRunner for StdProcessRunner {
    fn run(&self, binary: &Path, req: &CommandRequest) -> Result<RawProcessOutput, BeastSdkError> {
        validate_binary_path(binary)?;
        let start = Instant::now();
        let mut child = Command::new(binary)
            .args(&req.args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        let stdout_pipe = child.stdout.take();
        let stderr_pipe = child.stderr.take();
        let stdout_thread = std::thread::spawn(move || -> Result<Vec<u8>, std::io::Error> {
            match stdout_pipe {
                Some(pipe) => read_pipe_capped(pipe, DEFAULT_MAX_STDOUT_BYTES),
                None => Ok(Vec::new()),
            }
        });
        let stderr_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut pipe) = stderr_pipe {
                let _ = std::io::Read::read_to_end(&mut pipe, &mut buf);
            }
            buf
        });

        let (status, stdout_bytes) = match req.timeout_ms {
            None => {
                let status = child.wait()?;
                let stdout_bytes = stdout_thread.join().unwrap_or_else(|_| {
                    Err(std::io::Error::other("stdout reader thread panicked"))
                })?;
                (status, stdout_bytes)
            }
            Some(timeout_ms) => {
                let timeout = Duration::from_millis(timeout_ms);
                let mut stdout_opt = Some(stdout_thread);
                let mut early_stdout: Option<Vec<u8>> = None;
                let status = loop {
                    if let Some(status) = child.try_wait()? {
                        break status;
                    }
                    if start.elapsed() >= timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        if let Some(t) = stdout_opt.take() {
                            let _ = t.join();
                        }
                        let _ = stderr_thread.join();
                        return Err(BeastSdkError::Io(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            format!("command '{}' timed out after {}ms", req.command, timeout_ms),
                        )));
                    }
                    if stdout_opt.as_ref().is_some_and(|t| t.is_finished())
                        && let Some(t) = stdout_opt.take()
                    {
                        match t.join().unwrap_or_else(|_| {
                            Err(std::io::Error::other("stdout reader thread panicked"))
                        }) {
                            Ok(bytes) => early_stdout = Some(bytes),
                            Err(err) => {
                                let _ = child.kill();
                                let _ = child.wait();
                                let _ = stderr_thread.join();
                                return Err(BeastSdkError::Io(err));
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(10));
                };
                let stdout_bytes = match early_stdout {
                    Some(bytes) => bytes,
                    None => stdout_opt
                        .take()
                        .ok_or_else(|| std::io::Error::other("stdout reader missing"))?
                        .join()
                        .unwrap_or_else(|_| {
                            Err(std::io::Error::other("stdout reader thread panicked"))
                        })?,
                };
                (status, stdout_bytes)
            }
        };

        let stderr_bytes = stderr_thread.join().unwrap_or_default();
        let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(RawProcessOutput {
            stdout: String::from_utf8_lossy(&stdout_bytes).into_owned(),
            stderr: String::from_utf8_lossy(&stderr_bytes).into_owned(),
            exit_code: status.code().unwrap_or(-1),
            elapsed_ms,
        })
    }
}

/// Returns `true` when `path` targets a Windows `.cmd` or `.bat` batch shim (`CVE-2024-27980`).
#[must_use]
pub fn is_unsafe_windows_batch_shim(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
}

/// Refuses unsafe Windows `.cmd`/`.bat` shims with a non-retryable `UNSAFE_WINDOWS_BATCH_SHIM` error.
pub fn validate_binary_path(path: &Path) -> Result<(), BeastSdkError> {
    if is_unsafe_windows_batch_shim(path) {
        return Err(BeastSdkError::UnsafeWindowsBatchShim {
            path: path.to_path_buf(),
            envelope: Box::new(ErrorEnvelope::unsafe_windows_batch_shim(path)),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemverKey {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<Vec<String>>,
}

impl SemverKey {
    fn parse_dir_name(name: &str) -> Option<Self> {
        let stripped = name.strip_prefix('v').or_else(|| name.strip_prefix('V'))?;
        let (core, pre_raw) = match stripped.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p)),
            Some(_) => return None,
            None => (stripped, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre_raw {
            Some(p) => {
                let ids: Vec<String> = p.split('.').map(ToString::to_string).collect();
                if ids.iter().any(|id| id.is_empty()) {
                    return None;
                }
                Some(ids)
            }
            None => None,
        };
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }
}

fn cmp_prerelease_id(a: &str, b: &str) -> Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(na), Ok(nb)) => na.cmp(&nb),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

impl Ord for SemverKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => {
                    for (ia, ib) in a.iter().zip(b.iter()) {
                        let ord = cmp_prerelease_id(ia, ib);
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    a.len().cmp(&b.len())
                }
            })
    }
}

impl PartialOrd for SemverKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Returns candidate binary paths inside a cache directory ordered by descending `v*` semver,
/// followed by the direct `<dir>/<bin_name>` fallback.
#[must_use]
pub fn list_cache_candidates(dir: &Path, bin_name: &str) -> Vec<PathBuf> {
    let mut versioned: Vec<(SemverKey, PathBuf)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if let Some(name) = path.file_name().and_then(OsStr::to_str)
                && let Some(ver) = SemverKey::parse_dir_name(name)
            {
                versioned.push((ver, path.join(bin_name)));
            }
        }
    }
    versioned.sort_by(|a, b| b.0.cmp(&a.0));
    let mut candidates: Vec<PathBuf> = versioned.into_iter().map(|(_, p)| p).collect();
    candidates.push(dir.join(bin_name));
    candidates
}

fn find_windows_batch_shim(dir: &Path) -> Option<PathBuf> {
    for shim in ["bs.cmd", "bs.bat"] {
        let candidate = dir.join(shim);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn is_js_script(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| ext.eq_ignore_ascii_case("js"))
}

fn find_npm_js_shim(shim_path: &Path) -> Option<PathBuf> {
    let shim_dir = shim_path.parent()?;
    let mut candidates = vec![
        shim_dir
            .join("node_modules")
            .join("@priaansh-gupta")
            .join("beast-search")
            .join("bin")
            .join("bs.js"),
    ];
    if let Some(parent) = shim_dir.parent() {
        candidates.push(
            parent
                .join("node_modules")
                .join("@priaansh-gupta")
                .join("beast-search")
                .join("bin")
                .join("bs.js"),
        );
    }
    candidates.push(shim_dir.join("bin").join("bs.js"));
    candidates.into_iter().find(|c| c.is_file())
}

fn find_node_executable(path_env: Option<&OsStr>, is_windows: bool) -> Option<PathBuf> {
    let node_name = if is_windows { "node.exe" } else { "node" };
    let paths = path_env?;
    for dir in std::env::split_paths(paths) {
        let candidate = dir.join(node_name);
        if candidate.is_file() && (!is_windows || !is_unsafe_windows_batch_shim(&candidate)) {
            return Some(candidate);
        }
    }
    None
}

/// Returns the platform binary filename (`bs.exe` on Windows, `bs` otherwise).
#[must_use]
pub const fn binary_name_for_os(is_windows: bool) -> &'static str {
    if is_windows { "bs.exe" } else { "bs" }
}

pub(crate) fn default_cache_dirs_with(
    is_windows: bool,
    home: Option<PathBuf>,
    userprofile: Option<PathBuf>,
    local_app_data: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let ordered = if is_windows {
        [userprofile, home]
    } else {
        [home, userprofile]
    };
    let mut seen_homes: Vec<PathBuf> = Vec::new();
    for h in ordered.into_iter().flatten() {
        if h.as_os_str().is_empty() || seen_homes.contains(&h) {
            continue;
        }
        seen_homes.push(h.clone());
        dirs.push(h.join(".cache").join("beast-search"));
        dirs.push(h.join(".cache").join("beast-search").join("bin"));
        dirs.push(h.join(".beast-search").join("bin"));
        dirs.push(h.join(".cargo").join("bin"));
        dirs.push(h.join(".local").join("bin"));
    }
    if let Some(lad) = local_app_data
        && !lad.as_os_str().is_empty()
    {
        dirs.push(lad.join("beast-search"));
        dirs.push(lad.join("beast-search").join("bin"));
    }
    dirs
}

/// Default local cache directories probed when `BS_BIN` and `PATH` do not yield `bs`.
#[must_use]
pub fn default_cache_dirs() -> Vec<PathBuf> {
    default_cache_dirs_with(
        cfg!(windows),
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::var_os("USERPROFILE").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
    )
}

/// Resolves `bs` / `bs.exe` using explicit override, env var, `PATH`, and extra cache dirs.
///
/// Cache directories containing `v*` versioned subdirectories are scanned in descending
/// semver order (highest version first, stable preferred over prerelease). Unsafe Windows
/// `.cmd`/`.bat` shims are refused with `UNSAFE_WINDOWS_BATCH_SHIM` (`CVE-2024-27980`).
///
/// Pure helper taking all inputs explicitly so unit tests can verify Windows and Unix
/// resolution conventions deterministically on any host OS.
pub fn resolve_binary_with(
    explicit: Option<&Path>,
    env_bin: Option<&str>,
    path_env: Option<&OsStr>,
    extra_dirs: &[PathBuf],
    is_windows: bool,
) -> Result<PathBuf, BeastSdkError> {
    let bin_name = binary_name_for_os(is_windows);
    let mut searched = Vec::new();
    let mut blocked_shim: Option<PathBuf> = None;
    let mut unwrapped_js_shim: Option<PathBuf> = None;

    if let Some(path) = explicit {
        validate_binary_path(path)?;
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        searched.push(path.to_path_buf());
    }

    if let Some(raw) = env_bin {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
            validate_binary_path(&candidate)?;
            if candidate.is_file() {
                return Ok(candidate);
            }
            searched.push(candidate);
        }
    }

    if let Some(paths) = path_env {
        for dir in std::env::split_paths(paths) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Ok(candidate);
            }
            if is_windows && let Some(shim) = find_windows_batch_shim(&dir) {
                if unwrapped_js_shim.is_none()
                    && let Some(js_shim) = find_npm_js_shim(&shim)
                {
                    unwrapped_js_shim = Some(js_shim);
                } else if blocked_shim.is_none() {
                    blocked_shim = Some(shim);
                }
            }
            searched.push(candidate);
        }
    }

    for dir in extra_dirs {
        for candidate in list_cache_candidates(dir, bin_name) {
            if candidate.is_file() {
                return Ok(candidate);
            }
            if is_windows
                && let Some(parent) = candidate.parent()
                && let Some(shim) = find_windows_batch_shim(parent)
            {
                if unwrapped_js_shim.is_none()
                    && let Some(js_shim) = find_npm_js_shim(&shim)
                {
                    unwrapped_js_shim = Some(js_shim);
                } else if blocked_shim.is_none() {
                    blocked_shim = Some(shim);
                }
            }
            searched.push(candidate);
        }
    }

    if let Some(js_shim) = unwrapped_js_shim {
        return Ok(js_shim);
    }

    if let Some(shim) = blocked_shim {
        return Err(BeastSdkError::UnsafeWindowsBatchShim {
            path: shim.clone(),
            envelope: Box::new(ErrorEnvelope::unsafe_windows_batch_shim(&shim)),
        });
    }

    Err(BeastSdkError::BinaryNotFound { searched })
}

/// Resolves a safe `(executable, prefix_args)` invocation tuple.
///
/// On Windows, when a `.cmd`/`.bat` npm shim on `PATH` points to a verified adjacent
/// `bin/bs.js`, this unwraps it to `(node.exe, vec![bs_js_path])` so `cmd.exe` is never
/// invoked. Unverifiable `.cmd`/`.bat` shims still fail with `UNSAFE_WINDOWS_BATCH_SHIM`.
pub fn resolve_invocation_with(
    explicit: Option<&Path>,
    env_bin: Option<&str>,
    path_env: Option<&OsStr>,
    extra_dirs: &[PathBuf],
    is_windows: bool,
) -> Result<(PathBuf, Vec<String>), BeastSdkError> {
    let resolved = resolve_binary_with(explicit, env_bin, path_env, extra_dirs, is_windows)?;
    if is_windows && is_js_script(&resolved) {
        let Some(node_exe) = find_node_executable(path_env, is_windows) else {
            return Err(BeastSdkError::BinaryNotFound {
                searched: vec![PathBuf::from("node.exe"), resolved],
            });
        };
        return Ok((node_exe, vec![resolved.to_string_lossy().into_owned()]));
    }
    Ok((resolved, Vec::new()))
}

/// Auto-resolves a safe `(executable, prefix_args)` invocation from the host environment.
pub fn resolve_invocation(
    explicit: Option<&Path>,
) -> Result<(PathBuf, Vec<String>), BeastSdkError> {
    let env_bin = std::env::var(BS_BIN_ENV)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var(BS_BINARY_PATH_ENV)
                .ok()
                .filter(|v| !v.trim().is_empty())
        });
    let path_env = std::env::var_os("PATH");
    let cache_dirs = default_cache_dirs();
    resolve_invocation_with(
        explicit,
        env_bin.as_deref(),
        path_env.as_deref(),
        &cache_dirs,
        cfg!(windows),
    )
}

/// Auto-resolves `bs` / `bs.exe` from the host environment.
pub fn resolve_binary(explicit: Option<&Path>) -> Result<PathBuf, BeastSdkError> {
    let env_bin = std::env::var(BS_BIN_ENV)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var(BS_BINARY_PATH_ENV)
                .ok()
                .filter(|v| !v.trim().is_empty())
        });
    let path_env = std::env::var_os("PATH");
    let cache_dirs = default_cache_dirs();
    resolve_binary_with(
        explicit,
        env_bin.as_deref(),
        path_env.as_deref(),
        &cache_dirs,
        cfg!(windows),
    )
}

/// High-level client for invoking Beast Search (`bs`) with hooks and typed builders.
#[derive(Clone)]
pub struct BeastClient {
    binary: PathBuf,
    prefix_args: Vec<String>,
    runner: Arc<dyn CommandRunner>,
    hooks: Vec<Arc<dyn SdkHook>>,
    timeout: Option<Duration>,
}

impl BeastClient {
    /// Creates a client after auto-resolving `bs` / `bs.exe` (or unwrapping a verified npm `bin/bs.js` shim on Windows).
    pub fn new() -> Result<Self, BeastSdkError> {
        let (binary, prefix_args) = resolve_invocation(None)?;
        let mut client = Self::from_binary(binary);
        client.prefix_args = prefix_args;
        Ok(client)
    }

    /// Creates a client targeting an explicit `bs` binary path (without probing `PATH`).
    #[must_use]
    pub fn from_binary(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            prefix_args: Vec::new(),
            runner: Arc::new(StdProcessRunner),
            hooks: Vec::new(),
            timeout: Some(DEFAULT_TIMEOUT),
        }
    }

    /// Creates a client using an explicit override if provided, otherwise auto-resolving.
    pub fn with_optional_binary(explicit: Option<&Path>) -> Result<Self, BeastSdkError> {
        let (binary, prefix_args) = resolve_invocation(explicit)?;
        let mut client = Self::from_binary(binary);
        client.prefix_args = prefix_args;
        Ok(client)
    }

    /// Overrides the subprocess runner (useful for offline unit testing).
    #[must_use]
    pub fn with_runner(mut self, runner: Arc<dyn CommandRunner>) -> Self {
        self.runner = runner;
        self
    }

    /// Appends a lifecycle hook executed in registration order.
    #[must_use]
    pub fn with_hook(mut self, hook: Arc<dyn SdkHook>) -> Self {
        self.hooks.push(hook);
        self
    }

    /// Sets a default timeout hint passed to [`CommandRequest::timeout_ms`].
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Disables the default timeout (caller opts into no timeout).
    #[must_use]
    pub fn without_timeout(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// Returns the resolved binary path.
    #[must_use]
    pub fn binary(&self) -> &Path {
        &self.binary
    }

    /// Returns any prefix arguments prepended before command args (e.g., unwrapped `bin/bs.js`).
    #[must_use]
    pub fn prefix_args(&self) -> &[String] {
        &self.prefix_args
    }

    /// Returns the configured default timeout, if any.
    #[must_use]
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout
    }

    /// Executes a [`CommandRequest`] through registered hooks and the configured runner.
    pub fn execute(&self, mut req: CommandRequest) -> Result<CommandResponse, BeastSdkError> {
        if req.timeout_ms.is_none()
            && let Some(t) = self.timeout
        {
            req = req.with_timeout(t);
        }

        if let Err(err) = validate_binary_path(&self.binary) {
            for hook in &self.hooks {
                hook.on_error(&req, &err);
            }
            return Err(err);
        }

        for hook in &self.hooks {
            if let Err(reason) = hook.before_call(&req) {
                let err = BeastSdkError::HookAborted {
                    hook: hook.name().to_string(),
                    reason,
                };
                for h in &self.hooks {
                    h.on_error(&req, &err);
                }
                return Err(err);
            }
        }

        let exec_req;
        let runner_req = if self.prefix_args.is_empty() {
            &req
        } else {
            let mut full_args = Vec::with_capacity(self.prefix_args.len() + req.args.len());
            full_args.extend(self.prefix_args.iter().cloned());
            full_args.extend(req.args.iter().cloned());
            exec_req = CommandRequest {
                command: req.command.clone(),
                args: full_args,
                timeout_ms: req.timeout_ms,
            };
            &exec_req
        };

        let raw = match self.runner.run(&self.binary, runner_req) {
            Ok(out) => out,
            Err(err) => {
                for hook in &self.hooks {
                    hook.on_error(&req, &err);
                }
                return Err(err);
            }
        };

        if raw.exit_code != 0 {
            let envelope = ErrorEnvelope::parse_from_output(&raw.stderr)
                .or_else(|| ErrorEnvelope::parse_from_output(&raw.stdout))
                .map(Box::new);
            let err = BeastSdkError::ProcessFailed {
                command: req.command.clone(),
                code: Some(raw.exit_code),
                envelope,
                stderr: raw.stderr.trim().to_string(),
            };
            for hook in &self.hooks {
                hook.on_error(&req, &err);
            }
            return Err(err);
        }

        let wants_json = req.args.iter().any(|a| a == "--json");
        let json = if wants_json {
            let trimmed = raw.stdout.trim();
            match serde_json::from_str::<serde_json::Value>(trimmed) {
                Ok(value) => Some(value),
                Err(e) => {
                    let err = BeastSdkError::InvalidResponse(format!(
                        "command '{}' returned malformed JSON on exit 0: {e}",
                        req.command
                    ));
                    for hook in &self.hooks {
                        hook.on_error(&req, &err);
                    }
                    return Err(err);
                }
            }
        } else {
            None
        };

        let response = CommandResponse {
            command: req.command.clone(),
            args: req.args.clone(),
            stdout: raw.stdout,
            stderr: raw.stderr,
            exit_code: raw.exit_code,
            elapsed_ms: raw.elapsed_ms,
            json,
        };

        for hook in &self.hooks {
            hook.after_call(&req, &response);
        }

        Ok(response)
    }

    // --- Core typed command wrappers ---

    pub fn search(
        &self,
        query: &str,
        opts: &SearchOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "search",
            build_search_args(query, opts),
        ))
    }

    pub fn fetch(&self, url: &str, opts: &FetchOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("fetch", build_fetch_args(url, opts)))
    }

    pub fn extract(&self, opts: &ExtractOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("extract", build_extract_args(opts)))
    }

    pub fn docs(&self, target: &str, opts: &DocsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("docs", build_docs_args(target, opts)))
    }

    pub fn research(
        &self,
        query: &str,
        opts: &ResearchOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "research",
            build_research_args(query, opts),
        ))
    }

    pub fn jobs(&self, opts: &JobsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("jobs", build_jobs_args(opts)))
    }

    pub fn papers(
        &self,
        query: &str,
        opts: &PapersOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "papers",
            build_papers_args(query, opts),
        ))
    }

    pub fn audit(&self, url: &str, opts: &AuditOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("audit", build_audit_args(url, opts)))
    }

    pub fn hunter(
        &self,
        target: Option<&str>,
        opts: &HunterOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "hunter",
            build_hunter_args(target, opts),
        ))
    }

    pub fn local(&self, opts: &LocalOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("local", build_local_args(opts)))
    }

    pub fn colors(&self, opts: &ColorsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("colors", build_colors_args(opts)))
    }

    pub fn pkg(&self, opts: &PkgOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("pkg", build_pkg_args(opts)))
    }

    pub fn git(&self, opts: &GitOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("git", build_git_args(opts)))
    }

    // --- Wave D & Wave E domain wrappers ---

    pub fn academia_uni(
        &self,
        query: &str,
        opts: &AcademiaUniOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "academia",
            build_academia_uni_args(query, opts),
        ))
    }

    pub fn academia_scholarships(
        &self,
        opts: &AcademiaScholarshipsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "academia",
            build_academia_scholarships_args(opts),
        ))
    }

    pub fn academia_tests(
        &self,
        opts: &AcademiaTestsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "academia",
            build_academia_tests_args(opts),
        ))
    }

    pub fn academia_visa(
        &self,
        opts: &AcademiaVisaOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "academia",
            build_academia_visa_args(opts),
        ))
    }

    pub fn academia_exchanges(
        &self,
        opts: &AcademiaExchangesOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "academia",
            build_academia_exchanges_args(opts),
        ))
    }

    pub fn startups(
        &self,
        query: &str,
        opts: &StartupsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "startups",
            build_startups_args(query, opts),
        ))
    }

    pub fn communities(
        &self,
        query: &str,
        opts: &CommunitiesOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "communities",
            build_communities_args(query, opts),
        ))
    }

    pub fn music(
        &self,
        query: &str,
        opts: &MusicOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("music", build_music_args(query, opts)))
    }

    pub fn sponsors(
        &self,
        query: &str,
        opts: &SponsorsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "sponsors",
            build_sponsors_args(query, opts),
        ))
    }

    pub fn investors(
        &self,
        query: &str,
        opts: &InvestorsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "investors",
            build_investors_args(query, opts),
        ))
    }

    pub fn visas(
        &self,
        country: &str,
        opts: &VisasOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "visas",
            build_visas_args(country, opts),
        ))
    }

    /// Runs `bs shop <query> [options]`.
    pub fn shop(&self, query: &str, opts: &ShopOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("shop", build_shop_args(query, opts)))
    }

    /// Runs `bs deals [query] [options]`.
    pub fn deals(
        &self,
        query: Option<&str>,
        opts: &DealsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("deals", build_deals_args(query, opts)))
    }

    // --- v0.3.0 domain wrappers ---

    /// Runs `bs prospects <query> [options]` (Lead Finder).
    pub fn prospects(
        &self,
        query: &str,
        opts: &ProspectsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "prospects",
            build_prospects_args(query, opts),
        ))
    }

    /// Runs `bs legal [query] [options]`.
    pub fn legal(
        &self,
        query: Option<&str>,
        opts: &LegalOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("legal", build_legal_args(query, opts)))
    }

    /// Runs `bs safety <query> [options]` (Consumer Safety).
    pub fn safety(
        &self,
        query: &str,
        opts: &SafetyOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "safety",
            build_safety_args(query, opts),
        ))
    }

    /// Runs `bs watch status [options]`.
    pub fn watch_status(
        &self,
        opts: &WatchStatusOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("watch", build_watch_status_args(opts)))
    }

    /// Runs `bs watch price <key> [options]`.
    pub fn watch_price(
        &self,
        key: &str,
        opts: &WatchPriceOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "watch",
            build_watch_price_args(key, opts),
        ))
    }

    /// Runs `bs watch page <key> [options]`.
    pub fn watch_page(
        &self,
        key: &str,
        opts: &WatchPageOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "watch",
            build_watch_page_args(key, opts),
        ))
    }

    // --- v0.5.0 parity domain wrappers ---

    /// Runs `bs search-batch <queries...> [options]`.
    pub fn search_batch(
        &self,
        queries: &[String],
        opts: &SearchBatchOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "search-batch",
            build_search_batch_args(queries, opts),
        ))
    }

    /// Runs `bs crawl <url> [options]`.
    pub fn crawl(&self, url: &str, opts: &CrawlOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("crawl", build_crawl_args(url, opts)))
    }

    /// Runs `bs map <url> [options]`.
    pub fn map(&self, url: &str, opts: &MapOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("map", build_map_args(url, opts)))
    }

    /// Runs `bs batch <spec> [options]`.
    pub fn batch(&self, spec: &str, opts: &BatchOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("batch", build_batch_args(spec, opts)))
    }

    /// Runs `bs dataset <query> [options]`.
    pub fn dataset(
        &self,
        query: &str,
        opts: &DatasetOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "dataset",
            build_dataset_args(query, opts),
        ))
    }

    /// Runs `bs vuln [query] [options]`.
    pub fn vuln(
        &self,
        query: Option<&str>,
        opts: &VulnOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("vuln", build_vuln_args(query, opts)))
    }

    /// Runs `bs site-check <url> [options]`.
    pub fn site_check(
        &self,
        url: &str,
        opts: &SiteCheckOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "site-check",
            build_site_check_args(url, opts),
        ))
    }

    /// Runs `bs ui [query] [options]`.
    pub fn ui(&self, opts: &UiOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("ui", build_ui_args(opts)))
    }

    /// Runs `bs fonts [query] [options]`.
    pub fn fonts(&self, opts: &FontsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("fonts", build_fonts_args(opts)))
    }

    /// Runs `bs apis [query] [options]`.
    pub fn apis(&self, opts: &ApisOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("apis", build_apis_args(opts)))
    }

    /// Runs `bs free [query] [options]`.
    pub fn free(&self, opts: &FreeOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("free", build_free_args(opts)))
    }

    /// Runs `bs skill-search <target> [options]`.
    pub fn skill_search(
        &self,
        target: &str,
        opts: &SkillSearchOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "skill-search",
            build_skill_search_args(target, opts),
        ))
    }

    /// Runs `bs mcp-search <target> [options]`.
    pub fn mcp_search(
        &self,
        target: &str,
        opts: &SkillSearchOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "mcp-search",
            build_mcp_search_args(target, opts),
        ))
    }

    /// Runs `bs design [url] [options]`.
    pub fn design(&self, opts: &DesignOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("design", build_design_args(opts)))
    }

    /// Runs `bs linkedin <query> [options]`.
    pub fn linkedin(
        &self,
        query: &str,
        opts: &LinkedinOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "linkedin",
            build_linkedin_args(query, opts),
        ))
    }

    /// Runs `bs tiktok <query> [options]`.
    pub fn tiktok(
        &self,
        query: &str,
        opts: &TiktokOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "tiktok",
            build_tiktok_args(query, opts),
        ))
    }

    /// Runs `bs auth <action> [provider] [options]`.
    pub fn auth(&self, opts: &AuthOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("auth", build_auth_args(opts)))
    }

    /// Runs `bs analytics [action] [options]`.
    pub fn analytics(&self, opts: &AnalyticsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("analytics", build_analytics_args(opts)))
    }

    /// Runs `bs config sources <action> [arg] [options]`.
    pub fn sources(&self, opts: &SourcesOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("config", build_sources_args(opts)))
    }

    /// Runs `bs hook <action> [target] [options]`.
    pub fn hook(&self, opts: &HookOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("hook", build_hook_args(opts)))
    }

    /// Runs `bs markets [query] [options]`.
    pub fn markets(&self, opts: &MarketsOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("markets", build_markets_args(opts)))
    }

    // --- Additional v0.5.0 domain wrappers (full 53-action parity) ---
    // Note: `fetch_batch` is MCP-only (`bs_run(action="fetch_batch")`) and has no standalone CLI subcommand.

    /// Runs `bs media <query> [options]`.
    pub fn media(
        &self,
        query: &str,
        opts: &MediaOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("media", build_media_args(query, opts)))
    }

    /// Runs `bs news [query] [options]` (forwards `--topic` when set, matching `S5`).
    pub fn news(
        &self,
        query: Option<&str>,
        opts: &NewsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("news", build_news_args(query, opts)))
    }

    /// Runs `bs maps [query] [options]`.
    pub fn maps(
        &self,
        query: Option<&str>,
        opts: &MapsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("maps", build_maps_args(query, opts)))
    }

    /// Runs `bs intent <topic> [options]`.
    pub fn intent(
        &self,
        topic: &str,
        opts: &IntentOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "intent",
            build_intent_args(topic, opts),
        ))
    }

    /// Runs `bs patents <query> [options]`.
    pub fn patents(
        &self,
        query: &str,
        opts: &PatentsOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "patents",
            build_patents_args(query, opts),
        ))
    }

    /// Runs `bs books <query> [options]`.
    pub fn books(
        &self,
        query: &str,
        opts: &BooksOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("books", build_books_args(query, opts)))
    }

    /// Runs `bs reddit <query> [options]`.
    pub fn reddit(
        &self,
        query: &str,
        opts: &RedditOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "reddit",
            build_reddit_args(query, opts),
        ))
    }

    /// Runs `bs x <query> [options]`.
    pub fn x(&self, query: &str, opts: &XOptions) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("x", build_x_args(query, opts)))
    }

    /// Runs `bs youtube <query> [options]`.
    pub fn youtube(
        &self,
        query: &str,
        opts: &YoutubeOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "youtube",
            build_youtube_args(query, opts),
        ))
    }

    /// Runs `bs insta <query> [options]`.
    pub fn insta(
        &self,
        query: &str,
        opts: &InstaOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new("insta", build_insta_args(query, opts)))
    }

    /// Runs `bs facebook <query> [options]`.
    pub fn facebook(
        &self,
        query: &str,
        opts: &FacebookOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "facebook",
            build_facebook_args(query, opts),
        ))
    }

    /// Runs `bs doomscroll <topic> [options]`. Rejects empty/whitespace topics (`S2`).
    pub fn doomscroll(
        &self,
        topic: &str,
        opts: &DoomscrollOptions,
    ) -> Result<CommandResponse, BeastSdkError> {
        if topic.trim().is_empty() {
            return Err(BeastSdkError::InvalidConfig(
                "doomscroll topic must not be empty".to_string(),
            ));
        }
        self.execute(CommandRequest::new(
            "doomscroll",
            build_doomscroll_args(topic, opts),
        ))
    }

    // --- Wave D config sources helpers ---

    /// Lists configured overlay sources via `bs config sources list`.
    pub fn config_sources_list(&self) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "config",
            vec!["config".into(), "sources".into(), "list".into()],
        ))
    }

    /// Initializes a starter overlay source template via `bs config sources init <name>`.
    pub fn config_sources_init(&self, name: &str) -> Result<CommandResponse, BeastSdkError> {
        if name.trim().is_empty() {
            return Err(BeastSdkError::InvalidConfig(
                "overlay source name must not be empty".to_string(),
            ));
        }
        self.execute(CommandRequest::new(
            "config",
            vec![
                "config".into(),
                "sources".into(),
                "init".into(),
                name.trim().into(),
            ],
        ))
    }

    /// Validates one or all overlay source files via `bs config sources validate [name]`.
    pub fn config_sources_validate(
        &self,
        name: Option<&str>,
    ) -> Result<CommandResponse, BeastSdkError> {
        let mut args = vec!["config".into(), "sources".into(), "validate".into()];
        if let Some(n) = name {
            let trimmed = n.trim();
            if !trimmed.is_empty() {
                args.push(trimmed.into());
            }
        }
        self.execute(CommandRequest::new("config", args))
    }

    /// Imports OPML 2.0 feeds into `news.toml` via `bs config sources import-opml <file>`.
    pub fn config_sources_import_opml(
        &self,
        file: &Path,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "config",
            vec![
                "config".into(),
                "sources".into(),
                "import-opml".into(),
                file.display().to_string(),
            ],
        ))
    }

    /// Exports active `news` overlay feeds to OPML 2.0 via `bs config sources export-opml <file>`.
    pub fn config_sources_export_opml(
        &self,
        file: &Path,
    ) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "config",
            vec![
                "config".into(),
                "sources".into(),
                "export-opml".into(),
                file.display().to_string(),
            ],
        ))
    }

    // --- Wave 5 config helpers ---

    /// Reads a single dot-key from persistent `config.toml` via `bs config get <key>`.
    pub fn config_get(&self, key: &str) -> Result<String, BeastSdkError> {
        if key.trim().is_empty() {
            return Err(BeastSdkError::InvalidConfig(
                "config key must not be empty".to_string(),
            ));
        }
        let res = self.execute(CommandRequest::new(
            "config",
            vec!["config".into(), "get".into(), key.trim().into()],
        ))?;
        Ok(res.stdout.trim().to_string())
    }

    /// Writes a single dot-key in persistent `config.toml` via `bs config set <key> <value>`.
    pub fn config_set(&self, key: &str, value: &str) -> Result<CommandResponse, BeastSdkError> {
        if key.trim().is_empty() {
            return Err(BeastSdkError::InvalidConfig(
                "config key must not be empty".to_string(),
            ));
        }
        self.execute(CommandRequest::new(
            "config",
            vec![
                "config".into(),
                "set".into(),
                key.trim().into(),
                value.into(),
            ],
        ))
    }

    /// Lists all `key = value` pairs from `bs config list`.
    pub fn config_list(&self) -> Result<Vec<(String, String)>, BeastSdkError> {
        let res = self.execute(CommandRequest::new(
            "config",
            vec!["config".into(), "list".into()],
        ))?;
        let mut pairs = Vec::new();
        for line in res.stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                pairs.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        Ok(pairs)
    }

    /// Resets persistent configuration to defaults via `bs config reset`.
    pub fn config_reset(&self) -> Result<CommandResponse, BeastSdkError> {
        self.execute(CommandRequest::new(
            "config",
            vec!["config".into(), "reset".into()],
        ))
    }

    // --- v0.5.0 read-only runtime asset status ---

    /// Queries read-only local runtime asset status via `bs status --json`.
    ///
    /// Matches `schema/runtime_assets_status_v050.json` (`additionalProperties: false`).
    pub fn runtime_assets_status(&self) -> Result<RuntimeAssetsStatus, BeastSdkError> {
        let res = self.execute(CommandRequest::new(
            "status",
            vec!["status".into(), "--json".into()],
        ))?;
        let parsed = if let Some(val) = res.json {
            serde_json::from_value::<RuntimeAssetsStatus>(val)
        } else {
            serde_json::from_str::<RuntimeAssetsStatus>(res.stdout.trim())
        };
        parsed.map_err(|err| {
            BeastSdkError::InvalidResponse(format!("invalid runtime_assets_status payload: {err}"))
        })
    }
}

// --- Pure argv builders ---

#[must_use]
pub fn build_search_args(query: &str, opts: &SearchOptions) -> Vec<String> {
    let mut args = vec!["search".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_fetch_args(url: &str, opts: &FetchOptions) -> Vec<String> {
    let mut args = vec!["fetch".to_string(), url.to_string()];
    if let Some(ref fmt) = opts.format {
        args.push("--format".into());
        args.push(fmt.clone());
    }
    if let Some(ref css) = opts.css {
        args.push("--css".into());
        args.push(css.clone());
    }
    if let Some(ref imp) = opts.impersonate {
        args.push("--impersonate".into());
        args.push(imp.clone());
    }
    if opts.no_fallbacks {
        args.push("--no-fallbacks".into());
    }
    if opts.no_challenges {
        args.push("--no-challenges".into());
    }
    if let Some(ms) = opts.timeout_ms {
        args.push("--timeout".into());
        args.push(ms.to_string());
    }
    if opts.raw {
        args.push("--raw".into());
    }
    if opts.outline {
        args.push("--outline".into());
    }
    if opts.no_links {
        args.push("--no-links".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_extract_args(opts: &ExtractOptions) -> Vec<String> {
    let mut args = vec![
        "extract".to_string(),
        opts.method.trim().to_ascii_lowercase(),
        opts.url.clone(),
        opts.out.display().to_string(),
    ];
    if let Some(ref css) = opts.css_selector {
        args.push("--css-selector".into());
        args.push(css.clone());
    }
    if let Some(main_only) = opts.main_only {
        args.push("--main-only".into());
        args.push(main_only.to_string());
    }
    for h in &opts.headers {
        args.push("--header".into());
        args.push(h.clone());
    }
    if let Some(ref data) = opts.data {
        args.push("--data".into());
        args.push(data.clone());
    }
    if let Some(ref json_body) = opts.json_body {
        args.push("--json-body".into());
        args.push(json_body.clone());
    }
    if let Some(ref cookies) = opts.cookies {
        args.push("--cookies".into());
        args.push(cookies.clone());
    }
    if let Some(ref imp) = opts.impersonate {
        args.push("--impersonate".into());
        args.push(imp.clone());
    }
    if let Some(t) = opts.timeout_secs {
        args.push("--timeout".into());
        args.push(t.to_string());
    }
    args
}

#[must_use]
pub fn build_docs_args(target: &str, opts: &DocsOptions) -> Vec<String> {
    let mut args = vec!["docs".to_string(), target.to_string()];
    if let Some(ref q) = opts.query {
        args.push("--query".into());
        args.push(q.clone());
    }
    if let Some(ref v) = opts.version {
        args.push("--version".into());
        args.push(v.clone());
    }
    if let Some(ref eco) = opts.ecosystem {
        args.push("--ecosystem".into());
        args.push(eco.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_research_args(query: &str, opts: &ResearchOptions) -> Vec<String> {
    let mut args = vec!["research".to_string(), query.to_string()];
    if let Some(depth) = opts.depth {
        args.push("--depth".into());
        args.push(depth.to_string());
    }
    if let Some(pd) = opts.per_domain {
        args.push("--per-domain".into());
        args.push(pd.to_string());
    }
    if opts.no_academic {
        args.push("--no-academic".into());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref country) = opts.country {
        args.push("--country".into());
        args.push(country.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_jobs_args(opts: &JobsOptions) -> Vec<String> {
    let mut args = vec!["jobs".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref c) = opts.company {
        args.push("--company".into());
        args.push(c.clone());
    }
    if let Some(ref country) = opts.country {
        args.push("--country".into());
        args.push(country.clone());
    }
    if let Some(ref region) = opts.region {
        args.push("--region".into());
        args.push(region.clone());
    }
    if opts.remote {
        args.push("--remote".into());
    }
    if opts.ats_only {
        args.push("--ats-only".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_papers_args(query: &str, opts: &PapersOptions) -> Vec<String> {
    let mut args = vec!["papers".to_string(), query.to_string()];
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_audit_args(url: &str, opts: &AuditOptions) -> Vec<String> {
    let mut args = vec!["audit".to_string(), url.to_string()];
    if opts.keywords {
        args.push("--keywords".into());
    }
    if opts.cro {
        args.push("--cro".into());
    }
    if let Some(max) = opts.max_graph_pages {
        args.push("--max-graph-pages".into());
        args.push(max.to_string());
    }
    if let Some(ref db) = opts.graph_db {
        args.push("--graph-db".into());
        args.push(db.display().to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_hunter_args(target: Option<&str>, opts: &HunterOptions) -> Vec<String> {
    let mut args = vec!["hunter".to_string()];
    if let Some(t) = target {
        args.push(t.to_string());
    }
    if opts.handle {
        args.push("--handle".into());
    }
    if opts.rdap {
        args.push("--rdap".into());
    }
    if opts.subdomains {
        args.push("--subdomains".into());
    }
    if opts.tech {
        args.push("--tech".into());
    }
    if opts.ioc {
        args.push("--ioc".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_local_args(opts: &LocalOptions) -> Vec<String> {
    let mut args = vec!["local".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if opts.sessions {
        args.push("--sessions".into());
    }
    for root in &opts.allow_local_roots {
        args.push("--allow-local-root".into());
        args.push(root.display().to_string());
    }
    if opts.watch {
        args.push("--watch".into());
    }
    if let Some(ref p) = opts.props {
        args.push("--props".into());
        args.push(p.display().to_string());
    }
    if opts.all_drives {
        args.push("--all-drives".into());
    }
    if let Some(ref p) = opts.list_archive {
        args.push("--list-archive".into());
        args.push(p.display().to_string());
    }
    if opts.duplicates {
        args.push("--duplicates".into());
    }
    if let Some(ref p) = opts.scan {
        args.push("--scan".into());
        args.push(p.display().to_string());
    }
    if opts.check_scanners {
        args.push("--check-scanners".into());
    }
    if let Some(ref p) = opts.git_status {
        args.push("--git-status".into());
        args.push(p.display().to_string());
    }
    if let Some(ref mode) = opts.mode {
        args.push("--mode".into());
        args.push(mode.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_colors_args(opts: &ColorsOptions) -> Vec<String> {
    let mut args = vec!["colors".to_string(), opts.action.clone()];
    if let Some(ref a) = opts.a {
        args.push(a.clone());
    }
    if let Some(ref b) = opts.b {
        args.push(b.clone());
    }
    if let Some(ref scheme) = opts.scheme {
        args.push("--scheme".into());
        args.push(scheme.clone());
    }
    if let Some(ratio) = opts.ratio {
        args.push("--ratio".into());
        args.push(ratio.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_pkg_args(opts: &PkgOptions) -> Vec<String> {
    let mut args = vec!["pkg".to_string()];
    if let Some(ref name) = opts.name {
        args.push(name.clone());
    }
    if let Some(ref eco) = opts.ecosystem {
        args.push("--ecosystem".into());
        args.push(eco.clone());
    }
    if let Some(ref manifest) = opts.manifest {
        args.push("--manifest".into());
        args.push(manifest.display().to_string());
    }
    if let Some(adv) = opts.advisories {
        args.push("--advisories".into());
        args.push(adv.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_git_args(opts: &GitOptions) -> Vec<String> {
    let mut args = vec!["git".to_string(), opts.target.clone()];
    if let Some(ref targ) = opts.target_arg {
        args.push(targ.clone());
    }
    if opts.ingest {
        args.push("--ingest".into());
    }
    if opts.compress {
        args.push("--compress".into());
    }
    if opts.diagram {
        args.push("--diagram".into());
    }
    if opts.wiki {
        args.push("--wiki".into());
    }
    if opts.reverse {
        args.push("--reverse".into());
    }
    if let Some(ref hf) = opts.history_file {
        args.push("--history".into());
        args.push(hf.clone());
    }
    if let Some(ref reg) = opts.search_registry {
        args.push("--search".into());
        args.push(reg.clone());
    }
    if let Some(ref branch) = opts.branch {
        args.push("--branch".into());
        args.push(branch.clone());
    }
    if let Some(ref subpath) = opts.subpath {
        args.push("--subpath".into());
        args.push(subpath.clone());
    }
    if opts.awesome {
        args.push("--awesome".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_academia_uni_args(query: &str, opts: &AcademiaUniOptions) -> Vec<String> {
    let mut args = vec!["academia".to_string(), "uni".to_string(), query.to_string()];
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if opts.compare {
        args.push("--compare".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_academia_scholarships_args(opts: &AcademiaScholarshipsOptions) -> Vec<String> {
    let mut args = vec!["academia".to_string(), "scholarships".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if let Some(ref level) = opts.level {
        args.push("--level".into());
        args.push(level.clone());
    }
    if let Some(ref ics) = opts.ics {
        args.push("--ics".into());
        args.push(ics.display().to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_academia_tests_args(opts: &AcademiaTestsOptions) -> Vec<String> {
    let mut args = vec!["academia".to_string(), "tests".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if opts.live_dates {
        args.push("--live-dates".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_academia_visa_args(opts: &AcademiaVisaOptions) -> Vec<String> {
    let mut args = vec!["academia".to_string(), "visa".to_string()];
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_academia_exchanges_args(opts: &AcademiaExchangesOptions) -> Vec<String> {
    let mut args = vec!["academia".to_string(), "exchanges".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref region) = opts.region {
        args.push("--region".into());
        args.push(region.clone());
    }
    if let Some(ref level) = opts.level {
        args.push("--level".into());
        args.push(level.clone());
    }
    if opts.registries {
        args.push("--registries".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_startups_args(query: &str, opts: &StartupsOptions) -> Vec<String> {
    let mut args = vec!["startups".to_string(), query.to_string()];
    if let Some(ref mode) = opts.mode {
        args.push("--mode".into());
        args.push(mode.clone());
    }
    if let Some(ref batch) = opts.batch {
        args.push("--batch".into());
        args.push(batch.clone());
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if let Some(ref pt) = opts.program_type {
        args.push("--type".into());
        args.push(pt.clone());
    }
    if opts.open_only {
        args.push("--open-only".into());
    }
    if opts.equity_free {
        args.push("--equity-free".into());
    }
    if let Some(ref ics) = opts.ics {
        args.push("--ics".into());
        args.push(ics.display().to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_communities_args(query: &str, opts: &CommunitiesOptions) -> Vec<String> {
    let mut args = vec!["communities".to_string(), query.to_string()];
    if !opts.platforms.is_empty() {
        args.push("--platform".into());
        args.push(opts.platforms.join(","));
    }
    if let Some(ref persona) = opts.persona {
        args.push("--persona".into());
        args.push(persona.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_music_args(query: &str, opts: &MusicOptions) -> Vec<String> {
    let mut args = vec!["music".to_string(), query.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(ref source) = opts.source {
        args.push("--source".into());
        args.push(source.clone());
    }
    if let Some(ref artist) = opts.artist {
        args.push("--artist".into());
        args.push(artist.clone());
    }
    if let Some(ref lt) = opts.license_type {
        args.push("--license-type".into());
        args.push(lt.clone());
    }
    if let Some(ref audio_src) = opts.audio_source {
        args.push("--audio-source".into());
        args.push(audio_src.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_sponsors_args(query: &str, opts: &SponsorsOptions) -> Vec<String> {
    let mut args = vec!["sponsors".to_string(), query.to_string()];
    if let Some(ref handle) = opts.handle {
        args.push("--handle".into());
        args.push(handle.clone());
    }
    if let Some(ref url) = opts.url {
        args.push("--url".into());
        args.push(url.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_investors_args(query: &str, opts: &InvestorsOptions) -> Vec<String> {
    let mut args = vec!["investors".to_string(), query.to_string()];
    if let Some(ref stage) = opts.stage {
        args.push("--stage".into());
        args.push(stage.clone());
    }
    if let Some(ref sector) = opts.sector {
        args.push("--sector".into());
        args.push(sector.clone());
    }
    if let Some(ref geo) = opts.geo {
        args.push("--geo".into());
        args.push(geo.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_visas_args(country: &str, opts: &VisasOptions) -> Vec<String> {
    let mut args = vec!["visas".to_string(), "--country".into(), country.to_string()];
    if let Some(ref vt) = opts.visa_type {
        args.push("--type".into());
        args.push(vt.clone());
    }
    if opts.live {
        args.push("--live".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_shop_args(query: &str, opts: &ShopOptions) -> Vec<String> {
    let mut args = vec!["shop".to_string(), query.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if let Some(ref cur) = opts.currency {
        args.push("--currency".into());
        args.push(cur.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_deals_args(query: Option<&str>, opts: &DealsOptions) -> Vec<String> {
    let mut args = vec!["deals".to_string()];
    if let Some(q) = query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref reg) = opts.region {
        args.push("--region".into());
        args.push(reg.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_prospects_args(query: &str, opts: &ProspectsOptions) -> Vec<String> {
    let mut args = vec!["prospects".to_string(), query.to_string()];
    if let Some(ref mode) = opts.mode {
        args.push("--mode".into());
        args.push(mode.clone());
    }
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    if !opts.ats_slugs.is_empty() {
        args.push("--ats".into());
        args.push(opts.ats_slugs.join(","));
    }
    if let Some(ref app_id) = opts.app_id {
        args.push("--app-id".into());
        args.push(app_id.clone());
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_legal_args(query: Option<&str>, opts: &LegalOptions) -> Vec<String> {
    let mut args = vec!["legal".to_string()];
    if let Some(q) = query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if let Some(ref cc) = opts.country {
        args.push("--country".into());
        args.push(cc.clone());
    }
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.list_sources {
        args.push("--list-sources".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_safety_args(query: &str, opts: &SafetyOptions) -> Vec<String> {
    let mut args = vec!["safety".to_string()];
    if !query.trim().is_empty() {
        args.push(query.trim().to_string());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref country) = opts.country {
        args.push("--country".into());
        args.push(country.clone());
    }
    if let Some(ref region) = opts.region {
        args.push("--region".into());
        args.push(region.clone());
    }
    if let Some(year) = opts.year {
        args.push("--year".into());
        args.push(year.to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.list_sources {
        args.push("--list-sources".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_watch_status_args(opts: &WatchStatusOptions) -> Vec<String> {
    let mut args = vec!["watch".to_string(), "status".to_string()];
    if let Some(ref path) = opts.state_file {
        args.push("--state-file".into());
        args.push(path.display().to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_watch_price_args(key: &str, opts: &WatchPriceOptions) -> Vec<String> {
    let mut args = vec![
        "watch".to_string(),
        "price".to_string(),
        key.to_string(),
        "--price-cents".to_string(),
        opts.price_cents.to_string(),
    ];
    if let Some(ref cur) = opts.currency {
        args.push("--currency".into());
        args.push(cur.clone());
    }
    if let Some(ref stock) = opts.stock {
        args.push("--stock".into());
        args.push(stock.clone());
    }
    if let Some(ref url) = opts.url {
        args.push("--url".into());
        args.push(url.clone());
    }
    if let Some(ref path) = opts.state_file {
        args.push("--state-file".into());
        args.push(path.display().to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_watch_page_args(key: &str, opts: &WatchPageOptions) -> Vec<String> {
    let mut args = vec!["watch".to_string(), "page".to_string(), key.to_string()];
    if let Some(ref url) = opts.url {
        args.push("--url".into());
        args.push(url.clone());
    }
    if let Some(ref body) = opts.body {
        args.push("--body".into());
        args.push(body.clone());
    }
    if let Some(ref path) = opts.state_file {
        args.push("--state-file".into());
        args.push(path.display().to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_search_batch_args(queries: &[String], opts: &SearchBatchOptions) -> Vec<String> {
    let mut args = vec!["search-batch".to_string()];
    for q in queries {
        args.push(q.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_crawl_args(url: &str, opts: &CrawlOptions) -> Vec<String> {
    let mut args = vec!["crawl".to_string(), url.to_string()];
    if let Some(depth) = opts.depth {
        args.push("--depth".into());
        args.push(depth.to_string());
    }
    if let Some(max_pages) = opts.max_pages {
        args.push("--max-pages".into());
        args.push(max_pages.to_string());
    }
    if let Some(concurrency) = opts.concurrency {
        args.push("--concurrency".into());
        args.push(concurrency.to_string());
    }
    if let Some(ref out) = opts.out {
        args.push("--out".into());
        args.push(out.display().to_string());
    }
    if let Some(ref fmt) = opts.format {
        args.push("--format".into());
        args.push(fmt.clone());
    }
    if let Some(ref dir) = opts.crawldir {
        args.push("--crawldir".into());
        args.push(dir.display().to_string());
    }
    if opts.robots {
        args.push("--robots".into());
    }
    for domain in &opts.allowed_domains {
        args.push("--allowed-domain".into());
        args.push(domain.clone());
    }
    if let Some(ref css) = opts.css_selector {
        args.push("--css-selector".into());
        args.push(css.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_map_args(url: &str, opts: &MapOptions) -> Vec<String> {
    let mut args = vec!["map".to_string(), url.to_string()];
    if let Some(max_urls) = opts.max_urls {
        args.push("--max-urls".into());
        args.push(max_urls.to_string());
    }
    if opts.no_links {
        args.push("--no-links".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_batch_args(spec: &str, opts: &BatchOptions) -> Vec<String> {
    let mut args = vec!["batch".to_string(), spec.to_string()];
    if opts.compact {
        args.push("--compact".into());
    }
    if opts.no_fallbacks {
        args.push("--no-fallbacks".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_dataset_args(query: &str, opts: &DatasetOptions) -> Vec<String> {
    let mut args = vec!["dataset".to_string(), query.to_string()];
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.preview {
        args.push("--preview".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_vuln_args(query: Option<&str>, opts: &VulnOptions) -> Vec<String> {
    let mut args = vec!["vuln".to_string()];
    if let Some(q) = query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if let Some(ref sbom) = opts.sbom_file {
        args.push("--sbom-file".into());
        args.push(sbom.display().to_string());
    }
    if let Some(ref fmt) = opts.format {
        args.push("--format".into());
        args.push(fmt.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_site_check_args(url: &str, opts: &SiteCheckOptions) -> Vec<String> {
    let mut args = vec!["site-check".to_string(), url.to_string()];
    if !opts.checks.is_empty() {
        args.push("--checks".into());
        args.push(opts.checks.join(","));
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_ui_args(opts: &UiOptions) -> Vec<String> {
    let mut args = vec!["ui".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref fw) = opts.framework {
        args.push("--framework".into());
        args.push(fw.clone());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref style) = opts.style {
        args.push("--style".into());
        args.push(style.clone());
    }
    if let Some(ref theme) = opts.theme {
        args.push("--theme".into());
        args.push(theme.clone());
    }
    if opts.cro {
        args.push("--cro".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_fonts_args(opts: &FontsOptions) -> Vec<String> {
    let mut args = vec!["fonts".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref src) = opts.source {
        args.push("--source".into());
        args.push(src.clone());
    }
    if let Some(ref pairing) = opts.pairing {
        args.push("--pairing".into());
        args.push(pairing.clone());
    }
    if opts.fontsource {
        args.push("--fontsource".into());
    }
    if opts.scale {
        args.push("--scale".into());
    }
    if opts.hygiene {
        args.push("--hygiene".into());
    }
    if let Some(base_px) = opts.base_px {
        args.push("--base-px".into());
        args.push(base_px.to_string());
    }
    if let Some(ref ratio) = opts.ratio {
        args.push("--ratio".into());
        args.push(ratio.clone());
    }
    if let Some(min_vp) = opts.min_vp {
        args.push("--min-vp".into());
        args.push(min_vp.to_string());
    }
    if let Some(max_vp) = opts.max_vp {
        args.push("--max-vp".into());
        args.push(max_vp.to_string());
    }
    if let Some(font_size) = opts.font_size {
        args.push("--font-size".into());
        args.push(font_size.to_string());
    }
    if let Some(line_height) = opts.line_height {
        args.push("--line-height".into());
        args.push(line_height.to_string());
    }
    if let Some(measure) = opts.measure {
        args.push("--measure".into());
        args.push(measure.to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_apis_args(opts: &ApisOptions) -> Vec<String> {
    let mut args = vec!["apis".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if opts.no_auth {
        args.push("--no-auth".into());
    }
    if opts.https {
        args.push("--https".into());
    }
    if let Some(ref cors) = opts.cors {
        args.push("--cors".into());
        args.push(cors.clone());
    }
    if opts.check {
        args.push("--check".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_free_args(opts: &FreeOptions) -> Vec<String> {
    let mut args = vec!["free".to_string()];
    if let Some(ref q) = opts.query {
        args.push(q.clone());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(ref sub) = opts.subcategory {
        args.push("--subcategory".into());
        args.push(sub.clone());
    }
    if opts.stack {
        args.push("--stack".into());
    }
    if opts.compare {
        args.push("--compare".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_skill_search_args(target: &str, opts: &SkillSearchOptions) -> Vec<String> {
    let mut args = vec!["skill-search".to_string(), target.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(ref pin) = opts.pin {
        args.push("--pin".into());
        args.push(pin.display().to_string());
    }
    if let Some(ref verify_pin) = opts.verify_pin {
        args.push("--verify-pin".into());
        args.push(verify_pin.display().to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_mcp_search_args(target: &str, opts: &SkillSearchOptions) -> Vec<String> {
    let mut args = vec!["mcp-search".to_string(), target.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(ref pin) = opts.pin {
        args.push("--pin".into());
        args.push(pin.display().to_string());
    }
    if let Some(ref verify_pin) = opts.verify_pin {
        args.push("--verify-pin".into());
        args.push(verify_pin.display().to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_design_args(opts: &DesignOptions) -> Vec<String> {
    let mut args = vec!["design".to_string()];
    if let Some(ref url) = opts.url {
        args.push(url.clone());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if let Some(width) = opts.width {
        args.push("--width".into());
        args.push(width.to_string());
    }
    if let Some(height) = opts.height {
        args.push("--height".into());
        args.push(height.to_string());
    }
    if let Some(ref lint) = opts.lint {
        args.push("--lint".into());
        args.push(lint.display().to_string());
    }
    if let Some(ref export) = opts.export {
        args.push("--export".into());
        args.push(export.clone());
    }
    if let Some(ref patterns) = opts.patterns {
        args.push("--patterns".into());
        args.push(patterns.clone());
    }
    if opts.breakpoints {
        args.push("--breakpoints".into());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_linkedin_args(query: &str, opts: &LinkedinOptions) -> Vec<String> {
    let mut args = vec!["linkedin".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_tiktok_args(query: &str, opts: &TiktokOptions) -> Vec<String> {
    let mut args = vec!["tiktok".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_auth_args(opts: &AuthOptions) -> Vec<String> {
    let mut args = vec!["auth".to_string(), opts.action.clone()];
    if let Some(ref provider) = opts.provider {
        args.push(provider.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_analytics_args(opts: &AnalyticsOptions) -> Vec<String> {
    let mut args = vec!["analytics".to_string()];
    if let Some(ref action) = opts.action {
        args.push(action.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_sources_args(opts: &SourcesOptions) -> Vec<String> {
    let mut args = vec![
        "config".to_string(),
        "sources".to_string(),
        opts.action.clone(),
    ];
    if let Some(ref arg) = opts.arg {
        args.push(arg.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_hook_args(opts: &HookOptions) -> Vec<String> {
    let mut args = vec!["hook".to_string(), opts.action.clone()];
    if let Some(ide) = opts.ide.as_deref().or(opts.target.as_deref()) {
        let trimmed = ide.trim();
        if !trimmed.is_empty() {
            args.push("--ide".into());
            args.push(trimmed.to_string());
        }
    }
    args
}

#[must_use]
pub fn build_markets_args(opts: &MarketsOptions) -> Vec<String> {
    let mut args = vec!["markets".to_string()];
    if let Some(ref q) = opts.query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_media_args(query: &str, opts: &MediaOptions) -> Vec<String> {
    let mut args = vec!["media".to_string(), query.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    if let Some(ref lic) = opts.license {
        args.push("--license".into());
        args.push(lic.clone());
    }
    if let Some(ref cat) = opts.category {
        args.push("--category".into());
        args.push(cat.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_news_args(query: Option<&str>, opts: &NewsOptions) -> Vec<String> {
    let mut args = vec!["news".to_string()];
    if let Some(q) = query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    for feed in &opts.feed_urls {
        args.push("--feed".into());
        args.push(feed.clone());
    }
    if let Some(ref country) = opts.country {
        args.push("--country".into());
        args.push(country.clone());
    }
    if let Some(ref topic) = opts.topic {
        args.push("--topic".into());
        args.push(topic.clone());
    }
    if let Some(ref currency) = opts.currency {
        args.push("--currency".into());
        args.push(currency.clone());
    }
    if let Some(ref impact) = opts.impact {
        args.push("--impact".into());
        args.push(impact.clone());
    }
    if opts.local {
        args.push("--local".into());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_maps_args(query: Option<&str>, opts: &MapsOptions) -> Vec<String> {
    let mut args = vec!["maps".to_string()];
    if let Some(q) = query {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            args.push(trimmed.to_string());
        }
    }
    if let Some(ref city) = opts.city {
        args.push("--city".into());
        args.push(city.clone());
    }
    if let Some(lat) = opts.lat {
        args.push("--lat".into());
        args.push(lat.to_string());
    }
    if let Some(lon) = opts.lon {
        args.push("--lon".into());
        args.push(lon.to_string());
    }
    if let Some(osm) = opts.osm {
        args.push("--osm".into());
        args.push(osm.to_string());
    }
    if opts.google {
        args.push("--google".into());
    }
    if opts.missing_website {
        args.push("--missing-website".into());
    }
    if let Some(ref preset) = opts.preset {
        args.push("--preset".into());
        args.push(preset.clone());
    }
    if let Some(ref ql) = opts.overpass_ql {
        args.push("--overpass-ql".into());
        args.push(ql.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_intent_args(topic: &str, opts: &IntentOptions) -> Vec<String> {
    let mut args = vec!["intent".to_string(), topic.to_string()];
    if let Some(ref kind) = opts.kind {
        args.push("--kind".into());
        args.push(kind.clone());
    }
    if let Some(days) = opts.days {
        args.push("--days".into());
        args.push(days.to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_patents_args(query: &str, opts: &PatentsOptions) -> Vec<String> {
    let mut args = vec!["patents".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_books_args(query: &str, opts: &BooksOptions) -> Vec<String> {
    let mut args = vec!["books".to_string(), query.to_string()];
    if !opts.sources.is_empty() {
        args.push("--source".into());
        args.push(opts.sources.join(","));
    }
    if let Some(open_access_only) = opts.open_access_only {
        args.push("--open-access-only".into());
        args.push(open_access_only.to_string());
    }
    if opts.extract {
        args.push("--extract".into());
    }
    if let Some(ref download) = opts.download {
        args.push("--download".into());
        args.push(download.display().to_string());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_reddit_args(query: &str, opts: &RedditOptions) -> Vec<String> {
    let mut args = vec!["reddit".to_string(), query.to_string()];
    if let Some(ref sub) = opts.subreddit {
        args.push("--subreddit".into());
        args.push(sub.clone());
    }
    if opts.thread {
        args.push("--thread".into());
    }
    if opts.post {
        args.push("--post".into());
    }
    if opts.user_posts {
        args.push("--user-posts".into());
    }
    if opts.user_comments {
        args.push("--user-comments".into());
    }
    if let Some(ref sort) = opts.sort {
        args.push("--sort".into());
        args.push(sort.clone());
    }
    if let Some(ref time) = opts.time {
        args.push("--time".into());
        args.push(time.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref token) = opts.oauth_token {
        args.push("--oauth-token".into());
        args.push(token.clone());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_x_args(query: &str, opts: &XOptions) -> Vec<String> {
    let mut args = vec!["x".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_youtube_args(query: &str, opts: &YoutubeOptions) -> Vec<String> {
    let mut args = vec!["youtube".to_string(), query.to_string()];
    if opts.transcript {
        args.push("--transcript".into());
    }
    if opts.rss {
        args.push("--rss".into());
    }
    if opts.list_tracks {
        args.push("--list-tracks".into());
    }
    if opts.stt_sidecar {
        args.push("--stt-sidecar".into());
    }
    if opts.media_sidecar {
        args.push("--media-sidecar".into());
    }
    if let Some(ref lang) = opts.lang {
        args.push("--lang".into());
        args.push(lang.clone());
    }
    if let Some(ref quote) = opts.quote {
        args.push("--quote".into());
        args.push(quote.clone());
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_insta_args(query: &str, opts: &InstaOptions) -> Vec<String> {
    let mut args = vec!["insta".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_facebook_args(query: &str, opts: &FacebookOptions) -> Vec<String> {
    let mut args = vec!["facebook".to_string(), query.to_string()];
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}

#[must_use]
pub fn build_doomscroll_args(topic: &str, opts: &DoomscrollOptions) -> Vec<String> {
    let mut args = vec!["doomscroll".to_string(), topic.trim().to_string()];
    if !opts.platforms.is_empty() {
        args.push("--platform".into());
        args.push(opts.platforms.join(","));
    }
    if let Some(limit) = opts.limit {
        args.push("--limit".into());
        args.push(limit.to_string());
    }
    if let Some(ref cookie) = opts.cookie_file {
        args.push("--cookie-file".into());
        args.push(cookie.display().to_string());
    }
    if let Some(ref cdp) = opts.cdp_url {
        args.push("--cdp-url".into());
        args.push(cdp.clone());
    }
    if opts.json {
        args.push("--json".into());
    }
    args
}
