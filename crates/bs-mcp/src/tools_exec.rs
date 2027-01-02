#![forbid(unsafe_code)]
//! Execution handlers for `search`, `fetch`, `extract`, and `fetch_batch` MCP tools.

use std::collections::HashSet;

use bs_core::error::BeastError;
use bs_core::traits::{ExtractFormat, ExtractOptions, FetchRequest, FetchResponse, PruneMode};
use bs_core::url_norm::{host_key, normalize_url_strip_tracking};
use bs_extract::selector::{RegexSearchOptions, Selector};
use serde_json::{Map, Value};
use tokio::task::JoinSet;

use crate::batch::{parse_batch_request, run_batch_with_policy};
use crate::cache::{PageCache, PageCacheKey, format_page_chunk};
use crate::protocol::ActionPolicy;
#[allow(deprecated)]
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
    let effective_query = build_scoped_query(query, scope)?;
    let limit = parse_limit_strict(args.get("limit"), DEFAULT_LIMIT, 0, MAX_LIMIT)?;
    if limit == 0 {
        return Ok(serde_json::json!({
            "query": query,
            "hits": [],
            "results": [],
        })
        .to_string());
    }
    let engines: Option<Vec<String>> = match args.get("engines") {
        None | Some(Value::Null) => None,
        Some(Value::Array(arr)) => {
            let mut list = Vec::with_capacity(arr.len());
            for item in arr {
                let name = item
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "engines must be an array of non-empty strings".to_string())?;
                list.push(name.to_ascii_lowercase());
            }
            (!list.is_empty()).then_some(list)
        }
        Some(Value::String(s)) => {
            let list: Vec<String> = s
                .split(',')
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| !p.is_empty())
                .collect();
            (!list.is_empty()).then_some(list)
        }
        Some(_) => return Err("engines must be an array of strings or CSV string".to_string()),
    };
    let res = services
        .search
        .search(&effective_query, limit)
        .await
        .map_err(|e| e.to_string())?;
    let mut formatted = format_search_result(&res, limit);
    if let Some(engs) = engines {
        formatted.push_str(&format!(
            "\n\n[note: engines filter {:?} was accepted; server-side meta-search routes automatically]",
            engs
        ));
    }
    Ok(formatted)
}

