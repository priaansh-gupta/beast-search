#![forbid(unsafe_code)]
//! `BeastClient`: binary resolution, typed command builders, hooks, and execution.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::hooks::SdkHook;
use crate::types::{
    AcademiaExchangesOptions, AcademiaScholarshipsOptions, AcademiaTestsOptions,
    AcademiaUniOptions, AcademiaVisaOptions, AuditOptions, BeastSdkError, ColorsOptions,
    CommandRequest, CommandResponse, CommunitiesOptions, DealsOptions, DocsOptions, ErrorEnvelope,
    ExtractOptions, FetchOptions, GitOptions, HunterOptions, InvestorsOptions, JobsOptions,
    LegalOptions, LocalAiStatus, LocalAiTier, LocalOptions, MusicOptions, PapersOptions,
    PkgOptions, ProspectsOptions, ResearchOptions, SafetyOptions, SearchOptions, ShopOptions,
    SponsorsOptions, StartupsOptions, VisasOptions, WatchPageOptions, WatchPriceOptions,
    WatchStatusOptions,
};

/// Environment variable overriding the `bs` executable path.
pub const BS_BIN_ENV: &str = "BS_BIN";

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
        let start = Instant::now();
        let output = Command::new(binary).args(&req.args).output()?;
        let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(RawProcessOutput {
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            exit_code: output.status.code().unwrap_or(-1),
            elapsed_ms,
        })
    }
}

/// Returns the platform binary filename (`bs.exe` on Windows, `bs` otherwise).
#[must_use]
pub const fn binary_name_for_os(is_windows: bool) -> &'static str {
    if is_windows { "bs.exe" } else { "bs" }
}

/// Default local cache directories probed when `BS_BIN` and `PATH` do not yield `bs`.
#[must_use]
pub fn default_cache_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let h = PathBuf::from(home);
        dirs.push(h.join(".beast-search").join("bin"));
        dirs.push(h.join(".cargo").join("bin"));
        dirs.push(h.join(".local").join("bin"));
    }
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(
            PathBuf::from(local_app_data)
                .join("beast-search")
                .join("bin"),
        );
    }
    dirs
}

/// Resolves `bs` / `bs.exe` using explicit override, env var, `PATH`, and extra cache dirs.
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

    if let Some(path) = explicit {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        searched.push(path.to_path_buf());
    }

    if let Some(raw) = env_bin {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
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
            searched.push(candidate);
        }
    }

    for dir in extra_dirs {
        let candidate = dir.join(bin_name);
        if candidate.is_file() {
            return Ok(candidate);
        }
        searched.push(candidate);
    }

    Err(BeastSdkError::BinaryNotFound { searched })
}

/// Auto-resolves `bs` / `bs.exe` from the host environment.
pub fn resolve_binary(explicit: Option<&Path>) -> Result<PathBuf, BeastSdkError> {
    let env_bin = std::env::var(BS_BIN_ENV).ok();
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
    runner: Arc<dyn CommandRunner>,
    hooks: Vec<Arc<dyn SdkHook>>,
    timeout: Option<Duration>,
}

impl BeastClient {
    /// Creates a client after auto-resolving `bs` / `bs.exe`.
    pub fn new() -> Result<Self, BeastSdkError> {
        let binary = resolve_binary(None)?;
        Ok(Self::from_binary(binary))
    }

    /// Creates a client targeting an explicit `bs` binary path (without probing `PATH`).
    #[must_use]
    pub fn from_binary(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            runner: Arc::new(StdProcessRunner),
            hooks: Vec::new(),
            timeout: None,
        }
    }

    /// Creates a client using an explicit override if provided, otherwise auto-resolving.
    pub fn with_optional_binary(explicit: Option<&Path>) -> Result<Self, BeastSdkError> {
        let binary = resolve_binary(explicit)?;
        Ok(Self::from_binary(binary))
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

    /// Returns the resolved binary path.
    #[must_use]
    pub fn binary(&self) -> &Path {
        &self.binary
    }

    /// Executes a [`CommandRequest`] through registered hooks and the configured runner.
    pub fn execute(&self, mut req: CommandRequest) -> Result<CommandResponse, BeastSdkError> {
        if req.timeout_ms.is_none()
            && let Some(t) = self.timeout
        {
            req = req.with_timeout(t);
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

        let raw = match self.runner.run(&self.binary, &req) {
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
            serde_json::from_str::<serde_json::Value>(raw.stdout.trim()).ok()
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

    // --- Wave 5 local AI helpers ---

    /// Reads `local_ai.*` settings via `bs config list` and returns a typed [`LocalAiStatus`].
    pub fn local_ai_status(&self) -> Result<LocalAiStatus, BeastSdkError> {
        let entries = self.config_list()?;
        let find = |k: &str| {
            entries
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, val)| val.as_str())
        };

        let tier = match find("local_ai.tier").unwrap_or("off") {
            "off" | "none" | "disabled" => LocalAiTier::Off,
            "low" => LocalAiTier::Low,
            "medium" | "med" => LocalAiTier::Medium,
            "high" => LocalAiTier::High,
            other => {
                return Err(BeastSdkError::InvalidResponse(format!(
                    "unknown local_ai.tier value '{other}'"
                )));
            }
        };

        let opt_path = |key: &str| match find(key) {
            Some(v) if !v.is_empty() && v != "none" && v != "null" => Some(v.to_string()),
            _ => None,
        };

        let ocr_fallback = matches!(
            find("local_ai.ocr_fallback"),
            Some("true" | "1" | "yes" | "on")
        );

        Ok(LocalAiStatus {
            tier,
            extract_model_path: opt_path("local_ai.extract_model_path"),
            vision_model_path: opt_path("local_ai.vision_model_path"),
            ocr_fallback,
        })
    }

    /// Sets `local_ai.tier` (`off|low|medium|high`) via `bs config set local_ai.tier <tier>`.
    pub fn local_ai_set_tier(&self, tier: LocalAiTier) -> Result<CommandResponse, BeastSdkError> {
        self.config_set("local_ai.tier", tier.as_str())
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
        opts.method.clone(),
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
        args.push("--json".into());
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
    if let Some(ref reg) = opts.search_registry {
        args.push("--search".into());
        args.push(reg.clone());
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
