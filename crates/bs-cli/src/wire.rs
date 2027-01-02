#![forbid(unsafe_code)]
//! Wiring between CLI commands and `bs-*` crate implementations.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bs_challenge::QuickJsChallengeSolver;
use bs_core::BeastFetcher;
use bs_core::compact::CompactOptions;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeSolver, ExtractFormat, ExtractOptions, Extractor, FetchRequest, Fetcher, HttpMethod,
    ImpersonateProfile, PruneMode, SearchProvider,
};

tokio::task_local! {
    /// Global compaction options (`--text-only`, `--max-chars`, `--budget-tokens`) for CLI output.
    pub static CLI_COMPACT: CompactOptions;
}

/// Applies active CLI global compaction flags to a human-readable stdout string.
#[must_use]
pub fn format_cli_output(raw: &str) -> String {
    let opts = CLI_COMPACT.try_with(|o| *o).unwrap_or_default();
    if opts.is_noop() {
        raw.to_string()
    } else {
        bs_core::compact::compact_output(raw, &opts)
    }
}

/// Prints text output to `stdout`, applying global compaction flags when set.
pub fn print_cli_text(raw: &str) {
    println!("{}", format_cli_output(raw));
}

/// Returns the active global `--max-chars` or `--budget-tokens * 4` ceiling from `CLI_COMPACT`.
pub(crate) fn current_max_chars() -> Option<usize> {
    let opts = CLI_COMPACT.try_with(|o| *o).unwrap_or_default();
    opts.max_chars
        .or_else(|| opts.budget_tokens.map(|t| t.saturating_mul(4)))
}

/// Renders a serializable value as JSON, applying progressive compaction when `max_chars` is set.
///
/// Always emits valid JSON — including a truncated envelope when `max_chars` is `Some(0)` or too
/// small to fit compacted output.
pub(crate) fn render_json_with_budget<T: serde::Serialize>(
    value: &T,
    max_chars: Option<usize>,
) -> String {
    match max_chars {
        Some(limit) => {
            if let Ok(mut json_val) = serde_json::to_value(value) {
                let compact = serde_json::to_string(&json_val).unwrap_or_default();
                let original_chars = compact.chars().count();
                if original_chars <= limit {
                    compact
                } else if limit == 0 {
                    serde_json::json!({
                        "truncated": true,
                        "max_chars": limit,
                        "original_chars": original_chars,
                        "hint": "Use smaller --limit or narrower query to fit within budget."
                    })
                    .to_string()
                } else {
                    compact_json_value(&mut json_val, limit);
                    let trimmed = serde_json::to_string(&json_val).unwrap_or_default();
                    if trimmed.chars().count() <= limit {
                        trimmed
                    } else {
                        serde_json::json!({
                            "truncated": true,
                            "max_chars": limit,
                            "original_chars": original_chars,
                            "hint": "Use smaller --limit or narrower query to fit within budget."
                        })
                        .to_string()
                    }
                }
            } else {
                serde_json::to_string(value).unwrap_or_default()
            }
        }
        None => serde_json::to_string_pretty(value).unwrap_or_default(),
    }
}

/// Prints structured JSON (applying budget-safe compaction when `CLI_COMPACT` specifies
/// `max_chars` or `budget_tokens`) or compacted plain-text summary.
pub(crate) fn print_json_or_pretty<T: serde::Serialize>(value: &T, as_json: bool, summary: &str) {
    if !as_json {
        print_cli_text(summary);
        return;
    }
    let rendered = render_json_with_budget(value, current_max_chars());
    println!("{rendered}");
}

fn compact_json_value(val: &mut serde_json::Value, budget: usize) {
    let serialized_len = |v: &serde_json::Value| {
        serde_json::to_string(v)
            .map(|s| s.chars().count())
            .unwrap_or(usize::MAX)
    };
    let bulky_keys = ["content", "files", "snippet", "markdown", "html"];
    let array_steps = [25, 10, 5, 3, 2, 1];
    let string_steps = [1000, 400, 200, 120, 80, 48, 32, 24, 16];

    for &arr_cap in &array_steps {
        for &str_cap in &string_steps {
            truncate_json_recursive(val, str_cap, arr_cap);
            if serialized_len(val) <= budget {
                return;
            }
        }
    }
    // Still over budget: progressively drop bulky secondary keys before stubbing.
    for key in bulky_keys {
        drop_json_key_recursive(val, key);
        if serialized_len(val) <= budget {
            return;
        }
    }
}