#[allow(deprecated)]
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
    let offset = match args.get("offset") {
        None | Some(Value::Null) => 0,
        Some(v) => parse_limit_strict(Some(v), 0, 0, usize::MAX)
            .map_err(|_| "invalid offset: expected a non-negative integer".to_string())?,
    };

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
    let negotiate_markdown = !raw && format == ExtractFormat::Markdown && custom_css.is_none();

    let expected_hash = args
        .get("snapshot_hash")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cache_key = fetch_cache_key(
        address, custom_css, format, outline, prune_mode, no_links, max_chars,
    );
    if offset > 0 {
        match cache.get_entry_checked(&cache_key, expected_hash) {
            Ok(Some(hit)) => {
                return Ok(format_page_chunk(&hit.url, &hit.title, &hit.text, offset));
            }
            Ok(None) => {}
            Err(_actual_hash) => {
                return Err(
                    "SNAPSHOT_STALE: cached page changed; restart pagination from offset=0"
                        .to_string(),
                );
            }
        }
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
    cache.insert_entry(cache_key, url.clone(), title.clone(), text.clone());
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
    let preset_raw = args
        .get("preset")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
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
    let negotiate_markdown = !raw && format == ExtractFormat::Markdown && css_selector.is_none();

    if let Some(raw_preset) = preset_raw {
        let preset = bs_extract::presets::ExtractionPreset::parse(raw_preset).ok_or_else(|| {
            format!(
                "unsupported extract preset '{raw_preset}': expected article, tables, links, json_ld, og, pricing, forms, or headings"
            )
        })?;
        let resp = fetch_raw(address, services, no_fallbacks, false).await?;
        let data = if preset == bs_extract::presets::ExtractionPreset::Tables {
            let html = String::from_utf8_lossy(&resp.body);
            let rich = bs_extract::tables::extract_tables(&html, Some(&resp.url));
            serde_json::to_value(rich).unwrap_or_else(|_| serde_json::json!([]))
        } else {
            let doc =
                bs_extract::parser::Document::parse(&resp.body, &resp.url, resp.charset.as_deref());
            bs_extract::presets::extract_preset(&doc, preset)
        };
        let payload = serde_json::json!({
            "url": resp.url,
            "preset": preset.as_str(),
            "data": data,
        });
        let mut out = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("failed to serialize extract preset: {e}"))?;
        if let Some(cap) = max_chars {
            out = out.chars().take(cap).collect();
        }
        return Ok(out);
    }

    if let Some(pattern) = regex {
        let resp = fetch_raw(address, services, no_fallbacks, false).await?;
        let sel = Selector::parse_bytes(&resp.body, &resp.url, resp.charset.as_deref());
        let matches = sel
            .find_by_regex(pattern, RegexSearchOptions::default())
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = matches.into_iter().map(|el| el.text()).collect();
        let mut out = if lines.is_empty() {
            "(no matches)".to_string()
        } else {
            lines.join("\n")
        };
        if outline && !lines.is_empty() {
            out.insert_str(0, &format!("Matches ({}):\n", lines.len()));
        }
        if let Some(cap) = max_chars {
            out = out.chars().take(cap).collect();
        }
        return Ok(out);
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
    let urls = parse_non_empty_string_array(args.get("urls"), "urls")?;
    if urls.len() > MAX_BATCH_URLS {
        return Err(format!(
            "urls exceeds maximum of {MAX_BATCH_URLS} per batch"
        ));
    }

    let max_chars = parse_number(args.get("max_chars"), 8_000).clamp(200, 40_000);
    let mut set = JoinSet::new();
    let mut task_meta = std::collections::HashMap::new();
    for (idx, url) in urls.into_iter().enumerate() {
        let svc = services.clone();
        let req_url = url.clone();
        let handle = set.spawn(async move {
            let mut opts = ExtractOptions::markdown(&url);
            opts.prune_mode = PruneMode::Balanced;
            let res = fetch_and_extract(&url, &svc, opts, no_fallbacks, true).await;
            (idx, url, res)
        });
        task_meta.insert(handle.id(), (idx, req_url));
    }

    let mut ordered = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(item) => ordered.push(item),
            Err(join_err) => {
                let (idx, req_url) = task_meta
                    .get(&join_err.id())
                    .cloned()
                    .unwrap_or_else(|| (usize::MAX, String::from("batch item")));
                let reason = if join_err.is_cancelled() {
                    "fetch task cancelled"
                } else if join_err.is_panic() {
                    "fetch task panicked"
                } else {
                    "fetch task failed"
                };
                ordered.push((idx, req_url, Err(reason.to_string())));
            }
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
            Err(err) => format!("{req_url}\n\n[error] {}", scrub_batch_error(&err)),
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

    let limit_val = args
        .get("max_urls")
        .filter(|v| !v.is_null())
        .or_else(|| args.get("limit"));
    let max_urls = parse_limit_strict(limit_val, MAX_MAP_URLS, 0, MAX_MAP_URLS)?;
    if max_urls == 0 {
        return Ok(format!("Seed: {address}\nURLs (0):"));
    }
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
    let queries = parse_non_empty_string_array(args.get("queries"), "queries")?;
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
    let mut seen = HashSet::new();
    // Execute sequentially (1-by-1) to avoid tripping EngineHealth 429/CAPTCHA cooldowns.
    for query in queries {
        match services.search.search(&query, limit).await {
            Ok(mut res) => {
                res.hits.retain(|hit| {
                    let key =
                        normalize_url_strip_tracking(&hit.url).unwrap_or_else(|| hit.url.clone());
                    seen.insert(key)
                });
                sections.push(format!(
                    "## {query}\n\n{}",
                    format_search_result(&res, limit)
                ));
            }
            Err(err) => {
                sections.push(format!(
                    "## {query}\n\n[error] {}",
                    scrub_batch_error(&err.to_string())
                ));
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
    policy: &ActionPolicy,
) -> Result<String, String> {
    let req = parse_batch_request(args)?;
    let compact = req.compact;
    let outcome = run_batch_with_policy(
        req,
        services,
        cache,
        no_fallbacks,
        allow_local_roots,
        policy,
    )
    .await?;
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

fn build_scoped_query(query: &str, scope: Option<&str>) -> Result<String, String> {
    let Some(raw) = scope.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(query.to_string());
    };
    let lower = raw.to_ascii_lowercase();
    let candidate = if let Some(rest) = lower.strip_prefix("site:") {
        raw[raw.len() - rest.len()..].trim()
    } else {
        raw
    };
    let cand_lower = candidate.to_ascii_lowercase();
    if cand_lower.starts_with("http://") || cand_lower.starts_with("https://") {
        let host = host_key(candidate).ok_or_else(|| {
            format!("invalid scope URL '{raw}': expected a valid http/https host")
        })?;
        return Ok(format!("{query} site:{host}"));
    }
    if candidate.contains('.') && !candidate.contains(':') && !candidate.contains(' ') {
        return Ok(format!("{query} site:{candidate}"));
    }
    Ok(format!("{query} {raw}"))
}

fn fetch_cache_key(
    address: &str,
    custom_css: Option<&str>,
    format: ExtractFormat,
    outline: bool,
    prune: PruneMode,
    no_links: bool,
    max_chars: Option<usize>,
) -> PageCacheKey {
    let url = match custom_css {
        Some(sel) => format!("{address}\0css:{sel}"),
        None => address.to_string(),
    };
    PageCacheKey {
        url,
        format,
        outline,
        prune,
        no_links,
        max_chars,
    }
}

fn parse_non_empty_string_array(value: Option<&Value>, field: &str) -> Result<Vec<String>, String> {
    let Some(arr) = value.and_then(Value::as_array) else {
        return Err(format!("{field} must be a non-empty array of strings"));
    };
    if arr.is_empty() {
        return Err(format!("{field} must be a non-empty array of strings"));
    }
    let mut out = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let Some(s) = item.as_str() else {
            return Err(format!("{field}[{idx}] must be a non-empty string"));
        };
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(format!("{field}[{idx}] must not be empty"));
        }
        out.push(trimmed.to_string());
    }
    Ok(out)
}

fn scrub_batch_error(err: &str) -> String {
    let single_line: String = err
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = single_line.trim();
    if trimmed.is_empty() {
        "request failed".to_string()
    } else {
        trimmed.chars().take(240).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use async_trait::async_trait;
    use bs_core::error::Result as CoreResult;
    use bs_core::traits::{
        ExtractedPage, Extractor, Fetcher, SearchHit, SearchProvider, SearchResult,
    };
    use serde_json::json;

    use super::*;

    struct RecordingSearch {
        queries: Mutex<Vec<String>>,
        hits_by_query: Mutex<Vec<(String, Vec<SearchHit>)>>,
    }

    impl RecordingSearch {
        fn new(hits_by_query: Vec<(&str, Vec<SearchHit>)>) -> Self {
            Self {
                queries: Mutex::new(Vec::new()),
                hits_by_query: Mutex::new(
                    hits_by_query
                        .into_iter()
                        .map(|(q, h)| (q.to_string(), h))
                        .collect(),
                ),
            }
        }
    }

    #[async_trait]
    impl SearchProvider for RecordingSearch {
        fn name(&self) -> &'static str {
            "mock"
        }

        async fn search(&self, query: &str, _limit: usize) -> CoreResult<SearchResult> {
            self.queries.lock().unwrap().push(query.to_string());
            let hits = self
                .hits_by_query
                .lock()
                .unwrap()
                .iter()
                .find(|(q, _)| q == query)
                .map(|(_, h)| h.clone())
                .unwrap_or_default();
            Ok(SearchResult {
                query: query.to_string(),
                hits,
                ..SearchResult::default()
            })
        }
    }

    struct CountingFetcher {
        calls: AtomicUsize,
        last_negotiate_markdown: AtomicBool,
        body: Vec<u8>,
        panic_url: Option<String>,
    }

    impl CountingFetcher {
        fn new(body: &str) -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_negotiate_markdown: AtomicBool::new(false),
                body: body.as_bytes().to_vec(),
                panic_url: None,
            }
        }

        fn with_panic_url(body: &str, panic_url: &str) -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_negotiate_markdown: AtomicBool::new(false),
                body: body.as_bytes().to_vec(),
                panic_url: Some(panic_url.to_string()),
            }
        }
    }

    #[async_trait]
    impl Fetcher for CountingFetcher {
        async fn fetch(&self, request: FetchRequest) -> CoreResult<FetchResponse> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.last_negotiate_markdown
                .store(request.negotiate_markdown, Ordering::SeqCst);
            if self.panic_url.as_deref() == Some(request.url.as_str()) {
                panic!("simulated worker panic");
            }
            Ok(FetchResponse {
                url: request.url,
                status: 200,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: self.body.clone().into(),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    struct EchoExtractor;

    impl Extractor for EchoExtractor {
        fn extract_into(
            &self,
            body: &[u8],
            options: &ExtractOptions,
            scratch: &mut String,
        ) -> CoreResult<ExtractedPage> {
            scratch.clear();
            let sel = options.css_selector.as_deref().unwrap_or("all");
            let text = format!("[{sel}] {}", String::from_utf8_lossy(body));
            scratch.push_str(&text);
            Ok(ExtractedPage {
                url: options.base_url.clone(),
                title: "Mock".to_string(),
                text,
                link_count: 0,
            })
        }
    }

    fn make_services(search: Arc<dyn SearchProvider>, fetcher: Arc<dyn Fetcher>) -> McpServices {
        McpServices {
            fetcher,
            search,
            extractor: Arc::new(EchoExtractor),
            challenge_solver: None,
            cdp_bridge: None,
        }
    }

    fn hit(title: &str, url: &str) -> SearchHit {
        SearchHit {
            title: title.to_string(),
            url: url.to_string(),
            snippet: "snippet".to_string(),
            engine: "mock".to_string(),
            score: 1.0,
        }
    }

    fn args_of(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn scope_url_strips_scheme_and_path() {
        assert_eq!(
            build_scoped_query("rust", Some("https://Example.COM/docs?a=1")).unwrap(),
            "rust site:example.com"
        );
        assert_eq!(
            build_scoped_query("rust", Some("site:https://docs.rs/tokio")).unwrap(),
            "rust site:docs.rs"
        );
        assert_eq!(
            build_scoped_query("rust", Some("example.com")).unwrap(),
            "rust site:example.com"
        );
        assert!(build_scoped_query("rust", Some("https://")).is_err());
    }

    #[tokio::test]
    async fn search_limit_zero_short_circuits_and_negative_rejected() {
        let search = Arc::new(RecordingSearch::new(vec![]));
        let services = make_services(search.clone(), Arc::new(CountingFetcher::new("")));

        let ok = run_search(&args_of(json!({"query": "rust", "limit": 0})), &services)
            .await
            .unwrap();
        assert!(ok.contains("\"hits\":[]"));
        assert!(search.queries.lock().unwrap().is_empty());

        assert!(
            run_search(&args_of(json!({"query": "rust", "limit": -1})), &services)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn search_batch_deduplicates_across_queries_with_url_norm() {
        let search = Arc::new(RecordingSearch::new(vec![
            (
                "q1",
                vec![hit("One", "https://Example.COM/post/?utm_source=a#top")],
            ),
            (
                "q2",
                vec![
                    hit("Dup", "https://example.com/post"),
                    hit("Two", "https://example.com/other"),
                ],
            ),
        ]));
        let services = make_services(search, Arc::new(CountingFetcher::new("")));

        let out = run_search_batch(&args_of(json!({"queries": ["q1", "q2"]})), &services)
            .await
            .unwrap();
        assert!(out.contains("One"));
        assert!(!out.contains("Dup"));
        assert!(out.contains("Two"));
    }

    #[tokio::test]
    async fn search_batch_and_fetch_batch_reject_empty_or_non_string_entries() {
        let services = make_services(
            Arc::new(RecordingSearch::new(vec![])),
            Arc::new(CountingFetcher::new("")),
        );

        assert!(
            run_search_batch(&args_of(json!({"queries": ["rust", ""]})), &services)
                .await
                .is_err()
        );
        assert!(
            run_search_batch(&args_of(json!({"queries": ["rust", 42]})), &services)
                .await
                .is_err()
        );
        assert!(
            run_fetch_batch(
                &args_of(json!({"urls": ["https://example.com", "  "]})),
                &services,
                true,
            )
            .await
            .is_err()
        );
        assert!(
            run_fetch_batch(
                &args_of(json!({"urls": ["https://example.com", null]})),
                &services,
                true,
            )
            .await
            .is_err()
        );
    }

    #[allow(deprecated)]
    #[tokio::test]
    async fn fetch_css_selector_uses_page_cache_without_collision() {
        let fetcher = Arc::new(CountingFetcher::new("<article>hello</article>"));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher.clone());
        let cache = PageCache::new();

        let first = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "article",
                "offset": 0
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(first.contains("[article]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        let cached = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "article",
                "offset": 1
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(cached.contains("article]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        let other = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "nav",
                "offset": 1
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(other.contains("nav]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn fetch_batch_isolates_join_panic_without_aborting_survivors() {
        let fetcher = Arc::new(CountingFetcher::with_panic_url(
            "<p>ok</p>",
            "https://panic.example",
        ));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher);

        let out = run_fetch_batch(
            &args_of(json!({
                "urls": ["https://ok.example", "https://panic.example"]
            })),
            &services,
            true,
        )
        .await
        .unwrap();
        assert!(out.contains("https://ok.example"));
        assert!(out.contains("[error] fetch task panicked"));
        assert!(!out.contains("simulated worker panic"));
    }

    #[tokio::test]
    async fn extract_regex_enforces_outline_and_max_chars() {
        let fetcher = Arc::new(CountingFetcher::new(
            "<html><body><p>alpha-one</p><p>alpha-two</p><p>alpha-three</p></body></html>",
        ));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher);

        let out = run_extract(
            &args_of(json!({
                "url": "https://example.com",
                "regex": "alpha-[a-z]+",
                "outline": true,
                "max_chars": 20
            })),
            &services,
            true,
        )
        .await
        .unwrap();
        assert!(out.starts_with("Matches (3):"));
        assert!(out.chars().count() <= 20);
    }

    #[tokio::test]
    async fn map_max_urls_zero_short_circuits_and_negative_rejected() {
        let fetcher = Arc::new(CountingFetcher::new(""));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher.clone());

        let out = run_map(
            &args_of(json!({"url": "https://example.com", "max_urls": 0})),
            &services,
        )
        .await
        .unwrap();
        assert_eq!(out, "Seed: https://example.com\nURLs (0):");
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);

        assert!(
            run_map(
                &args_of(json!({"url": "https://example.com", "max_urls": -1})),
                &services,
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    async fn search_batch_limit_zero_short_circuits_and_negative_rejected() {
        let search = Arc::new(RecordingSearch::new(vec![]));
        let services = make_services(search.clone(), Arc::new(CountingFetcher::new("")));

        let ok = run_search_batch(
            &args_of(json!({"queries": ["rust", "tokio"], "limit": 0})),
            &services,
        )
        .await
        .unwrap();
        assert!(ok.contains("\"results\":[]"));
        assert!(search.queries.lock().unwrap().is_empty());

        assert!(
            run_search_batch(
                &args_of(json!({"queries": ["rust"], "limit": -1})),
                &services,
            )
            .await
            .is_err()
        );
    }

    #[tokio::test]
    async fn search_rejects_empty_and_bang_queries() {
        let search = Arc::new(RecordingSearch::new(vec![]));
        let services = make_services(search.clone(), Arc::new(CountingFetcher::new("")));

        assert!(
            run_search(&args_of(json!({"query": "   "})), &services)
                .await
                .is_err()
        );
        assert!(
            run_search(&args_of(json!({"query": "!!g rust"})), &services)
                .await
                .is_err()
        );
        assert!(
            run_search_batch(&args_of(json!({"queries": ["ok", "!!w rust"]})), &services)
                .await
                .is_err()
        );
        assert!(search.queries.lock().unwrap().is_empty());
    }

    #[allow(deprecated)]
    #[tokio::test]
    async fn fetch_rejects_negative_offset_and_skips_markdown_negotiation_with_css_selector() {
        let fetcher = Arc::new(CountingFetcher::new("<main>body</main>"));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher.clone());
        let cache = PageCache::new();

        assert!(
            run_fetch(
                &args_of(json!({"url": "https://example.com", "offset": -1})),
                &services,
                &cache,
                McpMode::Full,
                true,
                true,
            )
            .await
            .is_err()
        );
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 0);

        let null_offset = run_fetch(
            &args_of(json!({"url": "https://example.com", "offset": null})),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(null_offset.contains("[all]"));
        assert!(fetcher.last_negotiate_markdown.load(Ordering::SeqCst));

        let with_css = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "main",
                "offset": 0
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(with_css.contains("[main]"));
        assert!(!fetcher.last_negotiate_markdown.load(Ordering::SeqCst));
    }

    #[allow(deprecated)]
    #[tokio::test]
    async fn fetch_css_selector_does_not_collide_with_unfiltered_page_cache_entry() {
        let fetcher = Arc::new(CountingFetcher::new("<main>hello world</main>"));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher.clone());
        let cache = PageCache::new();

        let full = run_fetch(
            &args_of(json!({"url": "https://example.com", "offset": 0})),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(full.contains("[all]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        let filtered = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "main",
                "offset": 0
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(filtered.contains("[main]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);

        let cached_full = run_fetch(
            &args_of(json!({"url": "https://example.com", "offset": 1})),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(cached_full.contains("all]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);

        let cached_filtered = run_fetch(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "main",
                "offset": 1
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(cached_filtered.contains("main]"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn extract_skips_markdown_negotiation_with_css_selector() {
        let fetcher = Arc::new(CountingFetcher::new("<article>content</article>"));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher.clone());

        let out = run_extract(
            &args_of(json!({
                "url": "https://example.com",
                "css_selector": "article"
            })),
            &services,
            true,
        )
        .await
        .unwrap();
        assert!(out.contains("[article]"));
        assert!(!fetcher.last_negotiate_markdown.load(Ordering::SeqCst));
    }

    #[tokio::test]
    #[allow(deprecated)]
    async fn fetch_returns_snapshot_stale_on_mismatched_snapshot_hash() {
        let cache = PageCache::new();
        let fetcher = Arc::new(CountingFetcher::new("<p>hello world</p>"));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher);

        let first = run_fetch(
            &args_of(json!({"url": "https://example.com/snap"})),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .unwrap();
        assert!(first.contains("hello world"));

        let err = run_fetch(
            &args_of(json!({
                "url": "https://example.com/snap",
                "offset": 1,
                "snapshot_hash": "deadbeef00000000"
            })),
            &services,
            &cache,
            McpMode::Full,
            true,
            true,
        )
        .await
        .expect_err("mismatched snapshot_hash must return SNAPSHOT_STALE");
        assert!(
            err.contains("SNAPSHOT_STALE"),
            "expected SNAPSHOT_STALE, got: {err}"
        );
    }

    #[tokio::test]
    async fn extract_supports_tables_and_forms_presets_and_rejects_invalid() {
        let html = r#"<html><body>
            <table><thead><tr><th>Name</th><th>Price</th></tr></thead><tbody><tr><td>Widget</td><td>$9</td></tr></tbody></table>
            <form action="/search"><input name="q" type="text" placeholder="Search"></form>
        </body></html>"#;
        let fetcher = Arc::new(CountingFetcher::new(html));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher);

        let tables = run_extract(
            &args_of(json!({"url": "https://example.com", "preset": "tables"})),
            &services,
            true,
        )
        .await
        .expect("tables preset should succeed");
        let parsed_tables: Value = serde_json::from_str(&tables).expect("valid JSON");
        assert_eq!(parsed_tables["preset"], "tables");
        assert!(parsed_tables["data"].is_array());

        let forms = run_extract(
            &args_of(json!({"url": "https://example.com", "preset": "forms"})),
            &services,
            true,
        )
        .await
        .expect("forms preset should succeed");
        let parsed_forms: Value = serde_json::from_str(&forms).expect("valid JSON");
        assert_eq!(parsed_forms["preset"], "forms");
        assert!(parsed_forms["data"].is_array());

        let err = run_extract(
            &args_of(json!({"url": "https://example.com", "preset": "bogus"})),
            &services,
            true,
        )
        .await
        .expect_err("invalid preset should fail");
        assert!(err.contains("unsupported extract preset"), "got: {err}");
    }

    #[tokio::test]
    async fn extract_tables_preset_flattens_multirow_thead_with_colspan_matching_cli() {
        let html = r#"<html><body>
            <table>
                <thead>
                    <tr><th rowspan="2">Browser</th><th colspan="2">Latest release</th></tr>
                    <tr><th>Version</th><th>Date</th></tr>
                </thead>
                <tbody>
                    <tr><td>Firefox</td><td>135</td><td>2025-02-04</td></tr>
                </tbody>
            </table>
        </body></html>"#;
        let fetcher = Arc::new(CountingFetcher::new(html));
        let services = make_services(Arc::new(RecordingSearch::new(vec![])), fetcher);

        let raw = run_extract(
            &args_of(json!({"url": "https://example.com/browsers", "preset": "tables"})),
            &services,
            true,
        )
        .await
        .expect("tables preset should succeed");
        let parsed: Value = serde_json::from_str(&raw).expect("valid JSON");
        let expected = serde_json::to_value(bs_extract::tables::extract_tables(
            html,
            Some("https://example.com/browsers"),
        ))
        .expect("serialize cli tables");
        assert_eq!(parsed["data"], expected);

        let table = &parsed["data"][0];
        let headers: Vec<&str> = table["headers"]
            .as_array()
            .expect("headers array")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(headers.len(), 3, "got headers: {headers:?}");
        assert_eq!(headers[0], "Browser");
        assert!(
            headers[1].contains("Version"),
            "expected flattened Version header, got: {headers:?}"
        );
        assert!(
            headers[2].contains("Date"),
            "expected flattened Date header, got: {headers:?}"
        );
        let rows = table["rows"].as_array().expect("rows array");
        assert_eq!(
            rows.len(),
            1,
            "sub-header row must not leak into rows: {rows:?}"
        );
    }
}
