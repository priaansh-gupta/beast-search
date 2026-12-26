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

/// Prints structured JSON (applying budget-safe compaction when `CLI_COMPACT` specifies
/// `max_chars` or `budget_tokens`) or compacted plain-text summary.
pub(crate) fn print_json_or_pretty<T: serde::Serialize>(value: &T, as_json: bool, summary: &str) {
    if !as_json {
        print_cli_text(summary);
        return;
    }
    let opts = CLI_COMPACT.try_with(|o| *o).unwrap_or_default();
    let max_chars = opts
        .max_chars
        .or_else(|| opts.budget_tokens.map(|t| t.saturating_mul(4)));
    let rendered = match max_chars {
        Some(limit) if limit > 0 => {
            if let Ok(mut json_val) = serde_json::to_value(value) {
                let compact = serde_json::to_string(&json_val).unwrap_or_default();
                if compact.chars().count() <= limit {
                    compact
                } else {
                    compact_json_value(&mut json_val, limit);
                    let trimmed = serde_json::to_string(&json_val).unwrap_or_default();
                    if trimmed.chars().count() <= limit {
                        trimmed
                    } else {
                        serde_json::json!({
                            "truncated": true,
                            "max_chars": limit,
                            "original_chars": compact.chars().count(),
                            "hint": "Use smaller --limit or narrower query to fit within budget."
                        })
                        .to_string()
                    }
                }
            } else {
                serde_json::to_string(value).unwrap_or_default()
            }
        }
        _ => serde_json::to_string_pretty(value).unwrap_or_default(),
    };
    println!("{rendered}");
}

fn compact_json_value(val: &mut serde_json::Value, budget: usize) {
    // First pass: shrink long string fields and large arrays progressively.
    let string_cap = (budget / 8).clamp(80, 1000);
    let array_cap = (budget / 250).clamp(3, 25);
    truncate_json_recursive(val, string_cap, array_cap);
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
use bs_mcp::tools::{McpMode, McpServices, validate_cdp_url};
use bs_mcp::{McpConfig, McpServer};
use bs_search::{DEFAULT_LIMIT, MAX_LIMIT, MetaSearchEngine, format_search_result};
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
pub async fn run_search(query: &str, limit: usize, as_json: bool) -> Result<()> {
    let svc = build_services(false)?;
    let clamped = if limit == 0 {
        DEFAULT_LIMIT
    } else {
        limit.min(MAX_LIMIT)
    };
    let result = svc.search.search(query, clamped).await?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).unwrap_or_default()
        );
    } else {
        print_cli_text(&format_search_result(&result, clamped));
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

    let svc = build_services(false)?;
    let clamped = if limit == 0 {
        DEFAULT_LIMIT
    } else {
        limit.min(MAX_LIMIT)
    };

    let mut results = Vec::with_capacity(cleaned.len());
    for query in &cleaned {
        let mut res = svc.search.search(query, clamped).await?;
        let mut seen = HashSet::new();
        res.hits.retain(|hit| seen.insert(hit.url.clone()));
        results.push(res);
    }

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&results).unwrap_or_default()
        );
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
) -> Result<()> {
    let svc = build_services(!no_challenges)?;
    let resolved_url = resolve_target_url(url, svc.search.as_ref()).await?;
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
        let doc = bs_extract::Document::parse(&resp.body, &resp.url, resp.charset.as_deref());
        let val = bs_extract::presets::extract_preset(&doc, ep);
        let out = json!({
            "url": resp.url,
            "status": resp.status,
            "preset": ep.as_str(),
            "data": val,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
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
            true,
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
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        let mut rendered = String::new();
        if !title.is_empty() && extract_fmt == ExtractFormat::Markdown {
            rendered.push_str(&format!("# {title}\n{}\n\n", resp.url));
        }
        rendered.push_str(&text);
        print_cli_text(&rendered);
    }
    Ok(())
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

/// Executes `bs extract`.
#[allow(clippy::too_many_arguments)]
pub async fn run_extract(
    method: ExtractMethod,
    url: &str,
    out_path: &Path,
    css_selector: Option<String>,
    main_only: bool,
    headers: &[String],
    data: Option<String>,
    json_body: Option<String>,
    cookies: Option<String>,
    impersonate: &str,
    timeout_secs: u64,
) -> Result<()> {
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
    let ext = out_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("md")
        .to_ascii_lowercase();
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

    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(out_path, serialized.as_bytes()).await?;
    eprintln!("Saved extracted content to {}", out_path.display());
    Ok(())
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
    let resolved_url = resolve_target_url(url, svc.search.as_ref()).await?;
    let mut cfg = SpiderConfig::for_url(&resolved_url);
    cfg.max_depth = depth;
    cfg.max_pages = max_pages.max(1);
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
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&stats).unwrap_or_default()
        );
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
    let svc = build_services(false)?;
    let resolved_url = resolve_target_url(url, svc.search.as_ref()).await?;
    let mut cfg = MapConfig::for_url(&resolved_url);
    cfg.max_urls = max_urls.max(1);
    cfg.include_links = !no_links;

    let result = map_site(svc.fetcher.as_ref(), &cfg).await?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).unwrap_or_default()
        );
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
#[allow(clippy::too_many_arguments)]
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
    if let Some(raw_cdp) = &cdp_url {
        validate_cdp_url(raw_cdp)?;
    }
    let svc = build_services(true)?;
    let loaded_cfg = crate::config::BsConfig::load().unwrap_or_default();
    let effective_mode = mode.unwrap_or(match loaded_cfg.mcp_mode {
        crate::config::ConfigMcpMode::Lean => McpModeArg::Lean,
        crate::config::ConfigMcpMode::Full => McpModeArg::Full,
        crate::config::ConfigMcpMode::Custom => McpModeArg::Custom,
    });
    let (mcp_mode, enabled_tools) = match effective_mode {
        McpModeArg::Lean => (McpMode::Lean, Vec::new()),
        McpModeArg::Discover => (McpMode::Discover, Vec::new()),
        McpModeArg::Full => (McpMode::Full, Vec::new()),
        McpModeArg::Custom => {
            let list = if tools.is_empty() {
                loaded_cfg.enabled_tools
            } else {
                tools
            };
            (McpMode::Custom, list)
        }
    };
    let server = McpServer::new(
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