fn drop_json_key_recursive(val: &mut serde_json::Value, key: &str) {
    match val {
        serde_json::Value::Object(map) => {
            map.remove(key);
            for v in map.values_mut() {
                drop_json_key_recursive(v, key);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr.iter_mut() {
                drop_json_key_recursive(item, key);
            }
        }
        _ => {}
    }
}

fn truncate_json_recursive(val: &mut serde_json::Value, str_cap: usize, arr_cap: usize) {
    match val {
        serde_json::Value::String(s) => {
            if s.chars().count() > str_cap {
                let prefix: String = s.chars().take(str_cap.saturating_sub(1)).collect();
                *s = format!("{prefix}…");
            }
        }
        serde_json::Value::Array(arr) => {
            if arr.len() > arr_cap {
                arr.truncate(arr_cap);
            }
            for item in arr.iter_mut() {
                truncate_json_recursive(item, str_cap, arr_cap);
            }
        }
        serde_json::Value::Object(map) => {
            for v in map.values_mut() {
                truncate_json_recursive(v, str_cap, arr_cap);
            }
        }
        _ => {}
    }
}
use bs_crawl::{CrawlFormat, MapConfig, Spider, SpiderConfig, map_site};
use bs_extract::BeastExtractor;
use bs_mcp::http::{HttpConfig, serve_http};
use bs_mcp::stdio::serve_stdio;
#[allow(deprecated)]
use bs_mcp::tools::McpMode;
use bs_mcp::tools::{McpServices, validate_cdp_url};
use bs_mcp::{McpConfig, McpServer};
use bs_search::{MAX_LIMIT, MetaSearchEngine, format_search_result};
use serde_json::json;

use crate::cli::{ExtractMethod, McpModeArg};
use crate::resolve::resolve_target_url;

/// Bundled Beast Search runtime services constructed for CLI commands.
pub struct RuntimeServices {
    /// Stealth HTTP fetcher.
    pub fetcher: Arc<BeastFetcher>,
    /// HTML-to-Markdown and selector extractor.
    pub extractor: Arc<BeastExtractor>,
    /// Optional offline QuickJS challenge solver.
    pub challenge_solver: Option<Arc<dyn ChallengeSolver>>,
    /// Meta-search engine.
    pub search: Arc<MetaSearchEngine>,
}

/// Builds the default [`BeastFetcher`], [`BeastExtractor`], optional [`QuickJsChallengeSolver`],
/// and [`MetaSearchEngine`] service stack.
pub fn build_services(enable_challenges: bool) -> Result<RuntimeServices> {
    let extractor = Arc::new(BeastExtractor::new());
    let solver: Option<Arc<dyn ChallengeSolver>> = enable_challenges
        .then(|| Arc::new(QuickJsChallengeSolver::new()) as Arc<dyn ChallengeSolver>);

    let mut builder = BeastFetcher::builder().extractor(extractor.clone());
    if let Some(s) = &solver {
        builder = builder.challenge_solver(s.clone());
    }
    let fetcher = Arc::new(builder.build()?);
    let search = Arc::new(MetaSearchEngine::new(fetcher.clone()));
    Ok(RuntimeServices {
        fetcher,
        extractor,
        challenge_solver: solver,
        search,
    })
}

/// Parses a CLI `--impersonate` string into [`ImpersonateProfile`].
///
/// # Examples
///
/// ```
/// use bs_cli::wire::parse_impersonate;
/// use bs_core::traits::ImpersonateProfile;
///
/// assert_eq!(parse_impersonate("safari").unwrap(), ImpersonateProfile::Safari);
/// assert_eq!(parse_impersonate("random").unwrap(), ImpersonateProfile::Random);
/// ```
pub fn parse_impersonate(raw: &str) -> Result<ImpersonateProfile> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "safari" => Ok(ImpersonateProfile::Safari),
        "chrome" => Ok(ImpersonateProfile::Chrome),
        "firefox" => Ok(ImpersonateProfile::Firefox),
        "edge" => Ok(ImpersonateProfile::Edge),
        "random" => Ok(ImpersonateProfile::Random),
        "none" => Ok(ImpersonateProfile::None),
        other => Err(BeastError::Config(format!(
            "unsupported --impersonate '{other}' (expected safari, chrome, firefox, edge, random, none)"
        ))),
    }
}

/// Parses an extraction format string (`md`, `markdown`, `text`, `html`).
pub fn parse_extract_format(raw: &str) -> Result<ExtractFormat> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "md" | "markdown" => Ok(ExtractFormat::Markdown),
        "text" | "txt" => Ok(ExtractFormat::Text),
        "html" | "htm" => Ok(ExtractFormat::Html),
        other => Err(BeastError::Config(format!(
            "unsupported --format '{other}' (expected md, text, or html)"
        ))),
    }
}

/// Executes `bs search`.
pub async fn run_search(
    query: &str,
    limit: usize,
    as_json: bool,
    wrap_untrusted: bool,
) -> Result<()> {
    run_search_with_engines(query, limit, &[], as_json, wrap_untrusted).await
}

/// Executes `bs search` with an optional engine allowlist filter (`--engines`).
pub async fn run_search_with_engines(
    query: &str,
    limit: usize,
    engines: &[String],
    as_json: bool,
    wrap_untrusted: bool,
) -> Result<()> {
    if !engines.is_empty() {
        for eng in engines {
            let norm = eng.trim().to_ascii_lowercase();
            if !bs_search::engines::KNOWN_ENGINE_NAMES
                .iter()
                .any(|known| *known == norm)
            {
                let suggestions = bs_core::error_envelope::did_you_mean(
                    &norm,
                    bs_search::engines::KNOWN_ENGINE_NAMES,
                    3,
                    3,
                );
                let hint = format!(
                    "Valid engines: {}.",
                    bs_search::engines::KNOWN_ENGINE_NAMES.join(", ")
                );
                let env = bs_core::error_envelope::ErrorEnvelope::new(
                    "INVALID_ENGINE",
                    format!("Unknown search engine '{eng}'"),
                    false,
                    hint,
                )
                .with_field("engines")
                .with_did_you_mean(suggestions)
                .with_retry_example(
                    "bs search \"rust\" --engines duckduckgo,wikipedia,stackexchange --json",
                )
                .with_exit_code(2);
                return Err(BeastError::Config(env.to_json_string()));
            }
        }
    }
    if limit == 0 {
        let result = bs_core::SearchResult {
            query: query.trim().to_string(),
            hits: Vec::new(),
            elapsed_ms: 0,
            answers: Vec::new(),
            infoboxes: Vec::new(),
            unresponsive_engines: Vec::new(),
        };
        let pretty = format_search_result(&result, 0);
        if wrap_untrusted {
            let raw = if as_json {
                serde_json::to_string_pretty(&result).unwrap_or_else(|_| "{}".to_string())
            } else {
                pretty
            };
            print_cli_text(&bs_core::compact::delimit_untrusted("search", &raw));
        } else {
            print_json_or_pretty(&result, as_json, &pretty);
        }
        return Ok(());
    }
    let svc = build_services(false)?;
    let clamped = limit.min(MAX_LIMIT);
    let result = svc
        .search
        .search_with_engines(query, clamped, engines)
        .await?;
    let pretty = format_search_result(&result, clamped);
    if wrap_untrusted {
        let raw = if as_json {
            serde_json::to_string_pretty(&result).unwrap_or_else(|_| "{}".to_string())
        } else {
            pretty
        };
        print_cli_text(&bs_core::compact::delimit_untrusted("search", &raw));
    } else {
        print_json_or_pretty(&result, as_json, &pretty);
    }
    Ok(())
}

