#![forbid(unsafe_code)]
//! Execution handlers for `search`, `fetch`, `extract`, and `fetch_batch` MCP tools.

use std::collections::HashSet;

use bs_core::error::BeastError;
use bs_core::traits::{ExtractFormat, ExtractOptions, FetchRequest, FetchResponse, PruneMode};
use bs_extract::selector::{RegexSearchOptions, Selector};
use serde_json::{Map, Value};
use tokio::task::JoinSet;

use crate::batch::{parse_batch_request, run_batch_with_roots};
use crate::cache::{PageCache, PageCacheKey, format_page_chunk};
use crate::tools::{
    DEFAULT_LIMIT, MAX_BATCH_QUERIES, MAX_BATCH_URLS, MAX_LIMIT, MAX_MAP_TIMEOUT_MS, MAX_MAP_URLS,
    McpMode, McpServices, format_search_result, parse_format, parse_limit_strict, parse_number,
};

pub(crate) async fn run_search(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if query.is_empty() {
        return Err(BeastError::SearchEmptyQuery.to_string());
    }
    if query.contains("!!") {
        return Err(BeastError::SearchBangUnsupported.to_string());
    }
    let scope = args
        .get("scope")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let effective_query = match scope {
        Some(s) if s.contains('.') && !s.contains(':') && !s.contains(' ') => {
            format!("{query} site:{s}")
        }
        Some(s) => format!("{query} {s}"),
        None => query.to_string(),
    };
    let limit = parse_limit_strict(args.get("limit"), DEFAULT_LIMIT, 0, MAX_LIMIT)?;
    if limit == 0 {
        return Ok(serde_json::json!({
            "query": query,
            "hits": [],
            "results": [],
        })
        .to_string());
    }
    let res = services
        .search
        .search(&effective_query, limit)
        .await
        .map_err(|e| e.to_string())?;
    Ok(format_search_result(&res, limit))
}

