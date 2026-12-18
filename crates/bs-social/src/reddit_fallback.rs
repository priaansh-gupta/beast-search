#![forbid(unsafe_code)]
//! Fallback probes for Reddit search when `.json` endpoints return HTTP 403/401:
//! 1. `api.reddit.com` JSON endpoint (and optional OAuth bearer / cookie headers)
//! 2. Reddit `.rss` Atom feed
//! 3. Zero-auth `site:reddit.com` search dork via DuckDuckGo HTML

use bs_core::traits::{FetchRequest, Fetcher};
use bs_extract::Selector;
use serde_json::Value;
use url::Url;

use crate::reddit::{RedditPost, RedditSearchQuery, extract_listing_posts};
use crate::types::{AuthFallbackConfig, PlatformDiagnostic, SocialResult};
use crate::util::{
    api_get, encode_param, fetch_json, fetch_text, parse_feed_entries, public_html_get,
    truncate_chars,
};

/// Applies optional cookie and OAuth bearer credentials to a Reddit request.
pub fn apply_reddit_auth(
    req: &mut FetchRequest,
    auth: &AuthFallbackConfig,
    oauth_token: Option<&str>,
) {
    if !auth.cookies.is_empty() {
        req.cookies.extend(auth.cookies.clone());
    }
    if let Some(tok) = oauth_token.map(str::trim).filter(|s| !s.is_empty()) {
        req.headers
            .push(("Authorization".to_string(), format!("Bearer {tok}")));
    }
}

/// Builds the `api.reddit.com` search URL mirroring `www.reddit.com` parameters.
#[must_use]
pub fn build_api_search_url(query: &RedditSearchQuery, trimmed: &str, limit: usize) -> String {
    let host = if query
        .oauth_token
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
    {
        "https://oauth.reddit.com"
    } else {
        "https://api.reddit.com"
    };
    match clean_subreddit(query.subreddit.as_deref()) {
        Some(sub) => format!(
            "{host}/r/{}/search?q={}&restrict_sr=1&sort={}&t={}&limit={limit}&raw_json=1",
            encode_param(sub),
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
        None => format!(
            "{host}/search?q={}&sort={}&t={}&limit={limit}&raw_json=1",
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
    }
}

/// Builds the `.rss` search URL for Reddit Atom feed fallback.
#[must_use]
pub fn build_rss_search_url(query: &RedditSearchQuery, trimmed: &str, limit: usize) -> String {
    match clean_subreddit(query.subreddit.as_deref()) {
        Some(sub) => format!(
            "https://www.reddit.com/r/{}/search.rss?q={}&restrict_sr=1&sort={}&t={}&limit={limit}",
            encode_param(sub),
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
        None => format!(
            "https://www.reddit.com/search.rss?q={}&sort={}&t={}&limit={limit}",
            encode_param(trimmed),
            query.sort.as_str(),
            query.time.as_str()
        ),
    }
}

/// Runs the 3-step fallback sequence when primary `www.reddit.com/*.json` fails.
pub async fn search_reddit_fallback(
    fetcher: &dyn Fetcher,
    query: &RedditSearchQuery,
    trimmed: &str,
    limit: usize,
    primary_err: &str,
) -> SocialResult<(Vec<RedditPost>, Vec<PlatformDiagnostic>)> {
    let mut warnings = vec![PlatformDiagnostic::SourceError {
        platform: "reddit".to_string(),
        detail: format!("primary .json failed ({primary_err}); probing fallback endpoints"),
    }];

    // Step 1a: probe `api.reddit.com` (or `oauth.reddit.com` when OAuth token is provided).
    let api_url = build_api_search_url(query, trimmed, limit);
    let mut api_req = api_get(api_url);
    apply_reddit_auth(&mut api_req, &query.auth, query.oauth_token.as_deref());
    if let Ok(listing) = fetch_json::<Value>(fetcher, api_req, "reddit").await {
        let posts = extract_listing_posts(&listing);
        if !posts.is_empty() {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "reddit".to_string(),
                detail: "served via api.reddit.com fallback".to_string(),
            });
            return Ok((posts, warnings));
        }
    }

    // Step 1b: probe `.rss` Atom feed.
    let rss_url = build_rss_search_url(query, trimmed, limit);
    let mut rss_req = api_get(rss_url);
    apply_reddit_auth(&mut rss_req, &query.auth, query.oauth_token.as_deref());
    if let Ok(xml) = fetch_text(fetcher, rss_req, "reddit").await {
        let posts = posts_from_rss(&xml, limit);
        if !posts.is_empty() {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "reddit".to_string(),
                detail: "served via Reddit .rss Atom fallback".to_string(),
            });
            return Ok((posts, warnings));
        }
    }

    // Step 2: zero-auth `site:reddit.com` search dork.
    let dork_scope = match clean_subreddit(query.subreddit.as_deref()) {
        Some(sub) => format!("site:reddit.com/r/{sub} {trimmed}"),
        None => format!("site:reddit.com {trimmed}"),
    };
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork_scope)
    );
    if let Ok(resp) = fetcher.fetch(public_html_get(&dork_url)).await
        && resp.status < 400
    {
        let posts = posts_from_dork(&resp.body, &dork_url, resp.charset.as_deref(), limit);
        if !posts.is_empty() {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: "reddit".to_string(),
                detail: format!("served via search dork fallback ({dork_scope})"),
            });
            return Ok((posts, warnings));
        }
    }

    // Step 3: all fallbacks exhausted — return empty list with explicit auth hint.
    warnings.push(PlatformDiagnostic::AuthRequired {
        platform: "reddit".to_string(),
        hint: "Reddit blocked anonymous .json/.rss and dork returned no hits; supply session cookies or --oauth-token for full results".to_string(),
    });
    Ok((Vec::new(), warnings))
}