/// Executes `bs search-batch` sequentially (1-by-1) for up to 5 queries.
pub async fn run_search_batch(queries: &[String], limit: usize, as_json: bool) -> Result<()> {
    let cleaned: Vec<String> = queries
        .iter()
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty())
        .collect();
    if cleaned.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    if cleaned.len() > 5 {
        return Err(BeastError::Config(
            "search-batch accepts at most 5 queries".to_string(),
        ));
    }
    for q in &cleaned {
        if q.contains("!!") {
            return Err(BeastError::SearchBangUnsupported);
        }
    }

    if limit == 0 {
        let results: Vec<bs_core::SearchResult> = cleaned
            .iter()
            .map(|q| bs_core::SearchResult {
                query: q.clone(),
                hits: Vec::new(),
                elapsed_ms: 0,
                answers: Vec::new(),
                infoboxes: Vec::new(),
                unresponsive_engines: Vec::new(),
            })
            .collect();
        let payload = json!({
            "queries": cleaned,
            "limit": 0,
            "results": results,
        });
        print_json_or_pretty(&payload, as_json, "");
        return Ok(());
    }

    let svc = build_services(false)?;
    let clamped = limit.min(MAX_LIMIT);

    let mut results = Vec::with_capacity(cleaned.len());
    for query in &cleaned {
        let mut res = svc.search.search(query, clamped).await?;
        let mut seen = HashSet::new();
        res.hits.retain(|hit| seen.insert(hit.url.clone()));
        results.push(res);
    }

    if as_json {
        print_json_or_pretty(&results, true, "");
    } else {
        let sections: Vec<String> = results
            .iter()
            .map(|res| format!("## {}\n\n{}", res.query, format_search_result(res, clamped)))
            .collect();
        print_cli_text(&sections.join("\n\n---\n\n"));
    }
    Ok(())
}

/// Executes `bs fetch`.
#[allow(clippy::too_many_arguments)]
pub async fn run_fetch(
    url: &str,
    format: &str,
    css: Option<String>,
    preset: Option<String>,
    impersonate: &str,
    no_fallbacks: bool,
    no_challenges: bool,
    timeout_ms: u64,
    raw: bool,
    outline: bool,
    no_links: bool,
    max_chars: Option<usize>,
    as_json: bool,
    wrap_untrusted: bool,
) -> Result<()> {
    let svc = build_services(!no_challenges)?;
    let resolved_url = resolve_fetch_url(url)?;
    let extract_fmt = parse_extract_format(format)?;
    let parsed_preset = match preset.as_deref() {
        Some(p) => Some(bs_extract::presets::ExtractionPreset::parse(p).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --preset '{p}' (expected json_ld, pricing, tables, forms, og, links, headings, or article)"
            ))
        })?),
        None => None,
    };
    let prune_mode = if raw {
        PruneMode::None
    } else {
        PruneMode::Balanced
    };

    let mut req = FetchRequest::get(&resolved_url);
    req.impersonate = parse_impersonate(impersonate)?;
    req.allow_fallbacks = !no_fallbacks;
    req.solve_challenges = !no_challenges;
    req.timeout_ms = timeout_ms.max(1);
    req.negotiate_markdown =
        !raw && extract_fmt == ExtractFormat::Markdown && parsed_preset.is_none();

    let resp = svc.fetcher.fetch(req).await?;
    if let Some(ep) = parsed_preset {
        let val = if ep == bs_extract::presets::ExtractionPreset::Tables {
            let html = String::from_utf8_lossy(&resp.body);
            let rich = bs_extract::tables::extract_tables(&html, Some(&resp.url));
            serde_json::to_value(rich).unwrap_or_else(|_| json!([]))
        } else {
            let doc = bs_extract::Document::parse(&resp.body, &resp.url, resp.charset.as_deref());
            bs_extract::presets::extract_preset(&doc, ep)
        };
        let out = json!({
            "url": resp.url,
            "status": resp.status,
            "preset": ep.as_str(),
            "data": val,
        });
        print_json_or_pretty(&out, true, "");
        return Ok(());
    }
    let is_default_md = extract_fmt == ExtractFormat::Markdown
        && css.is_none()
        && prune_mode == PruneMode::None
        && !no_links
        && max_chars.is_none()
        && !outline;

    let (title, text) = if resp.content_type == "text/markdown"
        && let Some(txt) = &resp.text
    {
        (resp.title.clone().unwrap_or_default(), txt.clone())
    } else if (is_default_md || resp.body.is_empty())
        && let Some(txt) = &resp.text
    {
        (resp.title.clone().unwrap_or_default(), txt.clone())
    } else {
        extract_body(
            &*svc.extractor,
            &resp.body,
            &resp.url,
            resp.charset.as_deref(),
            extract_fmt,
            css,
            !raw,
            prune_mode,
            no_links,
            max_chars,
            outline,
        )?
    };

    if as_json {
        let out = json!({
            "url": resp.url,
            "status": resp.status,
            "content_type": resp.content_type,
            "title": title,
            "text": text,
            "elapsed_ms": resp.elapsed_ms,
        });
        if wrap_untrusted {
            let raw = serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_string());
            print_cli_text(&bs_core::compact::delimit_untrusted("fetch", &raw));
        } else {
            print_json_or_pretty(&out, true, "");
        }
    } else {
        let mut rendered = String::new();
        if !title.is_empty() && extract_fmt == ExtractFormat::Markdown {
            rendered.push_str(&format!("# {title}\n{}\n\n", resp.url));
        }
        rendered.push_str(&text);
        if wrap_untrusted {
            print_cli_text(&bs_core::compact::delimit_untrusted("fetch", &rendered));
        } else {
            print_cli_text(&rendered);
        }
    }
    Ok(())
}