pub(crate) async fn run_fetch(
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
) -> Result<String, String> {
    let address = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let offset = parse_number(args.get("offset"), 0);

    let allow_ext = extended_params || mode == McpMode::Full;
    let custom_format = allow_ext
        .then(|| args.get("format").and_then(Value::as_str))
        .flatten();
    let custom_css = allow_ext
        .then(|| {
            args.get("css_selector")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .flatten();

    let is_full = mode == McpMode::Full;
    let raw = is_full && args.get("raw").and_then(Value::as_bool).unwrap_or(false);
    let outline = is_full
        && args
            .get("outline")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let no_links = is_full
        && args
            .get("no_links")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let max_chars = if is_full {
        args.get("max_chars")
            .map(|v| parse_number(Some(v), 0))
            .filter(|&n| n > 0)
    } else {
        None
    };

    let format = parse_format(custom_format.unwrap_or("markdown"))?;
    let prune_mode = if raw {
        PruneMode::None
    } else {
        PruneMode::Balanced
    };
    let negotiate_markdown = !raw && format == ExtractFormat::Markdown;

    if custom_css.is_none() {
        let cache_key = PageCacheKey {
            url: address.to_string(),
            format,
            outline,
            prune: prune_mode,
            no_links,
            max_chars,
        };
        if offset > 0
            && let Some(hit) = cache.get_entry(&cache_key)
        {
            return Ok(format_page_chunk(&hit.url, &hit.title, &hit.text, offset));
        }
        let mut opts = ExtractOptions::markdown(address);
        opts.format = format;
        opts.prune_mode = prune_mode;
        opts.no_links = no_links;
        opts.max_chars = max_chars;
        opts.outline = outline;

        let (url, title, text) =
            fetch_and_extract(address, services, opts, no_fallbacks, negotiate_markdown).await?;
        cache.insert_entry(cache_key, url.clone(), title.clone(), text.clone());
        return Ok(format_page_chunk(&url, &title, &text, offset));
    }

    let mut opts = ExtractOptions::markdown(address);
    opts.format = format;
    opts.css_selector = custom_css.map(str::to_string);
    opts.prune_mode = prune_mode;
    opts.no_links = no_links;
    opts.max_chars = max_chars;
    opts.outline = outline;

    let (url, title, text) =
        fetch_and_extract(address, services, opts, no_fallbacks, negotiate_markdown).await?;
    Ok(format_page_chunk(&url, &title, &text, offset))
}

pub(crate) async fn run_extract(
    args: &Map<String, Value>,
    services: &McpServices,
    no_fallbacks: bool,
) -> Result<String, String> {
    let address = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let format = parse_format(
        args.get("format")
            .and_then(Value::as_str)
            .unwrap_or("markdown"),
    )?;
    let css_selector = args
        .get("css_selector")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let regex = args
        .get("regex")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let main_content_only = args
        .get("main_content_only")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let raw = args.get("raw").and_then(Value::as_bool).unwrap_or(false);
    let outline = args
        .get("outline")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let no_links = args
        .get("no_links")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_chars = args
        .get("max_chars")
        .map(|v| parse_number(Some(v), 0))
        .filter(|&n| n > 0);
    let prune_mode = if raw {
        PruneMode::None
    } else {
        PruneMode::Balanced
    };
    let negotiate_markdown = !raw && format == ExtractFormat::Markdown;

    if let Some(pattern) = regex {
        let resp = fetch_raw(address, services, no_fallbacks, false).await?;
        let sel = Selector::parse_bytes(&resp.body, &resp.url, resp.charset.as_deref());
        let matches = sel
            .find_by_regex(pattern, RegexSearchOptions::default())
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = matches.into_iter().map(|el| el.text()).collect();
        return Ok(if lines.is_empty() {
            "(no matches)".to_string()
        } else {
            lines.join("\n")
        });
    }

    let mut opts = ExtractOptions::markdown(address);
    opts.format = format;
    opts.css_selector = css_selector;
    opts.main_content_only = main_content_only;
    opts.prune_mode = prune_mode;
    opts.no_links = no_links;
    opts.max_chars = max_chars;
    opts.outline = outline;

    let (url, title, text) =
        fetch_and_extract(address, services, opts, no_fallbacks, negotiate_markdown).await?;
    Ok(format_page_chunk(&url, &title, &text, 0))
}

pub(crate) async fn run_fetch_batch(
    args: &Map<String, Value>,
    services: &McpServices,
    no_fallbacks: bool,
) -> Result<String, String> {
    let urls: Vec<String> = args
        .get("urls")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if urls.is_empty() {
        return Err("urls must be a non-empty array of URLs".to_string());
    }
    if urls.len() > MAX_BATCH_URLS {
        return Err(format!(
            "urls exceeds maximum of {MAX_BATCH_URLS} per batch"
        ));
    }

    let max_chars = parse_number(args.get("max_chars"), 8_000).clamp(200, 40_000);
    let mut set = JoinSet::new();
    for (idx, url) in urls.into_iter().enumerate() {
        let svc = services.clone();
        set.spawn(async move {
            let mut opts = ExtractOptions::markdown(&url);
            opts.prune_mode = PruneMode::Balanced;
            let res = fetch_and_extract(&url, &svc, opts, no_fallbacks, true).await;
            (idx, url, res)
        });
    }

    let mut ordered = Vec::new();
    while let Some(joined) = set.join_next().await {
        if let Ok(item) = joined {
            ordered.push(item);
        }
    }
    ordered.sort_by_key(|(idx, _, _)| *idx);

    let sections: Vec<String> = ordered
        .into_iter()
        .map(|(_, req_url, res)| match res {
            Ok((url, title, text)) => {
                let clipped: String = text.chars().take(max_chars).collect();
                let head = if title.is_empty() {
                    url
                } else {
                    format!("# {title}\n{url}")
                };
                format!("{head}\n\n{clipped}")
            }
            Err(err) => format!("{req_url}\n\n[error] {err}"),
        })
        .collect();

    Ok(sections.join("\n\n---\n\n"))
}

pub(crate) async fn run_map(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let address = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if address.is_empty() {
        return Err("url must be a non-empty http or https URL".to_string());
    }

    let max_urls = parse_number(args.get("max_urls"), MAX_MAP_URLS).clamp(1, MAX_MAP_URLS);
    let timeout_ms =
        u64::try_from(parse_number(args.get("timeout_ms"), 15_000).clamp(500, MAX_MAP_TIMEOUT_MS))
            .unwrap_or(30_000);
    let include_links = args
        .get("include_links")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let mut cfg = bs_crawl::MapConfig::for_url(address);
    cfg.max_urls = max_urls;
    cfg.timeout_ms = timeout_ms;
    cfg.include_links = include_links;

    let res = bs_crawl::map_site(services.fetcher.as_ref(), &cfg)
        .await
        .map_err(|e| e.to_string())?;

    let mut out = format!("Seed: {}\nURLs ({}):", res.seed_url, res.urls.len());
    for u in &res.urls {
        out.push('\n');
        out.push_str(u);
    }
    if !res.sitemaps.is_empty() {
        out.push_str(&format!("\n\nSitemaps ({}):", res.sitemaps.len()));
        for s in &res.sitemaps {
            out.push('\n');
            out.push_str(s);
        }
    }
    if let Some(llms) = &res.llms_txt {
        out.push_str("\n\n[llms.txt]\n");
        out.push_str(llms);
    }
    if let Some(llms_full) = &res.llms_full_txt {
        out.push_str("\n\n[llms-full.txt]\n");
        out.push_str(llms_full);
    }
    Ok(out)
}

pub(crate) async fn run_search_batch(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let queries: Vec<String> = args
        .get("queries")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if queries.is_empty() {
        return Err("queries must be a non-empty array of search queries".to_string());
    }
    if queries.len() > MAX_BATCH_QUERIES {
        return Err(format!(
            "queries exceeds maximum of {MAX_BATCH_QUERIES} per batch"
        ));
    }
    for q in &queries {
        if q.contains("!!") {
            return Err(BeastError::SearchBangUnsupported.to_string());
        }
    }

    let limit = parse_limit_strict(args.get("limit"), DEFAULT_LIMIT, 0, MAX_LIMIT)?;
    if limit == 0 {
        return Ok(serde_json::json!({
            "queries": queries,
            "results": [],
        })
        .to_string());
    }
    let mut sections = Vec::with_capacity(queries.len());
    // Execute sequentially (1-by-1) to avoid tripping EngineHealth 429/CAPTCHA cooldowns.
    for query in queries {
        match services.search.search(&query, limit).await {
            Ok(mut res) => {
                let mut seen = HashSet::new();
                res.hits.retain(|hit| seen.insert(hit.url.clone()));
                sections.push(format!(
                    "## {query}\n\n{}",
                    format_search_result(&res, limit)
                ));
            }
            Err(err) => {
                sections.push(format!("## {query}\n\n[error] {err}"));
            }
        }
    }

    Ok(sections.join("\n\n---\n\n"))
}

pub(crate) async fn run_batch_tool(
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[std::path::PathBuf],
) -> Result<String, String> {
    let req = parse_batch_request(args)?;
    let compact = req.compact;
    let outcome =
        run_batch_with_roots(req, services, cache, no_fallbacks, allow_local_roots).await?;
    Ok(outcome.format_text(compact))
}

async fn fetch_raw(
    url: &str,
    services: &McpServices,
    no_fallbacks: bool,
    negotiate_markdown: bool,
) -> Result<FetchResponse, String> {
    let mut req = FetchRequest::get(url);
    req.allow_fallbacks = !no_fallbacks;
    req.solve_challenges = services.challenge_solver.is_some();
    req.negotiate_markdown = negotiate_markdown;

    match services.fetcher.fetch(req).await {
        Ok(resp) => Ok(resp),
        Err(err) => {
            if let Some(cdp) = &services.cdp_bridge
                && let Ok(html) = cdp.fetch_html(url).await
            {
                return Ok(FetchResponse {
                    url: url.to_string(),
                    status: 200,
                    content_type: "text/html".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: html.into_bytes().into(),
                    title: None,
                    text: None,
                    elapsed_ms: 0,
                });
            }
            Err(err.to_string())
        }
    }
}

async fn fetch_and_extract(
    url: &str,
    services: &McpServices,
    mut opts: ExtractOptions,
    no_fallbacks: bool,
    negotiate_markdown: bool,
) -> Result<(String, String, String), String> {
    let resp = fetch_raw(url, services, no_fallbacks, negotiate_markdown).await?;
    let is_default_md = opts.format == ExtractFormat::Markdown
        && opts.css_selector.is_none()
        && opts.main_content_only
        && opts.prune_mode == PruneMode::None
        && !opts.no_links
        && opts.max_chars.is_none()
        && !opts.outline;

    if resp.content_type == "text/markdown"
        && let Some(text) = resp.text
    {
        return Ok((resp.url, resp.title.unwrap_or_default(), text));
    }

    if is_default_md && let Some(text) = resp.text {
        return Ok((resp.url, resp.title.unwrap_or_default(), text));
    }

    let is_html = matches!(
        resp.content_type.as_str(),
        "text/html" | "application/xhtml+xml" | ""
    );
    if is_html && !resp.body.is_empty() {
        opts.base_url = resp.url.clone();
        opts.charset = resp.charset.clone();
        let page = services
            .extractor
            .extract(&resp.body, &opts)
            .map_err(|e| e.to_string())?;
        return Ok((page.url, page.title, page.text));
    }

    let fallback_text = resp
        .text
        .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned());
    Ok((resp.url, resp.title.unwrap_or_default(), fallback_text))
}
