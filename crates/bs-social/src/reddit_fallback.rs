#![forbid(unsafe_code)]
//! Zero-key and authenticated fallback probes for Reddit search and thread fetching:
//! 1. Optional user OAuth (`--oauth-token` / `BS_REDDIT_OAUTH`) or cookie -> live Reddit JSON API
//! 2. Zero-key global keyword search -> PullPush (`api.pullpush.io`)
//! 3. Zero-key subreddit / author / thread comments -> Arctic Shift (`arctic-shift.photon-reddit.com`)
//! 4. Final fallback -> domain-validated `site:reddit.com` dork via DuckDuckGo HTML

use std::collections::HashMap;
use std::time::Duration;

use bs_core::traits::{FetchRequest, Fetcher};
use bs_extract::Selector;
use serde_json::Value;
use url::Url;

use crate::reddit::{RedditComment, RedditPost, RedditSearchQuery, parse_post_data};
use crate::session::SocialSessionConfig;
use crate::types::{AuthFallbackConfig, PlatformDiagnostic, SocialResult};
use crate::util::{
    api_get, encode_param, fetch_json, public_html_get, truncate_chars, url_matches_domain,
};

const PULLPUSH_BASE: &str = "https://api.pullpush.io/reddit/search/submission/";
const PULLPUSH_COMMENTS_BASE: &str = "https://api.pullpush.io/reddit/search/comment/";
const ARCTIC_POSTS_BASE: &str = "https://arctic-shift.photon-reddit.com/api/posts/search";
const ARCTIC_COMMENTS_BASE: &str = "https://arctic-shift.photon-reddit.com/api/comments/search";
const LEG_TIMEOUT_MS: u64 = 2_800;
const PULLPUSH_FALLBACK_TIMEOUT_MS: u64 = 6_500;
const DORK_TIMEOUT_MS: u64 = 2_200;
const PULLPUSH_HEDGE_GRACE: Duration = Duration::from_millis(800);

/// Maximum concurrent requests per Reddit/archive host, matching `bs_core::MAX_CONCURRENT_PER_HOST`.
pub const REDDIT_MAX_CONCURRENT_PER_HOST: usize = bs_core::MAX_CONCURRENT_PER_HOST;

/// Maximum permitted comment-tree nesting depth for Reddit threads.
pub const MAX_REDDIT_DEPTH: usize = 10;

/// Maximum permitted comments extracted from a Reddit thread.
pub const MAX_REDDIT_COMMENTS: usize = 500;

/// Clamps `(max_depth, max_comments)` to safe bounded ranges.
#[must_use]
pub fn clamp_thread_limits(max_depth: usize, max_comments: usize) -> (usize, usize) {
    (
        max_depth.min(MAX_REDDIT_DEPTH),
        max_comments.clamp(1, MAX_REDDIT_COMMENTS),
    )
}

pub(crate) fn timed_api_get(url: impl Into<String>) -> FetchRequest {
    let mut req = api_get(url);
    req.timeout_ms = LEG_TIMEOUT_MS;
    req
}

fn pullpush_api_get(url: impl Into<String>) -> FetchRequest {
    let mut req = api_get(url);
    req.timeout_ms = PULLPUSH_FALLBACK_TIMEOUT_MS;
    req
}

fn timed_dork_get(url: impl Into<String>) -> FetchRequest {
    let mut req = public_html_get(url);
    req.timeout_ms = DORK_TIMEOUT_MS;
    req
}

enum DorkOutcome {
    Hits(Vec<RedditPost>),
    Blocked(String),
    Empty,
}

/// Detects DuckDuckGo HTML bot-wall, captcha, or anti-bot challenge pages.
#[must_use]
pub(crate) fn is_ddg_bot_wall(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("anomaly-modal")
        || lower.contains("anomaly.js")
        || lower.contains("cc=botnet")
        || lower.contains("bots use duckduckgo")
        || lower.contains("unusual traffic")
        || lower.contains("challenge-form")
        || lower.contains("ddg-captcha")
        || (lower.contains("captcha") && lower.contains("duckduckgo"))
}

async fn fetch_archive_posts_leg_with_timeout(
    fetcher: &dyn Fetcher,
    url: String,
    timeout_ms: u64,
) -> Vec<RedditPost> {
    let mut req = api_get(url);
    req.timeout_ms = timeout_ms;
    let Ok(Ok(val)) = tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        fetch_json::<Value>(fetcher, req, "reddit"),
    )
    .await
    else {
        return Vec::new();
    };
    extract_archive_posts(&val)
}