fn resolve_fetch_url(input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(BeastError::InvalidUrl(
            "fetch URL must not be empty".to_string(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(trimmed.to_string());
    }
    if crate::resolve::is_bare_domain(trimmed) {
        return Ok(format!("https://{trimmed}"));
    }
    Err(BeastError::InvalidUrl(format!(
        "invalid fetch URL '{trimmed}': expected http(s):// URL or bare domain"
    )))
}

#[allow(clippy::too_many_arguments)]
fn extract_body(
    extractor: &dyn Extractor,
    body: &[u8],
    url: &str,
    charset: Option<&str>,
    format: ExtractFormat,
    css_selector: Option<String>,
    main_content_only: bool,
    prune_mode: PruneMode,
    no_links: bool,
    max_chars: Option<usize>,
    outline: bool,
) -> Result<(String, String)> {
    let mut opts = ExtractOptions::markdown(url);
    opts.charset = charset.map(str::to_string);
    opts.format = format;
    opts.css_selector = css_selector;
    opts.main_content_only = main_content_only;
    opts.prune_mode = prune_mode;
    opts.no_links = no_links;
    opts.max_chars = max_chars;
    opts.outline = outline;
    let page = extractor.extract(body, &opts)?;
    Ok((page.title, page.text))
}

/// Resolves the platform cache directory for local runtime assets (read-only; zero disk writes).
#[must_use]
pub fn runtime_assets_cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("beast-search").join("runtime-assets")
}

/// Computes total byte size of regular files inside `dir` (read-only; bounded depth).
fn dir_total_bytes(dir: &Path, depth: u8) -> u64 {
    if depth == 0 {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total: u64 = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            total = total.saturating_add(dir_total_bytes(&entry.path(), depth - 1));
        }
    }
    total
}

/// Builds the read-only `runtime_assets_status` JSON payload matching
/// `schema/runtime_assets_status_v050.json` with zero disk writes.
#[must_use]
pub fn collect_runtime_assets_status(cache_dir: &Path) -> serde_json::Value {
    let mut version = String::new();
    let mut bytes: u64 = 0;
    let mut compact_extract_ready = false;
    let mut static_embed_ready = false;
    let mut last_error: Option<String> = None;

    if cache_dir.is_dir() {
        bytes = dir_total_bytes(cache_dir, 4);
        compact_extract_ready = cache_dir.join("compact_extract").exists();
        static_embed_ready = cache_dir.join("static_embed").exists();
        let manifest_path = cache_dir.join("manifest.json");
        if manifest_path.is_file() {
            match std::fs::read_to_string(&manifest_path) {
                Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                    Ok(val) => {
                        if let Some(v) = val.get("version").and_then(serde_json::Value::as_str) {
                            version = v.to_string();
                        }
                    }
                    Err(e) => last_error = Some(format!("invalid runtime assets manifest: {e}")),
                },
                Err(e) => last_error = Some(format!("failed to read runtime assets manifest: {e}")),
            }
        }
    }
    let ready = compact_extract_ready && static_embed_ready && last_error.is_none();
    json!({
        "ready": ready,
        "version": version,
        "bytes": bytes,
        "cache_dir": cache_dir.display().to_string(),
        "compact_extract_ready": compact_extract_ready,
        "static_embed_ready": static_embed_ready,
        "last_error": last_error,
    })
}

/// Collects read-only lifecycle hook status metadata for `bs status --json`.
#[must_use]
pub fn collect_hooks_status() -> serde_json::Value {
    let mode = crate::hook::HookMode::from_env();
    let mode_str = match mode {
        crate::hook::HookMode::Nudge => "nudge",
        crate::hook::HookMode::Redirect => "redirect",
        crate::hook::HookMode::Off => "off",
    };
    json!({
        "hook_mode": mode_str,
        "env_var": "BS_HOOK_MODE",
        "opencode_redirect_downgrades_to_nudge": true,
    })
}

/// Collects a read-only, non-secret summary of configured BYO custom sources.
///
/// Never emits raw secret values, tokens, headers, or credentials.
#[must_use]
pub fn collect_byo_sources_summary(
    sources: &[bs_core::overlay::CustomSourceSpec],
    auth_dir: &Path,
) -> serde_json::Value {
    let items: Vec<serde_json::Value> = sources
        .iter()
        .map(|spec| {
            let auth_ref = spec
                .auth_ref
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let auth_ready = match auth_ref {
                None => true,
                Some(r) if r.eq_ignore_ascii_case("none") => true,
                Some(r) => bs_core::auth::auth_status(auth_dir, r)
                    .map(|st| st.configured)
                    .unwrap_or(false),
            };
            json!({
                "id": spec.id,
                "auth_ready": auth_ready,
            })
        })
        .collect();
    json!({
        "count": items.len(),
        "sources": items,
    })
}