fn clean_subreddit(sub: Option<&str>) -> Option<&str> {
    sub.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("r/").unwrap_or(s))
}

fn posts_from_rss(xml: &str, limit: usize) -> Vec<RedditPost> {
    parse_feed_entries(xml, "reddit")
        .into_iter()
        .take(limit)
        .map(|e| {
            let subreddit = extract_subreddit_from_url(&e.url).unwrap_or_default();
            let id = extract_post_id_from_url(&e.url).unwrap_or_default();
            RedditPost {
                id,
                title: e.title,
                subreddit,
                author: e.author.unwrap_or_else(|| "unknown".to_string()),
                score: 0,
                upvote_ratio: None,
                num_comments: 0,
                permalink: e.url.clone(),
                url: e.url,
                selftext: truncate_chars(&e.summary, 800),
                created_utc: 0.0,
            }
        })
        .collect()
}

fn posts_from_dork(
    body: &[u8],
    base_url: &str,
    charset: Option<&str>,
    limit: usize,
) -> Vec<RedditPost> {
    let sel = Selector::parse_bytes(body, base_url, charset);
    let Ok(links) = sel.css("a.result__a") else {
        return Vec::new();
    };
    let snippets: Vec<String> = sel
        .css(".result__snippet")
        .map(|els| els.into_iter().map(|e| e.text()).collect())
        .unwrap_or_default();

    links
        .into_iter()
        .enumerate()
        .take(limit)
        .filter_map(|(idx, el)| {
            let raw_href = el.attr("href")?;
            let url = unwrap_ddg_redirect(raw_href);
            let title = el.text();
            if title.is_empty() || url.is_empty() {
                return None;
            }
            let snippet = snippets
                .get(idx)
                .map(|s| truncate_chars(s, 800))
                .unwrap_or_default();
            let subreddit = extract_subreddit_from_url(&url).unwrap_or_default();
            let id = extract_post_id_from_url(&url).unwrap_or_default();
            Some(RedditPost {
                id,
                title,
                subreddit,
                author: "unknown".to_string(),
                score: 0,
                upvote_ratio: None,
                num_comments: 0,
                permalink: url.clone(),
                url,
                selftext: snippet,
                created_utc: 0.0,
            })
        })
        .collect()
}

/// Unwraps DuckDuckGo `/l/?uddg=<encoded_url>` redirect links to their canonical target.
#[must_use]
pub fn unwrap_ddg_redirect(href: &str) -> String {
    let trimmed = href.trim();
    let full = if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else if trimmed.starts_with('/') {
        format!("https://duckduckgo.com{trimmed}")
    } else {
        trimmed.to_string()
    };
    if let Ok(parsed) = Url::parse(&full)
        && parsed
            .host_str()
            .is_some_and(|h| h.contains("duckduckgo.com"))
        && let Some((_, target)) = parsed.query_pairs().find(|(k, _)| k == "uddg")
    {
        return target.into_owned();
    }
    full
}

fn extract_subreddit_from_url(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let mut segs = parsed.path_segments()?;
    while let Some(seg) = segs.next() {
        if seg.eq_ignore_ascii_case("r") {
            return segs.next().filter(|s| !s.is_empty()).map(str::to_string);
        }
    }
    None
}

fn extract_post_id_from_url(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let mut segs = parsed.path_segments()?;
    while let Some(seg) = segs.next() {
        if seg.eq_ignore_ascii_case("comments") {
            return segs.next().filter(|s| !s.is_empty()).map(str::to_string);
        }
    }
    None
}