async fn fetch_archive_posts_leg(fetcher: &dyn Fetcher, url: String) -> Vec<RedditPost> {
    fetch_archive_posts_leg_with_timeout(fetcher, url, LEG_TIMEOUT_MS).await
}

async fn fetch_ddg_lite_posts(
    fetcher: &dyn Fetcher,
    dork_scope: &str,
    limit: usize,
) -> DorkOutcome {
    const LITE_URL: &str = "https://lite.duckduckgo.com/lite/";
    let mut req = FetchRequest::get(LITE_URL);
    req.method = bs_core::traits::HttpMethod::Post;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.impersonate = bs_core::traits::ImpersonateProfile::Chrome;
    req.stealthy_headers = true;
    req.timeout_ms = DORK_TIMEOUT_MS;
    req.content_type = Some("application/x-www-form-urlencoded".to_string());
    req.body = Some(format!("q={}", encode_param(dork_scope)).into_bytes());
    let Ok(result) =
        tokio::time::timeout(Duration::from_millis(DORK_TIMEOUT_MS), fetcher.fetch(req)).await
    else {
        return DorkOutcome::Empty;
    };
    let resp = match result {
        Ok(resp) => resp,
        Err(
            bs_core::BeastError::HttpStatus(status @ (401 | 403 | 429))
            | bs_core::BeastError::Blocked {
                status: Some(status @ (401 | 403 | 429)),
                ..
            },
        ) => {
            return DorkOutcome::Blocked(format!("HTTP {status} (lite)"));
        }
        Err(_) => return DorkOutcome::Empty,
    };
    if matches!(resp.status, 202 | 401 | 403 | 429) {
        return DorkOutcome::Blocked(format!("HTTP {} (lite)", resp.status));
    }
    if resp.status >= 400 {
        return DorkOutcome::Empty;
    }
    let body_text = String::from_utf8_lossy(&resp.body);
    if is_ddg_bot_wall(&body_text) {
        return DorkOutcome::Blocked("bot-wall/captcha (lite)".to_string());
    }
    let sel = Selector::parse_bytes(&resp.body, LITE_URL, resp.charset.as_deref());
    let Ok(links) = sel.css("a.result-link") else {
        return DorkOutcome::Empty;
    };
    let snippets: Vec<String> = sel
        .css("td.result-snippet, .result-snippet")
        .map(|els| els.into_iter().map(|e| e.text()).collect())
        .unwrap_or_default();
    let mut posts = Vec::new();
    for (idx, el) in links.into_iter().enumerate() {
        let Some(raw_href) = el.attr("href") else {
            continue;
        };
        let href = unwrap_ddg_redirect(raw_href);
        if !url_matches_domain(&href, &["reddit.com"]) {
            continue;
        }
        let title = el.text();
        if title.is_empty() || href.is_empty() {
            continue;
        }
        let selftext = snippets
            .get(idx)
            .map(|s| truncate_chars(s, 300))
            .unwrap_or_default();
        let subreddit = extract_subreddit_from_url(&href).unwrap_or_default();
        let id = extract_post_id_from_url(&href).unwrap_or_default();
        posts.push(RedditPost {
            id,
            title,
            subreddit,
            author: "unknown".to_string(),
            score: 0,
            upvote_ratio: None,
            num_comments: 0,
            permalink: href.clone(),
            url: href,
            selftext,
            created_utc: 0.0,
        });
        if posts.len() >= limit {
            break;
        }
    }
    if posts.is_empty() {
        DorkOutcome::Empty
    } else {
        DorkOutcome::Hits(posts)
    }
}