/// Executes `bs status [--json]` with zero disk writes.
pub fn run_status(as_json: bool) -> Result<()> {
    let cache_dir = runtime_assets_cache_dir();
    let mut payload = collect_runtime_assets_status(&cache_dir);
    let hooks = collect_hooks_status();
    let loaded = bs_core::overlay::load_custom_sources_default();
    let auth_dir = bs_core::auth::default_auth_dir();
    let byo_sources = collect_byo_sources_summary(&loaded.items, &auth_dir);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("hooks".to_string(), hooks.clone());
        obj.insert("byo_sources".to_string(), byo_sources.clone());
    }
    let ready = payload["ready"].as_bool().unwrap_or(false);
    let bytes = payload["bytes"].as_u64().unwrap_or(0);
    let compact_ready = payload["compact_extract_ready"].as_bool().unwrap_or(false);
    let embed_ready = payload["static_embed_ready"].as_bool().unwrap_or(false);
    let last_error = payload["last_error"].as_str().unwrap_or("none");
    let hook_mode = hooks["hook_mode"].as_str().unwrap_or("nudge");
    let byo_count = byo_sources["count"].as_u64().unwrap_or(0);
    let summary = format!(
        "runtime_assets_status: ready={ready}, compact_extract_ready={compact_ready}, static_embed_ready={embed_ready}, bytes={bytes}, hook_mode={hook_mode}, byo_sources={byo_count}, cache_dir={}, last_error={last_error}",
        cache_dir.display()
    );
    print_json_or_pretty(&payload, as_json, &summary);
    Ok(())
}

/// Executes `bs extract`.
#[allow(clippy::too_many_arguments)]
pub async fn run_extract(
    method: ExtractMethod,
    url: &str,
    out_path: Option<&Path>,
    css_selector: Option<String>,
    main_only: bool,
    headers: &[String],
    data: Option<String>,
    json_body: Option<String>,
    cookies: Option<String>,
    impersonate: &str,
    timeout_secs: u64,
    mode: Option<String>,
    sampling: Option<String>,
    jq: Option<String>,
    as_json: bool,
) -> Result<()> {
    if let Some(m) = mode.as_deref() {
        let lower = m.trim().to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "auto" | "structured" | "markdown" | "json_ld" | "tables"
        ) {
            return Err(BeastError::Config(format!(
                "invalid --mode '{m}' for bs extract (expected auto, structured, markdown, json_ld, or tables)"
            )));
        }
        if !matches!(lower.as_str(), "auto" | "markdown" | "tables") {
            return Err(BeastError::Config(format!(
                "unsupported --mode '{lower}' for bs extract (supported: auto, markdown, tables)"
            )));
        }
    }
    if let Some(s) = sampling.as_deref() {
        let lower = s.trim().to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "prefix" | "head-middle-tail" | "head_middle_tail"
        ) {
            return Err(BeastError::Config(format!(
                "invalid --sampling '{s}' for bs extract (expected prefix or head-middle-tail)"
            )));
        }
        return Err(BeastError::Config(format!(
            "unsupported --sampling '{lower}' for bs extract"
        )));
    }
    if let Some(expr) = jq.as_deref() {
        if expr.trim().is_empty() {
            return Err(BeastError::Config(
                "invalid --jq for bs extract: expression must not be empty".to_string(),
            ));
        }
        return Err(BeastError::Config(
            "unsupported --jq for bs extract; use --json with an external jq filter".to_string(),
        ));
    }
    let svc = build_services(true)?;
    let mut req = FetchRequest::get(url);
    req.method = match method {
        ExtractMethod::Get => HttpMethod::Get,
        ExtractMethod::Post => HttpMethod::Post,
        ExtractMethod::Put => HttpMethod::Put,
        ExtractMethod::Delete => HttpMethod::Delete,
    };
    req.impersonate = parse_impersonate(impersonate)?;
    req.timeout_ms = timeout_secs.max(1).saturating_mul(1_000);

    for raw_hdr in headers {
        let (k, v) = raw_hdr.split_once(':').ok_or_else(|| {
            BeastError::Config(format!("invalid header '{raw_hdr}', expected 'Key: Value'"))
        })?;
        req.headers
            .push((k.trim().to_string(), v.trim().to_string()));
    }
    if let Some(cookie_str) = cookies {
        for pair in cookie_str.split(';') {
            if let Some((k, v)) = pair.split_once('=') {
                req.cookies
                    .push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    if let Some(j) = json_body {
        let _: serde_json::Value = serde_json::from_str(&j)
            .map_err(|e| BeastError::Config(format!("invalid --json payload: {e}")))?;
        req.content_type = Some("application/json".to_string());
        req.body = Some(j.into_bytes());
    } else if let Some(d) = data {
        req.content_type = Some("application/x-www-form-urlencoded".to_string());
        req.body = Some(d.into_bytes());
    }

    let resp = svc.fetcher.fetch(req).await?;
    let to_stdout = is_extract_stdout(out_path, as_json);
    let ext = if as_json {
        "json".to_string()
    } else {
        out_path
            .and_then(|p| p.extension())
            .and_then(|s| s.to_str())
            .unwrap_or("md")
            .to_ascii_lowercase()
    };
    if mode
        .as_deref()
        .is_some_and(|m| m.trim().eq_ignore_ascii_case("tables"))
    {
        let html = String::from_utf8_lossy(&resp.body);
        let tables = bs_extract::tables::extract_tables(&html, Some(&resp.url));
        let serialized = if ext == "csv" {
            tables
                .first()
                .map(bs_extract::tables::table_to_csv)
                .unwrap_or_default()
        } else if ext == "md" {
            tables
                .iter()
                .map(bs_extract::tables::table_to_markdown)
                .collect::<Vec<_>>()
                .join("\n\n")
        } else {
            let payload = json!({
                "url": resp.url,
                "status": resp.status,
                "count": tables.len(),
                "tables": tables,
            });
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
        };
        if to_stdout {
            print_cli_text(&serialized);
            return Ok(());
        }
        let path = out_path.expect("checked !to_stdout");
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(path, serialized.as_bytes()).await?;
        eprintln!("Saved extracted tables to {}", path.display());
        return Ok(());
    }

    let format = match ext.as_str() {
        "html" | "htm" => ExtractFormat::Html,
        "txt" => ExtractFormat::Text,
        _ => ExtractFormat::Markdown,
    };
    let (title, content) = extract_body(
        &*svc.extractor,
        &resp.body,
        &resp.url,
        resp.charset.as_deref(),
        format,
        css_selector,
        main_only,
        PruneMode::None,
        false,
        None,
        false,
    )?;

    if to_stdout && as_json {
        let payload = json!({
            "url": resp.url,
            "status": resp.status,
            "title": title,
            "text": content,
        });
        print_json_or_pretty(&payload, true, "");
        return Ok(());
    }

    let serialized = if ext == "json" {
        serde_json::to_string_pretty(&json!({
            "url": resp.url,
            "status": resp.status,
            "title": title,
            "text": content,
        }))
        .unwrap_or_default()
    } else {
        content
    };

    if to_stdout {
        print_cli_text(&serialized);
        return Ok(());
    }

    let path = out_path.expect("checked !to_stdout");
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(path, serialized.as_bytes()).await?;
    eprintln!("Saved extracted content to {}", path.display());
    Ok(())
}

pub(crate) fn is_extract_stdout(out_path: Option<&Path>, as_json: bool) -> bool {
    as_json || out_path.is_none() || out_path == Some(Path::new("-"))
}

pub(crate) fn is_crawl_total_failure(
    pages_crawled: u64,
    items_exported: u64,
    blocked_requests: u64,
    failed_requests: u64,
) -> bool {
    pages_crawled == 0 && items_exported == 0 && (blocked_requests > 0 || failed_requests > 0)
}

pub(crate) async fn resolve_crawl_url(url: &str, search: &dyn SearchProvider) -> Result<String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        // Preserve bracketed IPv6 literals (e.g. `http://[::1]`) that `clean_input`'s
        // trailing-punctuation stripper would otherwise corrupt into `http://[::1`.
        return Ok(trimmed.to_string());
    }
    resolve_target_url(url, search).await
}

