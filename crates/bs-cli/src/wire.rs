#![forbid(unsafe_code)]
//! Wiring between CLI commands and `bs-*` crate implementations.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bs_challenge::QuickJsChallengeSolver;
use bs_core::BeastFetcher;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeSolver, ExtractFormat, ExtractOptions, Extractor, FetchRequest, Fetcher, HttpMethod,
    ImpersonateProfile, SearchProvider,
};
use bs_crawl::{CrawlFormat, Spider, SpiderConfig};
use bs_extract::BeastExtractor;
use bs_mcp::http::{HttpConfig, serve_http};
use bs_mcp::stdio::serve_stdio;
use bs_mcp::tools::{McpMode, McpServices, validate_cdp_url};
use bs_mcp::{McpConfig, McpServer};
use bs_search::{DEFAULT_LIMIT, MAX_LIMIT, MetaSearchEngine, format_search_result};
use serde_json::json;

use crate::cli::{ExtractMethod, McpModeArg};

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
        println!("{}", format_search_result(&result, clamped));
    }
    Ok(())
}

/// Executes `bs fetch`.
#[allow(clippy::too_many_arguments)]
pub async fn run_fetch(
    url: &str,
    format: &str,
    css: Option<String>,
    impersonate: &str,
    no_fallbacks: bool,
    no_challenges: bool,
    timeout_ms: u64,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(!no_challenges)?;
    let extract_fmt = parse_extract_format(format)?;
    let mut req = FetchRequest::get(url);
    req.impersonate = parse_impersonate(impersonate)?;
    req.allow_fallbacks = !no_fallbacks;
    req.solve_challenges = !no_challenges;
    req.timeout_ms = timeout_ms.max(1);

    let resp = svc.fetcher.fetch(req).await?;
    let (title, text) = match (extract_fmt, &css, &resp.text) {
        (ExtractFormat::Markdown, None, Some(txt)) => {
            (resp.title.clone().unwrap_or_default(), txt.clone())
        }
        _ => extract_body(
            &*svc.extractor,
            &resp.body,
            &resp.url,
            resp.charset.as_deref(),
            extract_fmt,
            css,
            true,
        )?,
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
        if !title.is_empty() && extract_fmt == ExtractFormat::Markdown {
            println!("# {title}\n{}\n", resp.url);
        }
        println!("{text}");
    }
    Ok(())
}

fn extract_body(
    extractor: &dyn Extractor,
    body: &[u8],
    url: &str,
    charset: Option<&str>,
    format: ExtractFormat,
    css_selector: Option<String>,
    main_content_only: bool,
) -> Result<(String, String)> {
    let opts = ExtractOptions {
        base_url: url.to_string(),
        charset: charset.map(str::to_string),
        format,
        css_selector,
        main_content_only,
    };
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
    let mut cfg = SpiderConfig::for_url(url);
    cfg.max_depth = depth;
    cfg.max_pages = max_pages.max(1);
    cfg.concurrent_requests = concurrency.max(1);
    cfg.robots_txt_obey = robots;
    cfg.allowed_domains = allowed_domains;
    cfg.css_selector = css_selector;
    cfg.crawldir = crawldir;

    if let Some(fmt_str) = format {
        cfg.format = fmt_str.parse()?;
    } else if let Some(path) = &out {
        if let Some(inferred) = CrawlFormat::from_path(path) {
            cfg.format = inferred;
        }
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

/// Executes `bs mcp`.
#[allow(clippy::too_many_arguments)]
pub async fn run_mcp(
    http: bool,
    host: String,
    port: u16,
    auth_token: Option<String>,
    allowed_hosts: Vec<String>,
    no_auth: bool,
    mode: McpModeArg,
    extended_params: bool,
    no_fallbacks: bool,
    cdp_url: Option<String>,
) -> Result<()> {
    if let Some(raw_cdp) = &cdp_url {
        validate_cdp_url(raw_cdp)?;
    }
    let svc = build_services(true)?;
    let mcp_mode = match mode {
        McpModeArg::Lean => McpMode::Lean,
        McpModeArg::Full => McpMode::Full,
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
            extended_params,
            no_fallbacks,
            cdp_url,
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