async fn fetch_dork_posts_leg(
    fetcher: &dyn Fetcher,
    dork_url: &str,
    dork_scope: &str,
    limit: usize,
) -> DorkOutcome {
    let Ok(result) = tokio::time::timeout(
        Duration::from_millis(DORK_TIMEOUT_MS),
        fetcher.fetch(timed_dork_get(dork_url)),
    )
    .await
    else {
        return DorkOutcome::Empty;
    };
    let resp = match result {
        Ok(resp) => resp,
        Err(
            bs_core::BeastError::HttpStatus(status @ (401 | 403 | 429))
            | bs_core::BeastError::Blocked {
                status: Some(status @ (401 | 403 | 429)),
                ..
            },
        ) => {
            if matches!(status, 403) {
                return match fetch_ddg_lite_posts(fetcher, dork_scope, limit).await {
                    DorkOutcome::Empty => DorkOutcome::Blocked(format!("HTTP {status}")),
                    other => other,
                };
            }
            return DorkOutcome::Blocked(format!("HTTP {status}"));
        }
        Err(_) => return DorkOutcome::Empty,
    };
    if matches!(resp.status, 202 | 403) {
        return match fetch_ddg_lite_posts(fetcher, dork_scope, limit).await {
            DorkOutcome::Empty => DorkOutcome::Blocked(format!("HTTP {}", resp.status)),
            other => other,
        };
    }
    if matches!(resp.status, 401 | 429) {
        return DorkOutcome::Blocked(format!("HTTP {}", resp.status));
    }
    if resp.status >= 400 {
        return DorkOutcome::Empty;
    }
    let body_text = String::from_utf8_lossy(&resp.body);
    if is_ddg_bot_wall(&body_text) {
        return match fetch_ddg_lite_posts(fetcher, dork_scope, limit).await {
            DorkOutcome::Empty => DorkOutcome::Blocked("bot-wall/captcha".to_string()),
            other => other,
        };
    }
    let posts = posts_from_dork(&resp.body, dork_url, resp.charset.as_deref(), limit);
    if posts.is_empty() {
        DorkOutcome::Empty
    } else {
        DorkOutcome::Hits(posts)
    }
}

/// Applies explicit auth and env-loaded [`SocialSessionConfig`] credentials to a Reddit request.
pub fn apply_reddit_session(
    req: &mut FetchRequest,
    auth: &AuthFallbackConfig,
    oauth_token: Option<&str>,
    session: &SocialSessionConfig,
) {
    session.apply_to_request(req, "reddit", &auth.cookies);
    if let Some(tok) = oauth_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| session.reddit_oauth_token())
    {
        req.headers
            .push(("Authorization".to_string(), format!("Bearer {tok}")));
    }
}

/// Builds the PullPush submission search URL for zero-key global keyword search.
#[must_use]
pub fn build_pullpush_url(query: &RedditSearchQuery, trimmed: &str, limit: usize) -> String {
    let mut url = format!("{PULLPUSH_BASE}?q={}&size={limit}", encode_param(trimmed));
    if let Some(sub) = clean_subreddit(query.subreddit.as_deref()) {
        url.push_str("&subreddit=");
        url.push_str(&encode_param(sub));
    }
    url
}

/// Builds the Arctic Shift post search URL when `subreddit` or `author` is provided.
///
/// Note: Arctic Shift requires `subreddit` or `author` when `query=` is passed.
#[must_use]
pub fn build_arctic_posts_url(
    subreddit: Option<&str>,
    author: Option<&str>,
    keyword: Option<&str>,
    limit: usize,
) -> Option<String> {
    let sub = clean_subreddit(subreddit);
    let auth = author.map(str::trim).filter(|s| !s.is_empty());
    if sub.is_none() && auth.is_none() {
        return None;
    }
    let mut params = Vec::new();
    if let Some(s) = sub {
        params.push(format!("subreddit={}", encode_param(s)));
    }
    if let Some(a) = auth {
        params.push(format!("author={}", encode_param(a)));
    }
    if let Some(q) = keyword.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(format!("query={}", encode_param(q)));
    }
    params.push(format!("limit={limit}"));
    Some(format!("{ARCTIC_POSTS_BASE}?{}", params.join("&")))
}

/// Builds the Arctic Shift comments search URL for a submission `link_id`.
#[must_use]
pub fn build_arctic_comments_url(link_id: &str, limit: usize) -> String {
    let clean_id = link_id.strip_prefix("t3_").unwrap_or(link_id);
    format!(
        "{ARCTIC_COMMENTS_BASE}?link_id={}&limit={limit}",
        encode_param(clean_id)
    )
}

/// Builds the Arctic Shift comments search URL for a user's comment history.
#[must_use]
pub fn build_arctic_user_comments_url(username: &str, limit: usize) -> String {
    let clean = username
        .trim()
        .strip_prefix("u/")
        .unwrap_or(username.trim());
    format!(
        "{ARCTIC_COMMENTS_BASE}?author={}&limit={limit}",
        encode_param(clean)
    )
}