pub(crate) fn build_crawl_error_payload(
    msg: &str,
    stats: &bs_crawl::CrawlStats,
) -> serde_json::Value {
    serde_json::json!({
        "code": "CRAWL_FAILED",
        "error": msg,
        "why": "Every requested page failed or was blocked during crawl.",
        "hint": "Verify the target URL is a public http/https host reachable from this machine.",
        "example": "bs crawl https://example.com --depth 1 --max-pages 5 --json",
        "exit_code": 1,
        "stats": stats,
    })
}

pub(crate) fn empty_map_result(seed_url: &str) -> bs_crawl::MapResult {
    bs_crawl::MapResult {
        seed_url: seed_url.to_string(),
        llms_txt: None,
        llms_full_txt: None,
        sitemaps: Vec::new(),
        urls: Vec::new(),
        warnings: Vec::new(),
    }
}

/// Executes `bs crawl`.
#[allow(clippy::too_many_arguments)]
pub async fn run_crawl(
    url: &str,
    depth: usize,
    max_pages: usize,
    concurrency: usize,
    out: Option<PathBuf>,
    format: Option<String>,
    crawldir: Option<PathBuf>,
    robots: bool,
    allowed_domains: Vec<String>,
    css_selector: Option<String>,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(true)?;
    let resolved_url = resolve_crawl_url(url, svc.search.as_ref()).await?;
    if max_pages == 0 {
        let stats = bs_crawl::CrawlStats::default();
        if as_json {
            print_json_or_pretty(&stats, true, "");
        } else {
            println!(
                "Crawled {} pages ({} exported, {} failed, {} blocked) in {} ms",
                stats.pages_crawled,
                stats.items_exported,
                stats.failed_requests,
                stats.blocked_requests,
                stats.elapsed_ms
            );
        }
        return Ok(());
    }
    let mut cfg = SpiderConfig::for_url(&resolved_url);
    cfg.max_depth = depth;
    cfg.max_pages = max_pages;
    cfg.concurrent_requests = concurrency.max(1);
    cfg.robots_txt_obey = robots;
    cfg.allowed_domains = allowed_domains;
    cfg.css_selector = css_selector;
    cfg.crawldir = crawldir;

    if let Some(fmt_str) = format {
        cfg.format = fmt_str.parse()?;
    } else if let Some(path) = &out
        && let Some(inferred) = CrawlFormat::from_path(path)
    {
        cfg.format = inferred;
    }
    cfg.output_path = out;

    let spider = Spider::new(cfg, svc.fetcher, svc.extractor);
    let stats = spider.run().await?;
    let total_failure = is_crawl_total_failure(
        stats.pages_crawled,
        stats.items_exported,
        stats.blocked_requests,
        stats.failed_requests,
    );
    if total_failure {
        let msg = format!(
            "crawl failed: 0 pages crawled ({} blocked, {} failed)",
            stats.blocked_requests, stats.failed_requests
        );
        if as_json {
            let payload = build_crawl_error_payload(&msg, &stats);
            print_json_or_pretty(&payload, true, "");
            std::process::exit(1);
        } else {
            println!(
                "Crawled {} pages ({} exported, {} failed, {} blocked) in {} ms",
                stats.pages_crawled,
                stats.items_exported,
                stats.failed_requests,
                stats.blocked_requests,
                stats.elapsed_ms
            );
        }
        return Err(BeastError::ExtractionFailed(msg));
    }
    if as_json {
        print_json_or_pretty(&stats, true, "");
    } else {
        println!(
            "Crawled {} pages ({} exported, {} failed, {} blocked) in {} ms",
            stats.pages_crawled,
            stats.items_exported,
            stats.failed_requests,
            stats.blocked_requests,
            stats.elapsed_ms
        );
    }
    Ok(())
}

