#![forbid(unsafe_code)]
//! Execution handlers for `search`, `fetch`, `extract`, and `fetch_batch` MCP tools.

use bs_core::error::BeastError;
use bs_core::traits::{ExtractFormat, ExtractOptions, FetchRequest, FetchResponse};
use bs_extract::selector::{RegexSearchOptions, Selector};
use serde_json::{Map, Value};
use tokio::task::JoinSet;

use crate::cache::{PageCache, format_page_chunk};
use crate::tools::{
    DEFAULT_LIMIT, MAX_BATCH_URLS, MAX_LIMIT, McpServices, format_search_result, parse_format,
    parse_number,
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
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let res = services
        .search
        .search(query, limit)
        .await
        .map_err(|e| e.to_string())?;
    Ok(format_search_result(&res, limit))
}

pub(crate) async fn run_fetch(
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    extended_params: bool,
    no_fallbacks: bool,
) -> Result<String, String> {
    let address = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let offset = parse_number(args.get("offset"), 0);

    let custom_format = extended_params
        .then(|| args.get("format").and_then(Value::as_str))
        .flatten();
    let custom_css = extended_params
        .then(|| args.get("css_selector").and_then(Value::as_str))
        .flatten();

    if custom_format.is_none() && custom_css.is_none() {
        if offset > 0 {
            if let Some(hit) = cache.get(address) {
                return Ok(format_page_chunk(&hit.url, &hit.title, &hit.text, offset));
            }
        }
        let (url, title, text) = fetch_and_extract(
            address,
            services,
            ExtractFormat::Markdown,
            None,
            true,
            no_fallbacks,
        )
        .await?;
        cache.insert(address.to_string(), title.clone(), text.clone());
        return Ok(format_page_chunk(&url, &title, &text, offset));
    }

    let format = parse_format(custom_format.unwrap_or("markdown"))?;
    let (url, title, text) = fetch_and_extract(
        address,
        services,
        format,
        custom_css.map(str::to_string),
        true,
        no_fallbacks,
    )
    .await?;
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

    if let Some(pattern) = regex {
        let resp = fetch_raw(address, services, no_fallbacks).await?;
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

    let (url, title, text) = fetch_and_extract(
        address,
        services,
        format,
        css_selector,
        main_content_only,
        no_fallbacks,
    )
    .await?;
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
            let res = fetch_and_extract(
                &url,
                &svc,
                ExtractFormat::Markdown,
                None,
                true,
                no_fallbacks,
            )
            .await;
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

async fn fetch_raw(
    url: &str,
    services: &McpServices,
    no_fallbacks: bool,
) -> Result<FetchResponse, String> {
    let mut req = FetchRequest::get(url);
    req.allow_fallbacks = !no_fallbacks;
    req.solve_challenges = services.challenge_solver.is_some();

    match services.fetcher.fetch(req).await {
        Ok(resp) => Ok(resp),
        Err(err) => {
            if let Some(cdp) = &services.cdp_bridge {
                if let Ok(html) = cdp.fetch_html(url).await {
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
            }
            Err(err.to_string())
        }
    }
}

async fn fetch_and_extract(
    url: &str,
    services: &McpServices,
    format: ExtractFormat,
    css_selector: Option<String>,
    main_content_only: bool,
    no_fallbacks: bool,
) -> Result<(String, String, String), String> {
    let resp = fetch_raw(url, services, no_fallbacks).await?;
    if format == ExtractFormat::Markdown && css_selector.is_none() && main_content_only {
        if let Some(text) = resp.text {
            return Ok((resp.url, resp.title.unwrap_or_default(), text));
        }
    }

    let is_html = matches!(
        resp.content_type.as_str(),
        "text/html" | "application/xhtml+xml" | ""
    );
    if is_html && !resp.body.is_empty() {
        let opts = ExtractOptions {
            base_url: resp.url.clone(),
            charset: resp.charset.clone(),
            format,
            css_selector,
            main_content_only,
        };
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