/// Fetches a Reddit user's recent submissions via Arctic Shift, falling back to PullPush.
pub async fn fetch_user_posts_archive(
    fetcher: &dyn Fetcher,
    username: &str,
    limit: usize,
) -> SocialResult<Vec<RedditPost>> {
    let clean = username
        .trim()
        .strip_prefix("u/")
        .unwrap_or(username.trim());
    let Some(url) = build_arctic_posts_url(None, Some(clean), None, limit) else {
        return Ok(Vec::new());
    };
    let primary_err = match tokio::time::timeout(
        Duration::from_millis(LEG_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, timed_api_get(url), "reddit"),
    )
    .await
    {
        Ok(Ok(val)) => {
            let posts = extract_archive_posts(&val);
            if !posts.is_empty() {
                return Ok(posts);
            }
            None
        }
        Ok(Err(err)) => Some(err),
        Err(_) => None,
    };

    let pp_url = format!(
        "{PULLPUSH_BASE}?author={}&size={limit}",
        encode_param(clean)
    );
    match tokio::time::timeout(
        Duration::from_millis(PULLPUSH_FALLBACK_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, pullpush_api_get(pp_url), "reddit"),
    )
    .await
    {
        Ok(Ok(val)) => Ok(extract_archive_posts(&val)),
        Ok(Err(pp_err)) => Err(primary_err.unwrap_or(pp_err)),
        Err(_) => {
            if let Some(err) = primary_err {
                Err(crate::types::SocialError::Fetch(bs_core::BeastError::HttpStatus(504)))
                    .map_err(|_| {
                        crate::types::SocialError::Parse {
                            source_name: "reddit".to_string(),
                            detail: format!(
                                "Arctic Shift failed ({err}) and PullPush fallback timed out after {PULLPUSH_FALLBACK_TIMEOUT_MS}ms"
                            ),
                        }
                    })
            } else {
                Ok(Vec::new())
            }
        }
    }
}

/// Fetches a Reddit user's recent comments via Arctic Shift, falling back to PullPush.
pub async fn fetch_user_comments_archive(
    fetcher: &dyn Fetcher,
    username: &str,
    limit: usize,
) -> SocialResult<Vec<RedditComment>> {
    let clean = username
        .trim()
        .strip_prefix("u/")
        .unwrap_or(username.trim());
    let url = build_arctic_user_comments_url(clean, limit);
    let primary_err = match tokio::time::timeout(
        Duration::from_millis(LEG_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, timed_api_get(url), "reddit"),
    )
    .await
    {
        Ok(Ok(val)) => {
            let comments = extract_archive_comments(&val, limit);
            if !comments.is_empty() {
                return Ok(comments);
            }
            None
        }
        Ok(Err(err)) => Some(err),
        Err(_) => None,
    };

    let pp_url = format!(
        "{PULLPUSH_COMMENTS_BASE}?author={}&size={limit}",
        encode_param(clean)
    );
    match tokio::time::timeout(
        Duration::from_millis(PULLPUSH_FALLBACK_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, pullpush_api_get(pp_url), "reddit"),
    )
    .await
    {
        Ok(Ok(val)) => Ok(extract_archive_comments(&val, limit)),
        Ok(Err(pp_err)) => Err(primary_err.unwrap_or(pp_err)),
        Err(_) => {
            if let Some(err) = primary_err {
                Err(crate::types::SocialError::Parse {
                    source_name: "reddit".to_string(),
                    detail: format!(
                        "Arctic Shift failed ({err}) and PullPush fallback timed out after {PULLPUSH_FALLBACK_TIMEOUT_MS}ms"
                    ),
                })
            } else {
                Ok(Vec::new())
            }
        }
    }
}

fn extract_archive_comments(val: &Value, limit: usize) -> Vec<RedditComment> {
    let Some(rows) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|d| {
            let body = d.get("body").and_then(Value::as_str)?;
            Some(RedditComment {
                id: d
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                author: d
                    .get("author")
                    .and_then(Value::as_str)
                    .unwrap_or("[deleted]")
                    .to_string(),
                body: truncate_chars(body, 1200),
                score: d.get("score").and_then(Value::as_i64).unwrap_or(0),
                depth: 0,
                created_utc: d.get("created_utc").and_then(Value::as_f64).unwrap_or(0.0),
                replies: Vec::new(),
            })
        })
        .take(limit)
        .collect()
}