/// Executes `bs map`.
pub async fn run_map(url: &str, max_urls: usize, no_links: bool, as_json: bool) -> Result<()> {
    let resolved_url = resolve_fetch_url(url)?;
    if max_urls == 0 {
        let result = empty_map_result(&resolved_url);
        if as_json {
            print_json_or_pretty(&result, true, "");
        } else {
            println!("Seed: {}", result.seed_url);
            println!("URLs (0):");
        }
        return Ok(());
    }
    let svc = build_services(false)?;
    let mut cfg = MapConfig::for_url(&resolved_url);
    cfg.max_urls = max_urls;
    cfg.include_links = !no_links;

    let result = map_site(svc.fetcher.as_ref(), &cfg).await?;
    if as_json {
        print_json_or_pretty(&result, true, "");
    } else {
        println!("Seed: {}", result.seed_url);
        println!("URLs ({}):", result.urls.len());
        for u in &result.urls {
            println!("{u}");
        }
        if !result.sitemaps.is_empty() {
            println!("\nSitemaps ({}):", result.sitemaps.len());
            for s in &result.sitemaps {
                println!("{s}");
            }
        }
        if let Some(llms) = &result.llms_txt {
            println!("\n[llms.txt]\n{llms}");
        }
        if let Some(llms_full) = &result.llms_full_txt {
            println!("\n[llms-full.txt]\n{llms_full}");
        }
    }
    Ok(())
}

/// Executes `bs mcp`.
#[inline]
fn should_warn_legacy_mcp_flags(explicit_mode: bool, explicit_tools: bool) -> bool {
    explicit_mode || explicit_tools
}