/// Parses an optional `author:<name>` or `u/<name>` filter from a query string.
#[must_use]
pub fn extract_author_filter(query: &str) -> (Option<String>, String) {
    let mut author: Option<String> = None;
    let mut rest = Vec::new();
    for token in query.split_whitespace() {
        if author.is_none()
            && let Some(raw) = token
                .strip_prefix("author:")
                .or_else(|| token.strip_prefix("u/"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            author = Some(raw.to_string());
        } else {
            rest.push(token);
        }
    }
    (author, rest.join(" "))
}

/// Runs the zero-key search chain:
/// - Scoped (`subreddit` or `author`) -> Arctic Shift -> PullPush -> domain-validated dork
/// - Global keyword -> PullPush -> domain-validated dork
pub async fn search_reddit_zero_key(
    fetcher: &dyn Fetcher,
    query: &RedditSearchQuery,
    trimmed: &str,
    limit: usize,
    initial_warning: Option<PlatformDiagnostic>,
) -> SocialResult<(Vec<RedditPost>, Vec<PlatformDiagnostic>)> {
    let mut warnings = Vec::new();
    if let Some(w) = initial_warning {
        warnings.push(w);
    }
    if limit == 0 {
        return Ok((Vec::new(), warnings));
    }

    let (author, remaining_q) = extract_author_filter(trimmed);
    let sub = clean_subreddit(query.subreddit.as_deref());
    let has_scope = sub.is_some() || author.is_some();

    if has_scope {
        let keyword = (!remaining_q.is_empty()).then_some(remaining_q.as_str());
        if let Some(arctic_url) = build_arctic_posts_url(sub, author.as_deref(), keyword, limit) {
            let posts = fetch_archive_posts_leg(fetcher, arctic_url).await;
            if !posts.is_empty() {
                warnings.push(PlatformDiagnostic::FallbackUsed {
                    platform: "reddit".to_string(),
                    detail: "served via Arctic Shift zero-key index".to_string(),
                });
                return Ok((posts, warnings));
            }
        }
    }

    // Zero-key global keyword search with hedged DDG HTML fallback after PullPush grace period.
    let pullpush_url = build_pullpush_url(query, trimmed, limit);
    let dork_scope = match sub {
        Some(s) => format!("site:reddit.com/r/{s} {trimmed}"),
        None => format!("site:reddit.com {trimmed}"),
    };
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork_scope)
    );

    let pullpush_fut =
        fetch_archive_posts_leg_with_timeout(fetcher, pullpush_url, PULLPUSH_FALLBACK_TIMEOUT_MS);
    tokio::pin!(pullpush_fut);

    let hedged_to_dork = tokio::select! {
        posts = &mut pullpush_fut => {
            if !posts.is_empty() {
                warnings.push(PlatformDiagnostic::FallbackUsed {
                    platform: "reddit".to_string(),
                    detail: "served via PullPush zero-key index".to_string(),
                });
                return Ok((posts, warnings));
            }
            false
        }
        () = tokio::time::sleep(PULLPUSH_HEDGE_GRACE) => true,
    };

    let mut dork_blocked_reason: Option<String> = None;

    if hedged_to_dork {
        let dork_fut = fetch_dork_posts_leg(fetcher, &dork_url, &dork_scope, limit);
        tokio::pin!(dork_fut);
        tokio::select! {
            posts = &mut pullpush_fut => {
                if !posts.is_empty() {
                    warnings.push(PlatformDiagnostic::FallbackUsed {
                        platform: "reddit".to_string(),
                        detail: "served via PullPush zero-key index".to_string(),
                    });
                    return Ok((posts, warnings));
                }
                match dork_fut.await {
                    DorkOutcome::Hits(dork_posts) => {
                        warnings.push(PlatformDiagnostic::FallbackUsed {
                            platform: "reddit".to_string(),
                            detail: format!("served via search dork fallback ({dork_scope})"),
                        });
                        return Ok((dork_posts, warnings));
                    }
                    DorkOutcome::Blocked(reason) => {
                        dork_blocked_reason = Some(reason);
                    }
                    DorkOutcome::Empty => {}
                }
            }
            dork_outcome = &mut dork_fut => {
                match dork_outcome {
                    DorkOutcome::Hits(dork_posts) => {
                        warnings.push(PlatformDiagnostic::FallbackUsed {
                            platform: "reddit".to_string(),
                            detail: format!("served via hedged search dork fallback ({dork_scope})"),
                        });
                        return Ok((dork_posts, warnings));
                    }
                    DorkOutcome::Blocked(reason) => {
                        dork_blocked_reason = Some(reason);
                    }
                    DorkOutcome::Empty => {}
                }
                let posts = pullpush_fut.await;
                if !posts.is_empty() {
                    warnings.push(PlatformDiagnostic::FallbackUsed {
                        platform: "reddit".to_string(),
                        detail: "served via PullPush zero-key index".to_string(),
                    });
                    return Ok((posts, warnings));
                }
            }
        }
    } else {
        match fetch_dork_posts_leg(fetcher, &dork_url, &dork_scope, limit).await {
            DorkOutcome::Hits(dork_posts) => {
                warnings.push(PlatformDiagnostic::FallbackUsed {
                    platform: "reddit".to_string(),
                    detail: format!("served via search dork fallback ({dork_scope})"),
                });
                return Ok((dork_posts, warnings));
            }
            DorkOutcome::Blocked(reason) => {
                dork_blocked_reason = Some(reason);
            }
            DorkOutcome::Empty => {}
        }
    }

    if let Some(reason) = dork_blocked_reason {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "reddit".to_string(),
            detail: format!(
                "zero-key archives returned no hits and DuckDuckGo search fallback was blocked ({reason}); retry later or use --oauth-token / BS_REDDIT_OAUTH for live Reddit API"
            ),
        });
    } else {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "reddit".to_string(),
            detail: "all zero-key Reddit fallback legs (archives and search dork) failed or returned no hits".to_string(),
        });
    }
    Ok((Vec::new(), warnings))
}

/// Fetches a Reddit post and its comment tree from Arctic Shift (with PullPush post and comment fallback).
pub async fn fetch_thread_archive(
    fetcher: &dyn Fetcher,
    link_id: &str,
    max_depth: usize,
    max_comments: usize,
) -> Option<(RedditPost, Vec<RedditComment>)> {
    let clean_id = link_id.strip_prefix("t3_").unwrap_or(link_id);
    if clean_id.is_empty() {
        return None;
    }
    let post_url = format!("{ARCTIC_POSTS_BASE}?ids={}", encode_param(clean_id));
    let post = match tokio::time::timeout(
        Duration::from_millis(LEG_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, timed_api_get(post_url), "reddit"),
    )
    .await
    {
        Ok(Ok(v)) => extract_archive_posts(&v).into_iter().next(),
        _ => None,
    };

    let post = match post {
        Some(p) => p,
        None => {
            let pp_url = format!("{PULLPUSH_BASE}?ids={}", encode_param(clean_id));
            let v = tokio::time::timeout(
                Duration::from_millis(PULLPUSH_FALLBACK_TIMEOUT_MS),
                fetch_json::<Value>(fetcher, pullpush_api_get(pp_url), "reddit"),
            )
            .await
            .ok()?
            .ok()?;
            extract_archive_posts(&v).into_iter().next()?
        }
    };

    let (clamped_depth, comment_limit) = clamp_thread_limits(max_depth, max_comments);
    let comments_url = build_arctic_comments_url(clean_id, comment_limit);
    let comments_opt: Option<Vec<RedditComment>> = match tokio::time::timeout(
        Duration::from_millis(LEG_TIMEOUT_MS),
        fetch_json::<Value>(fetcher, timed_api_get(comments_url), "reddit"),
    )
    .await
    {
        Ok(Ok(v)) => parse_archive_comments_option(&v, clean_id, clamped_depth, comment_limit),
        _ => None,
    };

    let comments = match comments_opt {
        Some(c) if !c.is_empty() || post.num_comments == 0 => c,
        Some(_) | None => {
            let pp_comments_url = format!(
                "{PULLPUSH_COMMENTS_BASE}?link_id={}&size={comment_limit}",
                encode_param(clean_id)
            );
            match tokio::time::timeout(
                Duration::from_millis(PULLPUSH_FALLBACK_TIMEOUT_MS),
                fetch_json::<Value>(fetcher, pullpush_api_get(pp_comments_url), "reddit"),
            )
            .await
            {
                Ok(Ok(v)) => {
                    parse_archive_comments_option(&v, clean_id, clamped_depth, comment_limit)
                        .unwrap_or_default()
                }
                _ => Vec::new(),
            }
        }
    };

    Some((post, comments))
}

/// Extracts posts from a PullPush or Arctic Shift `{"data": [...]}` response,
/// normalizing relative URLs and deduplicating crossposts by **both** post ID
/// and canonical normalized URL.
#[must_use]
pub fn extract_archive_posts(val: &Value) -> Vec<RedditPost> {
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen_ids = std::collections::HashSet::new();
    let mut seen_urls = std::collections::HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let Some(post) = parse_post_data(item) else {
            continue;
        };
        let norm_id = (!post.id.is_empty()).then(|| post.id.to_ascii_lowercase());
        let raw_target = if !post.url.is_empty() {
            post.url.as_str()
        } else {
            post.permalink.as_str()
        };
        let norm_url = (!raw_target.is_empty()).then(|| {
            crate::util::canonicalize_url(raw_target)
                .unwrap_or_else(|| raw_target.trim().to_ascii_lowercase())
        });

        let id_dup = norm_id.as_ref().is_some_and(|id| seen_ids.contains(id));
        let url_dup = norm_url.as_ref().is_some_and(|u| seen_urls.contains(u));
        if id_dup || url_dup {
            continue;
        }
        if let Some(id) = norm_id {
            seen_ids.insert(id);
        }
        if let Some(url) = norm_url {
            seen_urls.insert(url);
        }
        out.push(post);
    }
    out
}