#[allow(clippy::too_many_arguments, deprecated)]
pub async fn run_mcp(
    http: bool,
    host: String,
    port: u16,
    auth_token: Option<String>,
    allowed_hosts: Vec<String>,
    no_auth: bool,
    mode: Option<McpModeArg>,
    tools: Vec<String>,
    extended_params: bool,
    no_fallbacks: bool,
    cdp_url: Option<String>,
    compact_schemas: bool,
    wrap_untrusted: bool,
    text_only: bool,
    max_chars: Option<usize>,
    budget_tokens: Option<usize>,
) -> Result<()> {
    static MCP_LEGACY_FLAGS_WARN: std::sync::Once = std::sync::Once::new();
    let explicit_legacy_flags = should_warn_legacy_mcp_flags(mode.is_some(), !tools.is_empty());
    if explicit_legacy_flags {
        MCP_LEGACY_FLAGS_WARN.call_once(|| {
            eprintln!(
                "warn [mcp] --mode and --tools are deprecated and ignored; serving the unified `bs_run` MCP tool unconditionally (use action policy filtering instead)."
            );
        });
    }
    if let Some(raw_cdp) = &cdp_url {
        validate_cdp_url(raw_cdp)?;
    }
    let svc = build_services(true)?;
    let loaded_cfg = crate::config::BsConfig::load().unwrap_or_default();
    let _ = loaded_cfg.mcp_mode;
    let _ = &loaded_cfg.enabled_tools;
    let (mcp_mode, enabled_tools) = (McpMode::Lean, Vec::new());
    // Use `with_policy` instead of `new` so `mcp_mode = "full"` / `enabled_tools` loaded from
    // `config.toml` do not emit the `--mode/--tools` deprecation warning when the user passed no
    // legacy CLI flags.
    let server = McpServer::with_policy(
        McpServices {
            fetcher: svc.fetcher,
            search: svc.search,
            extractor: svc.extractor,
            challenge_solver: svc.challenge_solver,
            cdp_bridge: None,
        },
        McpConfig {
            mode: mcp_mode,
            enabled_tools,
            allow_local_roots: loaded_cfg.allow_local_roots,
            extended_params,
            no_fallbacks,
            cdp_url,
            compact_schemas,
            text_only,
            max_chars,
            budget_tokens,
            wrap_untrusted,
            show_onboarding_hint: !loaded_cfg.first_run_seen
                && loaded_cfg.remind_after_sessions.is_none(),
        },
        bs_mcp::ActionPolicy::from_env(),
    );

    if http {
        serve_http(
            server,
            HttpConfig {
                host,
                port,
                auth_token,
                allowed_hosts,
                no_auth,
                ..HttpConfig::default()
            },
        )
        .await
    } else {
        serve_stdio(server).await.map_err(BeastError::Io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_mcp_flag_warning_only_fires_for_explicit_cli_flags() {
        assert!(!should_warn_legacy_mcp_flags(false, false));
        assert!(should_warn_legacy_mcp_flags(true, false));
        assert!(should_warn_legacy_mcp_flags(false, true));
        assert!(should_warn_legacy_mcp_flags(true, true));
    }

    fn sample_payload() -> serde_json::Value {
        let items: Vec<serde_json::Value> = (0..10)
            .map(|i| {
                serde_json::json!({
                    "id": i,
                    "title": format!("Item {i} with a reasonably long description for testing JSON budget compaction"),
                    "url": format!("https://example.com/item/{i}"),
                    "snippet": "x".repeat(200),
                })
            })
            .collect();
        serde_json::json!({
            "query": "rust async",
            "items": items,
        })
    }

    #[test]
    fn json_budget_compacts_at_500_chars() {
        let val = sample_payload();
        let out = render_json_with_budget(&val, Some(500));
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON at max_chars=500");
        assert!(
            out.chars().count() <= 500,
            "expected <= 500 chars, got {}",
            out.chars().count()
        );
        assert!(
            parsed.get("truncated").and_then(|v| v.as_bool()) == Some(true)
                || parsed.get("items").is_some()
        );
    }

    #[test]
    fn json_budget_emits_valid_truncated_envelope_at_10_chars() {
        let val = sample_payload();
        let out = render_json_with_budget(&val, Some(10));
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON at max_chars=10");
        assert_eq!(
            parsed.get("truncated").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(parsed.get("max_chars").and_then(|v| v.as_u64()), Some(10));
        assert!(
            parsed
                .get("original_chars")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                > 10
        );
        assert!(parsed.get("hint").and_then(|v| v.as_str()).is_some());
    }

    #[test]
    fn json_budget_emits_valid_truncated_envelope_at_0_chars() {
        let val = sample_payload();
        let out = render_json_with_budget(&val, Some(0));
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON at max_chars=0");
        assert_eq!(
            parsed.get("truncated").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(parsed.get("max_chars").and_then(|v| v.as_u64()), Some(0));
        assert!(
            parsed
                .get("original_chars")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                > 0
        );
        assert!(parsed.get("hint").and_then(|v| v.as_str()).is_some());
    }

    #[tokio::test]
    async fn cli_compact_budget_tokens_150_applies_600_char_cap() {
        let val = sample_payload();
        let opts = CompactOptions {
            text_only: false,
            max_chars: None,
            budget_tokens: Some(150),
            keep_urls: true,
        };
        let out = CLI_COMPACT
            .scope(opts, async move {
                assert_eq!(current_max_chars(), Some(600));
                render_json_with_budget(&val, current_max_chars())
            })
            .await;
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("must be valid JSON at budget_tokens=150");
        assert!(
            out.chars().count() <= 600,
            "expected <= 600 chars, got {}",
            out.chars().count()
        );
        assert!(
            parsed.get("truncated").and_then(|v| v.as_bool()) == Some(true)
                || parsed.get("items").is_some()
        );
    }

    #[test]
    fn max_chars_500_keeps_real_items_instead_of_stub() {
        let val = sample_payload();
        let out = render_json_with_budget(&val, Some(500));
        assert!(
            out.chars().count() <= 500,
            "expected <= 500 chars, got {}",
            out.chars().count()
        );
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("must be valid JSON");
        assert!(
            parsed.get("truncated").is_none(),
            "expected compacted items rather than truncated stub: {out}"
        );
        let items = parsed
            .get("items")
            .and_then(|v| v.as_array())
            .expect("expected items array");
        assert!(!items.is_empty(), "expected at least one retained item");
    }

    #[test]
    fn extract_stdout_routing_handles_none_dash_and_json() {
        assert!(is_extract_stdout(None, false));
        assert!(is_extract_stdout(Some(Path::new("-")), false));
        assert!(is_extract_stdout(Some(Path::new("out.md")), true));
        assert!(!is_extract_stdout(Some(Path::new("out.md")), false));
    }

    #[test]
    fn crawl_total_failure_detects_zero_pages_with_errors() {
        assert!(is_crawl_total_failure(0, 0, 1, 0));
        assert!(is_crawl_total_failure(0, 0, 0, 2));
        assert!(!is_crawl_total_failure(1, 0, 1, 0));
        assert!(!is_crawl_total_failure(0, 1, 0, 1));
        assert!(!is_crawl_total_failure(0, 0, 0, 0));
    }

    #[test]
    fn resolve_fetch_url_accepts_urls_and_domains_and_rejects_keywords() {
        assert_eq!(
            resolve_fetch_url("https://example.com").unwrap(),
            "https://example.com"
        );
        assert_eq!(
            resolve_fetch_url("example.com/path").unwrap(),
            "https://example.com/path"
        );
        assert!(matches!(
            resolve_fetch_url("not-a-url"),
            Err(BeastError::InvalidUrl(_))
        ));
        assert!(matches!(
            resolve_fetch_url(""),
            Err(BeastError::InvalidUrl(_))
        ));
        assert!(matches!(
            resolve_fetch_url("file:///etc/passwd"),
            Err(BeastError::InvalidUrl(_))
        ));
    }

    #[tokio::test]
    async fn resolve_crawl_url_preserves_ipv6_loopback_brackets() {
        struct PanicSearch;
        #[async_trait::async_trait]
        impl SearchProvider for PanicSearch {
            fn name(&self) -> &'static str {
                "panic"
            }
            async fn search(&self, _query: &str, _limit: usize) -> Result<bs_core::SearchResult> {
                panic!("must not call search for explicit http:// URL");
            }
        }
        assert_eq!(
            resolve_crawl_url("http://[::1]", &PanicSearch)
                .await
                .unwrap(),
            "http://[::1]"
        );
        assert_eq!(
            resolve_crawl_url("https://[::1]:8443/path", &PanicSearch)
                .await
                .unwrap(),
            "https://[::1]:8443/path"
        );
    }

    #[test]
    fn crawl_error_payload_omits_duplicate_suggestion_and_details_stats() {
        let stats = bs_crawl::CrawlStats {
            blocked_requests: 1,
            ..bs_crawl::CrawlStats::default()
        };
        let payload = build_crawl_error_payload("crawl failed: 0 pages crawled", &stats);
        assert!(payload.get("hint").is_some());
        assert!(payload.get("stats").is_some());
        assert!(payload.get("suggestion").is_none());
        assert!(payload.get("details").is_none());
    }

    #[test]
    fn empty_map_result_has_no_urls() {
        let res = empty_map_result("https://example.com");
        assert_eq!(res.seed_url, "https://example.com");
        assert!(res.urls.is_empty());
        assert!(res.sitemaps.is_empty());
    }

    #[test]
    fn status_hooks_and_byo_summary_are_read_only_and_secret_free() {
        let hooks = collect_hooks_status();
        assert!(matches!(
            hooks["hook_mode"].as_str(),
            Some("nudge" | "redirect" | "off")
        ));
        assert_eq!(hooks["opencode_redirect_downgrades_to_nudge"], true);

        let dir = std::env::temp_dir().join(format!("bs_status_byo_{}", std::process::id()));
        let byo = collect_byo_sources_summary(&[], &dir);
        assert_eq!(byo["count"], 0);
        assert_eq!(byo["sources"].as_array().unwrap().len(), 0);
        let serialized = serde_json::to_string(&byo).unwrap();
        assert!(!serialized.contains("secret"));
        assert!(!serialized.contains("token"));
    }
}