/// Reconstructs a nested [`RedditComment`] tree from a flat Arctic Shift / PullPush
/// `{"data": [...]}` list, explicitly distinguishing an empty array `[]` (`Some(vec![])`)
/// from a missing or non-array `"data"` field (`None`).
#[must_use]
pub fn parse_archive_comments_option(
    val: &Value,
    link_id: &str,
    max_depth: usize,
    max_comments: usize,
) -> Option<Vec<RedditComment>> {
    let rows = val.get("data").and_then(Value::as_array)?;
    let (clamped_depth, clamped_comments) = clamp_thread_limits(max_depth, max_comments);
    let clean_id = link_id.strip_prefix("t3_").unwrap_or(link_id);
    let root_parent = format!("t3_{clean_id}");
    let mut children_map: HashMap<String, Vec<&Value>> = HashMap::new();
    for row in rows {
        if row.get("body").and_then(Value::as_str).is_none() {
            continue;
        }
        let raw_parent = row
            .get("parent_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let parent = match raw_parent {
            Some(p) if p == clean_id => root_parent.clone(),
            Some(p) => p.to_string(),
            None => root_parent.clone(),
        };
        children_map.entry(parent).or_default().push(row);
    }

    let mut remaining = clamped_comments;
    Some(collect_children(
        &root_parent,
        &children_map,
        0,
        clamped_depth,
        &mut remaining,
    ))
}

/// Reconstructs a nested [`RedditComment`] tree from a flat Arctic Shift `{"data": [...]}` list.
#[must_use]
pub fn build_comment_tree(
    val: &Value,
    link_id: &str,
    max_depth: usize,
    max_comments: usize,
) -> Vec<RedditComment> {
    parse_archive_comments_option(val, link_id, max_depth, max_comments).unwrap_or_default()
}

fn collect_children(
    parent_key: &str,
    children_map: &HashMap<String, Vec<&Value>>,
    depth: usize,
    max_depth: usize,
    remaining: &mut usize,
) -> Vec<RedditComment> {
    if depth > max_depth || *remaining == 0 {
        return Vec::new();
    }
    let Some(rows) = children_map.get(parent_key) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for d in rows {
        if *remaining == 0 {
            break;
        }
        let Some(body) = d.get("body").and_then(Value::as_str) else {
            continue;
        };
        let id = d
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        *remaining -= 1;
        let next_parent = format!("t1_{id}");
        let replies = if id.is_empty() {
            Vec::new()
        } else {
            collect_children(&next_parent, children_map, depth + 1, max_depth, remaining)
        };
        out.push(RedditComment {
            id,
            author: d
                .get("author")
                .and_then(Value::as_str)
                .unwrap_or("[deleted]")
                .to_string(),
            body: truncate_chars(body, 1200),
            score: d.get("score").and_then(Value::as_i64).unwrap_or(0),
            depth,
            created_utc: d.get("created_utc").and_then(Value::as_f64).unwrap_or(0.0),
            replies,
        });
    }
    out
}

fn clean_subreddit(sub: Option<&str>) -> Option<&str> {
    sub.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("r/").unwrap_or(s))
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
        .filter_map(|(idx, el)| {
            let raw_href = el.attr("href")?;
            let url = unwrap_ddg_redirect(raw_href);
            // Strictly drop any hit outside reddit.com.
            if !url_matches_domain(&url, &["reddit.com"]) {
                return None;
            }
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
        .take(limit)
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

/// Extracts a Reddit post base36 ID from a URL, permalink, or bare ID string.
#[must_use]
pub fn extract_post_id_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(parsed) = Url::parse(trimmed) {
        let mut segs = parsed.path_segments()?;
        while let Some(seg) = segs.next() {
            if seg.eq_ignore_ascii_case("comments") {
                return segs.next().filter(|s| !s.is_empty()).map(str::to_string);
            }
        }
        return None;
    }
    if trimmed.starts_with('/') {
        let mut segs = trimmed.split('/').filter(|s| !s.is_empty());
        while let Some(seg) = segs.next() {
            if seg.eq_ignore_ascii_case("comments") {
                return segs.next().filter(|s| !s.is_empty()).map(str::to_string);
            }
        }
        return None;
    }
    let clean = trimmed.strip_prefix("t3_").unwrap_or(trimmed);
    clean
        .chars()
        .all(|c| c.is_ascii_alphanumeric())
        .then(|| clean.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn ddg_bot_wall_is_not_mislabeled_as_auth_required() {
        let bot_wall_html = r#"<html><body><div class="anomaly-modal">Unusual traffic from your IP. Bots use DuckDuckGo too.</div></body></html>"#;
        let mock = MockFetcher::new()
            .with_json("api.pullpush.io", r#"{"data":[]}"#)
            .with_html("html.duckduckgo.com", bot_wall_html);

        let query = RedditSearchQuery::new("rust async");
        let (posts, warnings) = search_reddit_zero_key(&mock, &query, "rust async", 5, None)
            .await
            .expect("zero key search");

        assert!(posts.is_empty());
        assert!(
            !warnings
                .iter()
                .any(|w| matches!(w, PlatformDiagnostic::AuthRequired { .. })),
            "DDG bot-wall must not be labeled AuthRequired: {warnings:?}"
        );
        assert!(
            warnings.iter().any(|w| matches!(
                w,
                PlatformDiagnostic::SourceError { detail, .. }
                    if detail.contains("blocked") && detail.contains("bot-wall")
            )),
            "expected blocked bot-wall SourceError diagnostic: {warnings:?}"
        );
    }

    #[tokio::test]
    async fn all_zero_key_legs_empty_does_not_emit_auth_required() {
        let mock = MockFetcher::new()
            .with_json("api.pullpush.io", r#"{"data":[]}"#)
            .with_html(
                "html.duckduckgo.com",
                r#"<html><body>No results</body></html>"#,
            );

        let query = RedditSearchQuery::new("nonexistentxyz");
        let (posts, warnings) = search_reddit_zero_key(&mock, &query, "nonexistentxyz", 5, None)
            .await
            .expect("zero key search");

        assert!(posts.is_empty());
        assert!(
            !warnings
                .iter()
                .any(|w| matches!(w, PlatformDiagnostic::AuthRequired { .. })),
            "empty zero-key legs must not be labeled AuthRequired: {warnings:?}"
        );
        assert!(warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { detail, .. }
                if detail.contains("zero-key")
        )));
    }

    #[tokio::test]
    async fn user_comments_falls_back_to_pullpush_on_arctic_shift_500() {
        let mock = MockFetcher::new()
            .with_status(
                "arctic-shift.photon-reddit.com/api/comments/search",
                500,
                "text/plain",
                "internal error",
            )
            .with_json(
                "api.pullpush.io/reddit/search/comment/",
                r#"{"data":[{"id":"ppc1","author":"ferris","body":"Recovered from PullPush","score":4,"created_utc":1700000000}]}"#,
            );

        let comments = fetch_user_comments_archive(&mock, "ferris", 10)
            .await
            .expect("should fall back to pullpush");
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].id, "ppc1");
        assert_eq!(comments[0].body, "Recovered from PullPush");
    }

    #[tokio::test]
    async fn search_reddit_zero_key_short_circuits_when_limit_is_zero() {
        let mock = MockFetcher::new();
        let query = RedditSearchQuery::new("rust");
        let (posts, warnings) = search_reddit_zero_key(&mock, &query, "rust", 0, None)
            .await
            .expect("limit 0 should succeed immediately");
        assert!(posts.is_empty());
        assert!(warnings.is_empty());
        assert!(mock.recorded_requests().is_empty());
    }

    #[test]
    fn clamp_thread_limits_and_archive_comments_option_distinction() {
        assert_eq!(clamp_thread_limits(99, 0), (MAX_REDDIT_DEPTH, 1));
        assert_eq!(clamp_thread_limits(3, 9_999), (3, MAX_REDDIT_COMMENTS));
        assert_eq!(
            REDDIT_MAX_CONCURRENT_PER_HOST,
            bs_core::MAX_CONCURRENT_PER_HOST
        );

        let empty_arr: Value = serde_json::from_str(r#"{"data":[]}"#).expect("json");
        assert_eq!(
            parse_archive_comments_option(&empty_arr, "abc", 4, 10),
            Some(Vec::new())
        );

        let missing_data: Value =
            serde_json::from_str(r#"{"error":"rate limited"}"#).expect("json");
        assert_eq!(
            parse_archive_comments_option(&missing_data, "abc", 4, 10),
            None
        );
    }
}
