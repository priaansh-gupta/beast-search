#![forbid(unsafe_code)]
//! Execution handlers for domain MCP tools (`bs-social`, `bs-dev`, `bs-local`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bs_dev::{
    AuditRequest, DesignRequest, DevService, EcosystemKind, EcosystemSearchRequest,
    RepoDiagramRequest, RepoIngestRequest, RepoWikiRequest, cro_checklist, evaluate_cro,
};
use bs_local::{
    LocalError, LocalSearchConfig, LocalSearchEngine, LocalSearchMode, SecurityPolicy, SessionRoot,
    SessionSearchConfig, default_session_roots, search_sessions,
};
use bs_social::{
    DoomscrollPlatform, DoomscrollQuery, IntentKind, IntentQuery, MapBackend, MapPreset, MapsQuery,
    MediaKind, MediaQuery, MediaSource, NewsQuery, NewsSource, PaperQuery, PaperSource,
    PlatformKind, PlatformQuery, RedditComment, RedditPost, RedditSearchQuery, RedditSort,
    RedditTime, SocialSearchResponse, SocialService, StartupQuery, build_preset_overpass_ql,
};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::tools::{DEFAULT_LIMIT, McpServices, parse_limit_strict, parse_number};

fn req_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{key} must be a non-empty string"))
}

fn opt_str<'a>(args: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn to_json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| format!("failed to serialize result: {e}"))
}

fn empty_social_response<T>(query: impl Into<String>) -> SocialSearchResponse<T> {
    SocialSearchResponse {
        query: query.into(),
        items: Vec::new(),
        warnings: Vec::new(),
        elapsed_ms: 0,
        demand: None,
    }
}

pub(crate) async fn run_news(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let mut parsed_sources = Vec::new();
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        let mut unknown = Vec::new();
        for item in arr {
            let Some(raw) = item.as_str() else {
                unknown.push(item.to_string());
                continue;
            };
            match raw.trim().to_ascii_lowercase().as_str() {
                "hn" | "hackernews" | "hacker_news" => parsed_sources.push(NewsSource::HackerNews),
                "lobsters" => parsed_sources.push(NewsSource::Lobsters),
                "producthunt" | "product_hunt" | "ph" => {
                    parsed_sources.push(NewsSource::ProductHunt)
                }
                "devto" | "dev.to" => parsed_sources.push(NewsSource::DevTo),
                "hashnode" => parsed_sources.push(NewsSource::Hashnode),
                "google" | "googlenews" | "google_news" | "gnews" => {
                    parsed_sources.push(NewsSource::GoogleNews)
                }
                "forexfactory" | "forex_factory" | "ff" | "forex" | "fx" => {
                    parsed_sources.push(NewsSource::ForexFactory)
                }
                other => unknown.push(other.to_string()),
            }
        }
        if !unknown.is_empty() {
            return Err(format!(
                "unknown news source(s): {}. Valid sources: hn, lobsters, producthunt, devto, hashnode, google, forexfactory",
                unknown.join(", ")
            ));
        }
    }
    let has_forexfactory = parsed_sources.contains(&NewsSource::ForexFactory);
    let topic = opt_str(args, "topic").map(|s| s.to_ascii_lowercase());
    let query = match opt_str(args, "query") {
        Some(q) => q,
        None if has_forexfactory || topic.is_some() => "",
        None => return Err("query must be a non-empty string".to_string()),
    };
    let mut q = NewsQuery::new(query);
    q.sources = parsed_sources;
    q.topic = topic;
    q.country = opt_str(args, "country").map(|s| s.to_ascii_uppercase());
    q.currency = opt_str(args, "currency").map(|s| s.to_ascii_uppercase());
    q.impact = opt_str(args, "impact").map(str::to_string);
    q.window = opt_str(args, "window").map(str::to_string);
    if let Some(days_val) = args.get("days")
        && !days_val.is_null()
    {
        let days = days_val
            .as_u64()
            .and_then(|d| u32::try_from(d).ok())
            .ok_or_else(|| "days must be a non-negative integer".to_string())?;
        q.days = Some(days);
    }
    q.since = opt_str(args, "since").map(str::to_string);
    q.until = opt_str(args, "until").map(str::to_string);
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::NewsItem>(query));
    }
    q.limit = limit;
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.news(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_reddit(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let action = opt_str(args, "action").unwrap_or("").to_ascii_lowercase();
    if action == "user_posts" {
        let user = req_str(args, "query")?;
        let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
        if limit == 0 {
            return to_json(&SocialSearchResponse::<RedditPost> {
                query: user.to_string(),
                items: Vec::new(),
                warnings: Vec::new(),
                elapsed_ms: 0,
                demand: None,
            });
        }
        let res = svc
            .reddit_user_posts(user, limit, text_only)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    if action == "user_comments" {
        let user = req_str(args, "query")?;
        let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
        if limit == 0 {
            return to_json(&SocialSearchResponse::<RedditComment> {
                query: user.to_string(),
                items: Vec::new(),
                warnings: Vec::new(),
                elapsed_ms: 0,
                demand: None,
            });
        }
        let res = svc
            .reddit_user_comments(user, limit, text_only)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    if action == "post" || action == "thread" || opt_str(args, "url").is_some() {
        let raw_target = opt_str(args, "url")
            .or_else(|| opt_str(args, "query"))
            .ok_or_else(|| "url or query must be a non-empty string".to_string())?;
        let resolved = if raw_target.starts_with("http://") || raw_target.starts_with("https://") {
            let parsed = url::Url::parse(raw_target).map_err(|_| {
                serde_json::json!({
                    "code": "INVALID_URL",
                    "error": format!("invalid Reddit thread URL: '{raw_target}'"),
                    "hint": "Pass a valid Reddit post URL (https://www.reddit.com/r/... or https://redd.it/...) or use reddit search."
                })
                .to_string()
            })?;
            let host = parsed
                .host_str()
                .unwrap_or("")
                .trim_end_matches('.')
                .to_ascii_lowercase();
            if !(host == "reddit.com" || host.ends_with(".reddit.com") || host == "redd.it") {
                return Err(serde_json::json!({
                    "code": "INVALID_URL",
                    "error": format!(
                        "expected a Reddit host (reddit.com, *.reddit.com, or redd.it), got '{host}'"
                    ),
                    "hint": "Pass a full Reddit post URL or use reddit search without action='thread'/'post'."
                })
                .to_string());
            }
            raw_target.to_string()
        } else if raw_target.starts_with("/r/") {
            raw_target.to_string()
        } else if raw_target.starts_with("r/") {
            format!("/{raw_target}")
        } else {
            return Err(serde_json::json!({
                "code": "INVALID_URL",
                "error": format!(
                    "expected a Reddit thread URL (https://www.reddit.com/r/... or /r/...), got '{raw_target}'"
                ),
                "hint": "Pass a full Reddit post URL or use reddit search without action='thread'/'post'."
            })
            .to_string());
        };
        let max_depth = parse_number(args.get("max_depth"), 4).clamp(1, 10);
        let max_comments = parse_number(args.get("max_comments"), 50).clamp(1, 200);
        let thread = if action == "post" {
            svc.reddit_post(&resolved, max_depth, max_comments, text_only)
                .await
                .map_err(|e| e.to_string())?
        } else {
            svc.reddit_thread(&resolved, max_depth, max_comments)
                .await
                .map_err(|e| e.to_string())?
        };
        return to_json(&thread);
    }

    let subreddit = opt_str(args, "subreddit").map(|s| {
        let trimmed = s.trim_start_matches('/');
        trimmed.strip_prefix("r/").unwrap_or(trimmed).to_string()
    });
    let query = match opt_str(args, "query") {
        Some(q) => q,
        None if subreddit.is_some() => "",
        None => return Err("query must be a non-empty string".to_string()),
    };
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        let display_query = if query.is_empty() {
            subreddit
                .as_deref()
                .map(|s| format!("r/{s}"))
                .unwrap_or_default()
        } else {
            query.to_string()
        };
        return to_json(&SocialSearchResponse::<RedditPost> {
            query: display_query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    if query.is_empty()
        && let Some(ref sub) = subreddit
    {
        if let Some(listing) =
            fetch_subreddit_listing(services.fetcher.as_ref(), sub, limit, text_only).await
        {
            return to_json(&listing);
        }
        let mut q = RedditSearchQuery::new(sub.as_str());
        q.subreddit = Some(sub.clone());
        q.text_only = text_only;
        q.limit = limit;
        let res = svc.reddit(q).await.map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    let mut q = RedditSearchQuery::new(query);
    q.subreddit = subreddit;
    q.text_only = text_only;
    q.limit = limit;
    if let Some(sort_raw) = opt_str(args, "sort") {
        q.sort = match sort_raw.to_ascii_lowercase().as_str() {
            "relevance" => RedditSort::Relevance,
            "hot" => RedditSort::Hot,
            "new" => RedditSort::New,
            "top" => RedditSort::Top,
            "comments" => RedditSort::Comments,
            other => {
                return Err(format!(
                    "unsupported reddit sort '{other}': expected relevance, hot, new, top, or comments"
                ));
            }
        };
    }
    if let Some(time_raw) = opt_str(args, "time") {
        q.time = match time_raw.to_ascii_lowercase().as_str() {
            "hour" => RedditTime::Hour,
            "day" => RedditTime::Day,
            "week" => RedditTime::Week,
            "month" => RedditTime::Month,
            "year" => RedditTime::Year,
            "all" => RedditTime::All,
            other => {
                return Err(format!(
                    "unsupported reddit time '{other}': expected hour, day, week, month, year, or all"
                ));
            }
        };
    }
    let res = svc.reddit(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

async fn fetch_subreddit_listing(
    fetcher: &dyn bs_core::traits::Fetcher,
    subreddit: &str,
    limit: usize,
    text_only: bool,
) -> Option<SocialSearchResponse<RedditPost>> {
    let started = std::time::Instant::now();
    let encoded = bs_social::util::encode_param(subreddit);
    let url = format!(
        "https://arctic-shift.photon-reddit.com/api/posts/search?subreddit={encoded}&limit={limit}"
    );
    let mut req = bs_core::traits::FetchRequest::get(url);
    req.timeout_ms = 2_800;
    let resp = tokio::time::timeout(std::time::Duration::from_millis(2_800), fetcher.fetch(req))
        .await
        .ok()?
        .ok()?;
    if resp.status >= 400 {
        return None;
    }
    let val: Value = serde_json::from_slice(&resp.body).ok()?;
    let data = val.get("data").and_then(Value::as_array)?;
    let mut items = Vec::with_capacity(data.len().min(limit));
    for entry in data {
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let raw_permalink = entry.get("permalink").and_then(Value::as_str).unwrap_or("");
        let permalink = if raw_permalink.starts_with('/') {
            format!("https://www.reddit.com{raw_permalink}")
        } else {
            raw_permalink.to_string()
        };
        let url = entry
            .get("url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| permalink.clone());
        let post = RedditPost {
            id: entry
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            title,
            subreddit: entry
                .get("subreddit")
                .and_then(Value::as_str)
                .unwrap_or(subreddit)
                .to_string(),
            author: entry
                .get("author")
                .and_then(Value::as_str)
                .unwrap_or("[deleted]")
                .to_string(),
            score: entry.get("score").and_then(Value::as_i64).unwrap_or(0),
            upvote_ratio: entry.get("upvote_ratio").and_then(Value::as_f64),
            num_comments: entry
                .get("num_comments")
                .and_then(Value::as_i64)
                .unwrap_or(0),
            permalink,
            url,
            selftext: entry
                .get("selftext")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            created_utc: entry
                .get("created_utc")
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
        };
        items.push(if text_only {
            bs_social::reddit::trim_post_text_only(post)
        } else {
            post
        });
        if items.len() >= limit {
            break;
        }
    }
    if items.is_empty() {
        return None;
    }
    Some(SocialSearchResponse {
        query: format!("r/{subreddit}"),
        items,
        warnings: Vec::new(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        demand: None,
    })
}

fn validate_youtube_url_host(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if !(trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.contains("://"))
    {
        return Ok(());
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| {
        serde_json::json!({
            "code": "INVALID_URL",
            "error": format!("invalid YouTube URL: '{trimmed}'"),
            "hint": "Pass a valid YouTube URL (https://www.youtube.com/watch?v=... or https://youtu.be/...) or 11-character video ID."
        })
        .to_string()
    })?;
    let host = parsed
        .host_str()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if !(host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be") {
        return Err(serde_json::json!({
            "code": "INVALID_URL",
            "error": format!(
                "expected a YouTube host (youtube.com, *.youtube.com, or youtu.be), got '{host}'"
            ),
            "hint": "Pass a valid YouTube URL (https://www.youtube.com/watch?v=... or https://youtu.be/...) or 11-character video ID."
        })
        .to_string());
    }
    Ok(())
}

fn strip_cli_flag_warnings(warnings: &mut Vec<String>) {
    warnings.retain(|w| {
        !w.contains("--stt-sidecar")
            && !w.contains("--media-sidecar")
            && !w.contains("--oauth-token")
    });
}

fn sanitize_cli_flags_in_text(text: &mut String) {
    if text.contains("--oauth-token")
        || text.contains("--stt-sidecar")
        || text.contains("--media-sidecar")
    {
        *text = text
            .replace("--oauth-token / ", "")
            .replace("use --oauth-token", "use BS_REDDIT_OAUTH")
            .replace("--oauth-token", "")
            .replace("--stt-sidecar or --media-sidecar", "local media/STT")
            .replace("--stt-sidecar", "")
            .replace("--media-sidecar", "");
    }
}

fn strip_cli_flag_diagnostics(warnings: &mut [bs_social::PlatformDiagnostic]) {
    for diag in warnings.iter_mut() {
        match diag {
            bs_social::PlatformDiagnostic::AuthRequired { hint, .. }
            | bs_social::PlatformDiagnostic::CdpRequired { hint, .. } => {
                sanitize_cli_flags_in_text(hint);
            }
            bs_social::PlatformDiagnostic::SchemaChanged { detail, .. }
            | bs_social::PlatformDiagnostic::SourceError { detail, .. }
            | bs_social::PlatformDiagnostic::FallbackUsed { detail, .. } => {
                sanitize_cli_flags_in_text(detail);
            }
            bs_social::PlatformDiagnostic::RateLimited { .. } => {}
        }
    }
}

pub(crate) async fn run_youtube(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let action = opt_str(args, "action").map(str::to_ascii_lowercase);
    if let Some(ref act) = action
        && !matches!(
            act.as_str(),
            "search" | "transcript" | "rss" | "channel_rss" | "post" | "media_sidecar"
        )
    {
        return Err(format!(
            "unsupported youtube action '{act}': expected search, transcript, rss, post, or media_sidecar"
        ));
    }
    let media_sidecar = action.as_deref() == Some("media_sidecar")
        || args
            .get("media_sidecar")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    if media_sidecar {
        let target = opt_str(args, "video")
            .or_else(|| opt_str(args, "url"))
            .or_else(|| opt_str(args, "query"))
            .unwrap_or("");
        let version = std::process::Command::new("media-sidecar")
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if let Some(ver) = version {
            return to_json(&serde_json::json!({
                "media_sidecar": "available",
                "version": ver,
                "query": target,
                "bundled": false,
            }));
        }
        if action.as_deref() == Some("media_sidecar") {
            return to_json(&serde_json::json!({
                "media_sidecar": "unavailable",
                "query": target,
                "bundled": false,
                "hint": "Install the optional media-sidecar binary to enable local media/STT sidecar processing.",
            }));
        }
    }
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    if let Some(video) = opt_str(args, "video").or_else(|| opt_str(args, "url")) {
        validate_youtube_url_host(video)?;
        if bs_social::youtube::extract_post_id(video).is_some() {
            let res =
                bs_social::youtube::fetch_community_post(Arc::clone(&services.fetcher), video)
                    .await
                    .map_err(|e| e.to_string())?;
            return to_json(&res);
        }
        let lang = opt_str(args, "lang");
        let quote = opt_str(args, "quote");
        let mut transcript = svc
            .youtube_transcript(video, lang, quote)
            .await
            .map_err(|e| e.to_string())?;
        strip_cli_flag_warnings(&mut transcript.warnings);
        return to_json(&transcript);
    }
    if let Some(channel_id) = opt_str(args, "channel_id") {
        let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
        if limit == 0 {
            return to_json(&Vec::<bs_social::YouTubeVideo>::new());
        }
        let videos = svc
            .youtube_channel_rss(channel_id, limit)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&videos);
    }
    let query = req_str(args, "query")?;
    validate_youtube_url_host(query)?;
    if bs_social::youtube::extract_post_id(query).is_some() {
        let res = bs_social::youtube::fetch_community_post(Arc::clone(&services.fetcher), query)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    let query_lower = query.to_ascii_lowercase();
    let looks_like_yt_url = query_lower.starts_with("http://")
        || query_lower.starts_with("https://")
        || query_lower.contains("youtube.com/")
        || query_lower.contains("youtu.be/");
    let looks_like_bare_video_id = query.len() == 11
        && query
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && (action.as_deref() == Some("transcript")
            || query.chars().any(|c| c.is_ascii_uppercase())
            || query.chars().any(|c| c.is_ascii_digit())
            || query.contains('-')
            || query.contains('_'));
    let transcript_target = if looks_like_yt_url {
        bs_social::youtube::extract_video_id(query).map(|vid| (vid, query.to_string()))
    } else if looks_like_bare_video_id {
        Some((
            query.to_string(),
            format!("https://www.youtube.com/watch?v={query}"),
        ))
    } else {
        None
    };
    if let Some((vid, watch_url)) = transcript_target {
        let lang = opt_str(args, "lang");
        let quote = opt_str(args, "quote");
        if let Ok(mut transcript) = svc.youtube_transcript(&watch_url, lang, quote).await {
            strip_cli_flag_warnings(&mut transcript.warnings);
            return to_json(&transcript);
        }
        let started = std::time::Instant::now();
        let oembed = bs_social::youtube::fetch_oembed(Arc::clone(&services.fetcher), &watch_url)
            .await
            .map_err(|e| e.to_string())?;
        let canonical_url = format!("https://www.youtube.com/watch?v={vid}");
        let title = oembed.title.unwrap_or_else(|| vid.clone());
        return to_json(&serde_json::json!({
            "query": query,
            "video_id": vid,
            "title": title,
            "author_name": oembed.author_name,
            "channel": oembed.author_name,
            "url": canonical_url,
            "thumbnail_url": oembed.thumbnail_url,
            "elapsed_ms": started.elapsed().as_millis() as u64,
            "warnings": [],
        }));
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::YouTubeVideo>(query));
    }
    let mut res = svc.youtube(query, limit).await.map_err(|e| e.to_string())?;
    strip_cli_flag_diagnostics(&mut res.warnings);
    to_json(&res)
}

pub(crate) async fn run_doomscroll(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let topic = opt_str(args, "topic")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "topic or query must be a non-empty string".to_string())?;
    let mut q = DoomscrollQuery::new(topic);
    if let Some(arr) = args.get("platforms").and_then(Value::as_array) {
        let mut parsed_platforms = Vec::with_capacity(arr.len());
        for entry in arr {
            let raw = entry
                .as_str()
                .ok_or_else(|| "platforms must be an array of strings".to_string())?;
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let plat = match trimmed.to_ascii_lowercase().as_str() {
                "reddit" => DoomscrollPlatform::Reddit,
                "news" => DoomscrollPlatform::News,
                "youtube" | "yt" => DoomscrollPlatform::YouTube,
                "github" | "gh" => DoomscrollPlatform::GitHub,
                "x" | "twitter" => DoomscrollPlatform::X,
                other => {
                    return Err(format!(
                        "unsupported doomscroll platform '{other}': expected reddit, news, youtube, github, or x"
                    ));
                }
            };
            parsed_platforms.push(plat);
        }
        if !parsed_platforms.is_empty() {
            q.platforms = parsed_platforms;
        }
    }
    let limit = parse_number(args.get("limit"), 20).min(100);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::TrendItem>(topic));
    }
    q.limit = limit;
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let mut res = svc.doomscroll(q).await.map_err(|e| e.to_string())?;
    strip_cli_flag_diagnostics(&mut res.warnings);
    to_json(&res)
}

pub(crate) async fn run_intent(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let topic = opt_str(args, "topic")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "topic or query must be a non-empty string".to_string())?;
    let mut q = IntentQuery::new(topic);
    if let Some(kind_raw) = opt_str(args, "kind") {
        q.kind = Some(match kind_raw.to_ascii_lowercase().as_str() {
            "alternative" | "alternatives" => IntentKind::Alternative,
            "pain" | "pain_point" | "painpoint" => IntentKind::PainPoint,
            "howto" | "how_to" => IntentKind::HowTo,
            "comparison" | "vs" => IntentKind::Comparison,
            other => {
                return Err(format!(
                    "unsupported intent kind '{other}': expected alternative, pain_point, how_to, or comparison"
                ));
            }
        });
    }
    if let Some(days_val) = args.get("days")
        && !days_val.is_null()
    {
        let days = days_val
            .as_u64()
            .ok_or_else(|| "days must be a non-negative integer".to_string())?;
        q.days = Some(days);
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::IntentItem>(topic));
    }
    q.limit = limit;
    let text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    q.text_only = text_only;
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.intent(q).await.map_err(|e| e.to_string())?;
    if text_only {
        let mut val =
            serde_json::to_value(&res).map_err(|e| format!("failed to serialize result: {e}"))?;
        strip_empty_intent_fields(&mut val);
        return to_json(&val);
    }
    to_json(&res)
}

fn strip_empty_intent_fields(val: &mut Value) {
    if let Some(items) = val.get_mut("items").and_then(Value::as_array_mut) {
        for item in items {
            if let Some(obj) = item.as_object_mut() {
                for key in ["url", "snippet"] {
                    if obj.get(key).and_then(Value::as_str) == Some("") {
                        obj.remove(key);
                    }
                }
            }
        }
    }
}

pub(crate) async fn run_media(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let q_lower = query.trim().to_ascii_lowercase();
    if q_lower.starts_with("https://") || q_lower.starts_with("http://") {
        let _ = bs_core::ssrf::validate_public_http_url(query).map_err(|e| e.to_string())?;
        if q_lower.contains("vimeo.com/")
            || q_lower.contains("dailymotion.com/")
            || q_lower.contains("dai.ly/")
        {
            let oembed =
                bs_social::youtube::fetch_media_oembed(Arc::clone(&services.fetcher), query)
                    .await
                    .map_err(|e| e.to_string())?;
            return to_json(&oembed);
        }
        let path_part = q_lower.split(['?', '#']).next().unwrap_or("");
        if path_part.ends_with(".vtt") || path_part.ends_with(".srt") {
            let mut req = bs_core::traits::FetchRequest::get(query);
            req.allow_fallbacks = false;
            let resp = services
                .fetcher
                .fetch(req)
                .await
                .map_err(|e| e.to_string())?;
            let body = String::from_utf8_lossy(&resp.body);
            let segments = if path_part.ends_with(".srt") {
                bs_social::youtube::parse_srt(&body)
            } else {
                bs_social::youtube::parse_webvtt(&body)
            };
            return to_json(&serde_json::json!({
                "url": resp.url,
                "format": if path_part.ends_with(".srt") { "srt" } else { "vtt" },
                "segments": segments,
            }));
        }
        if path_part.ends_with(".rss") || path_part.ends_with(".xml") || path_part.contains("/feed")
        {
            let mut req = bs_core::traits::FetchRequest::get(query);
            req.allow_fallbacks = false;
            let resp = services
                .fetcher
                .fetch(req)
                .await
                .map_err(|e| e.to_string())?;
            let body = String::from_utf8_lossy(&resp.body);
            let episodes = bs_social::youtube::parse_podcast_rss(&body);
            if !episodes.is_empty() {
                return to_json(&serde_json::json!({
                    "url": resp.url,
                    "format": "podcast_rss",
                    "episodes": episodes,
                }));
            }
        }
    }
    let mut q = MediaQuery::new(query);
    if let Some(k) = opt_str(args, "kind") {
        q.kind = match k.to_ascii_lowercase().as_str() {
            "image" | "images" => MediaKind::Image,
            "audio" | "sfx" => MediaKind::Audio,
            "video" | "videos" => MediaKind::Video,
            "icon" | "icons" | "svg" => MediaKind::Icon,
            "gif" | "gifs" => MediaKind::Gif,
            "3d" | "model3d" | "model_3d" | "glb" | "gltf" | "obj" | "stl" => MediaKind::Model3d,
            _ => MediaKind::All,
        };
    }
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        q.sources = arr
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|s| match s.trim().to_ascii_lowercase().as_str() {
                "openverse" => Some(MediaSource::Openverse),
                "wikimedia" | "commons" | "wikimedia_commons" => {
                    Some(MediaSource::WikimediaCommons)
                }
                "archive" | "ia" | "internet_archive" => Some(MediaSource::InternetArchive),
                "iconify" | "icons" => Some(MediaSource::Iconify),
                "nasa" => Some(MediaSource::Nasa),
                "met" | "metmuseum" | "met_museum" => Some(MediaSource::MetMuseum),
                "artinstitute" | "artic" | "art_institute" => Some(MediaSource::ArtInstitute),
                "polyhaven" | "poly_haven" => Some(MediaSource::PolyHaven),
                _ => None,
            })
            .collect();
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::MediaItem>(query));
    }
    q.limit = limit;
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let mut res = svc.media(q).await.map_err(|e| e.to_string())?;
    res.items.truncate(limit);
    to_json(&res)
}

pub(crate) async fn run_papers(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut q = PaperQuery::new(query);
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        let mut parsed_sources = Vec::with_capacity(arr.len());
        for entry in arr {
            let raw = entry
                .as_str()
                .ok_or_else(|| "sources must be an array of strings".to_string())?;
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let src = match trimmed.to_ascii_lowercase().as_str() {
                "arxiv" => PaperSource::Arxiv,
                "openalex" => PaperSource::OpenAlex,
                "semanticscholar" | "semantic_scholar" | "s2" => PaperSource::SemanticScholar,
                "europepmc" | "europe_pmc" | "pmc" => PaperSource::EuropePmc,
                "pubmed" | "pmid" | "ncbi" => PaperSource::PubMed,
                "biorxiv" => PaperSource::BioRxiv,
                "medrxiv" => PaperSource::MedRxiv,
                "clinicaltrials" | "clinical_trials" | "ctgov" | "trials" => {
                    PaperSource::ClinicalTrials
                }
                other => {
                    return Err(format!(
                        "unsupported papers source '{other}': expected arxiv, openalex, semanticscholar, europepmc, pubmed, biorxiv, medrxiv, or clinicaltrials"
                    ));
                }
            };
            parsed_sources.push(src);
        }
        if !parsed_sources.is_empty() {
            q.sources = parsed_sources;
        }
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::PaperItem>(query));
    }
    q.limit = limit;
    let text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let mut res = svc.papers(q).await.map_err(|e| e.to_string())?;
    res.items.truncate(limit);
    if text_only {
        if res.items.is_empty() {
            return Ok(format!("No papers found for '{query}'."));
        }
        let mut lines = Vec::with_capacity(res.items.len());
        for (idx, p) in res.items.iter().enumerate() {
            let year = p.year.map(|y| format!(" ({y})")).unwrap_or_default();
            let authors = if p.authors.is_empty() {
                String::new()
            } else {
                format!(
                    " — {}",
                    p.authors
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            let url = if p.url.is_empty() {
                String::new()
            } else {
                format!(" {}", p.url)
            };
            lines.push(format!(
                "{}. {}{}{}{}",
                idx + 1,
                p.title,
                year,
                authors,
                url
            ));
        }
        return Ok(lines.join("\n"));
    }
    to_json(&res)
}

pub(crate) async fn run_startups(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::grants::{
        FundedQuery, FundingQuery, search_accelerators, search_funded_precedents, search_funding,
        search_launch_directories,
    };

    let query = req_str(args, "query")?;
    let mode = opt_str(args, "mode")
        .unwrap_or("launches")
        .to_ascii_lowercase();
    let batch = opt_str(args, "batch").map(str::to_string);
    let country = opt_str(args, "country").map(str::to_string);
    let program_type = opt_str(args, "type").map(str::to_string);
    let open_only = args
        .get("open_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let equity_free = args
        .get("equity_free")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::StartupItem>(query));
    }
    match mode.as_str() {
        "launches" => {
            let mut q = StartupQuery::new(query);
            q.batch = batch;
            q.limit = limit;
            let svc = SocialService::new(Arc::clone(&services.fetcher));
            let mut res = svc.startups(q).await.map_err(|e| e.to_string())?;
            res.items.truncate(limit);
            to_json(&res)
        }
        "funding" => {
            let mut fq = FundingQuery::new(query);
            fq.country = country;
            fq.open_only = open_only;
            fq.equity_free_only = equity_free;
            fq.limit = limit;
            let mut res = search_funding(Arc::clone(&services.fetcher), fq)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(ref pt) = program_type {
                let pt_l = pt.to_ascii_lowercase();
                res.items
                    .retain(|o| o.program_type.to_ascii_lowercase().contains(&pt_l));
            }
            to_json(&res)
        }
        "funded" => {
            let mut fq = FundedQuery::new(query);
            fq.limit = limit;
            let res = search_funded_precedents(Arc::clone(&services.fetcher), fq)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "launch" => {
            let dirs = search_launch_directories(query, program_type.as_deref());
            let accels = search_accelerators(query, country.as_deref(), equity_free);
            to_json(&json!({
                "attribution": bs_social::CC_BY_4_ATTRIBUTION,
                "launch_directories": dirs,
                "accelerators": accels,
            }))
        }
        other => Err(format!(
            "unsupported startups mode '{other}': expected launches, funding, funded, or launch"
        )),
    }
}

fn validate_maps_coords(lat: Option<f64>, lon: Option<f64>) -> Result<(), String> {
    match (lat, lon) {
        (Some(_), None) | (None, Some(_)) => {
            Err("maps requires both lat and lon together".to_string())
        }
        (Some(la), Some(lo)) => {
            if !la.is_finite() || !(-90.0..=90.0).contains(&la) {
                return Err(format!(
                    "invalid lat {la} for maps: expected a finite number in -90.0..=90.0"
                ));
            }
            if !lo.is_finite() || !(-180.0..=180.0).contains(&lo) {
                return Err(format!(
                    "invalid lon {lo} for maps: expected a finite number in -180.0..=180.0"
                ));
            }
            Ok(())
        }
        (None, None) => Ok(()),
    }
}

pub(crate) async fn run_maps(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let city = opt_str(args, "city");
    let preset = opt_str(args, "preset");
    let lat = match args.get("lat") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_f64()
                .ok_or_else(|| "invalid lat for maps: expected a number".to_string())?,
        ),
    };
    let lon = match args.get("lon") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_f64()
                .ok_or_else(|| "invalid lon for maps: expected a number".to_string())?,
        ),
    };
    validate_maps_coords(lat, lon)?;
    let parsed_preset = match preset {
        Some(p) => Some(MapPreset::parse(p).ok_or_else(|| {
            format!("invalid maps preset '{p}': expected events-venues, events-vendors, or transit")
        })?),
        None => None,
    };
    let fallback_query = match (opt_str(args, "query"), preset, city, lat, lon) {
        (Some(q), _, _, _, _) => q.to_string(),
        (None, Some(p), Some(c), _, _) => format!("{p} in {c}"),
        (None, Some(p), None, Some(la), Some(lo)) => format!("{p} near {la},{lo}"),
        (None, None, Some(c), _, _) => c.to_string(),
        (None, None, None, Some(la), Some(lo)) => format!("{la},{lo}"),
        _ => return Err("query, city, preset, or lat/lon must be provided".to_string()),
    };
    let mut q = MapsQuery::new(fallback_query);
    q.city = city.map(str::to_string);
    q.lat = lat;
    q.lon = lon;
    q.backend = MapBackend::Osm;
    if let (Some(p), Some(la), Some(lo)) = (parsed_preset, lat, lon) {
        q.overpass_ql = Some(build_preset_overpass_ql(p, la, lo, 5_000));
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::MapPlace>(q.query));
    }
    q.limit = limit;
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.maps(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_social(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let platform = match opt_str(args, "platform")
        .unwrap_or("x")
        .to_ascii_lowercase()
        .as_str()
    {
        "x" | "twitter" => PlatformKind::X,
        "linkedin" => PlatformKind::LinkedIn,
        "insta" | "instagram" => PlatformKind::Instagram,
        "tiktok" => PlatformKind::TikTok,
        "facebook" | "fb" => PlatformKind::Facebook,
        other => {
            return Err(format!(
                "unsupported social platform '{other}': expected x, linkedin, insta, tiktok, or facebook"
            ));
        }
    };
    let query = req_str(args, "query")?;
    let normalized = if platform == PlatformKind::X {
        if let Some(handle) = query.strip_prefix('@')
            && !handle.is_empty()
            && !handle.chars().any(char::is_whitespace)
        {
            format!("https://x.com/{handle}")
        } else if query.starts_with("x.com/") || query.starts_with("twitter.com/") {
            format!("https://{query}")
        } else {
            query.to_string()
        }
    } else {
        query.to_string()
    };
    let mut q = PlatformQuery::new(platform, normalized);
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    if limit == 0 {
        return to_json(&empty_social_response::<bs_social::PlatformPost>(q.query));
    }
    q.limit = limit;
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.platform(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) fn is_safe_github_slug(trimmed: &str) -> bool {
    let mut parts = trimmed.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let valid_part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && !p.contains('\\')
            && !p.contains(':')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    valid_part(owner) && valid_part(repo)
}

pub(crate) fn looks_like_local_path_lexical(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return false;
    }
    if lower.starts_with("file://")
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.starts_with("./")
        || trimmed.starts_with(".\\")
        || trimmed.starts_with("../")
        || trimmed.starts_with("..\\")
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with("~/")
        || trimmed.starts_with("~\\")
        || trimmed == "~"
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return true;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return true;
    }
    if trimmed.split('/').count() >= 3 && !trimmed.chars().any(char::is_whitespace) {
        return true;
    }
    false
}

fn looks_like_design_lint_path(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.contains('\n') || trimmed.contains('\r') {
        return false;
    }
    if looks_like_local_path_lexical(trimmed) {
        return true;
    }
    if bs_local::security::is_sensitive_path(Path::new(trimmed)) {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    !trimmed.chars().any(char::is_whitespace)
        && (lower.ends_with(".md")
            || lower.ends_with(".markdown")
            || lower.ends_with(".mdx")
            || lower.ends_with(".txt"))
}

fn map_local_err(err: LocalError, raw_label: Option<&str>, action: &str) -> String {
    match err {
        LocalError::SensitivePathDenied(_) => match raw_label {
            Some(raw) => format!("SENSITIVE_PATH_DENIED: {action} denied sensitive path '{raw}'"),
            None => format!("SENSITIVE_PATH_DENIED: {err}"),
        },
        LocalError::RootNotAllowed(_) => match raw_label {
            Some(raw) => format!(
                "LOCAL_ROOT_DENIED: {action} denied local path '{raw}': outside allow_local_roots"
            ),
            None => format!("LOCAL_ROOT_DENIED: {err}"),
        },
        LocalError::InvalidRoot(_) => match raw_label {
            Some(raw) => format!("LOCAL_ROOT_DENIED: {action} invalid local path '{raw}'"),
            None => format!("LOCAL_ROOT_DENIED: {err}"),
        },
        other => other.to_string(),
    }
}

pub(crate) fn validate_local_path_for_mcp(
    raw: &str,
    allow_local_roots: &[PathBuf],
    action: &str,
) -> Result<PathBuf, String> {
    if allow_local_roots.is_empty() {
        return Err(format!(
            "LOCAL_ROOT_DENIED: {action} denied local path '{raw}': allow_local_roots is empty"
        ));
    }
    let policy = SecurityPolicy::new(allow_local_roots.to_vec());
    policy
        .validate_path(Path::new(raw))
        .map_err(|e| map_local_err(e, Some(raw), action))
}

fn validate_git_subpath(subpath: Option<&str>, action: &str) -> Result<Option<String>, String> {
    let Some(raw) = subpath else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let bytes = trimmed.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains('\\')
        || trimmed.split('/').any(|seg| seg == "..")
        || has_drive
    {
        return Err(format!(
            "LOCAL_ROOT_DENIED: {action} rejected unsafe subpath '{trimmed}'"
        ));
    }
    Ok(Some(trimmed.to_string()))
}

async fn resolve_mcp_git_target(
    raw: &str,
    services: &McpServices,
    allow_local_roots: &[PathBuf],
    action: &str,
) -> Result<String, String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(trimmed.to_string());
    }
    if looks_like_local_path_lexical(trimmed) {
        let safe_path = validate_local_path_for_mcp(trimmed, allow_local_roots, action)?;
        return Ok(safe_path.to_string_lossy().into_owned());
    }
    if is_safe_github_slug(trimmed) {
        // Normalize owner/repo to an HTTPS URL so downstream never probes local disk.
        return Ok(format!(
            "https://github.com/{}",
            trimmed.trim_end_matches(".git")
        ));
    }
    let query = format!("site:github.com {trimmed}");
    if let Ok(res) = services.search.search(&query, 5).await {
        for hit in &res.hits {
            if let Some(rest) = hit
                .url
                .strip_prefix("https://github.com/")
                .or_else(|| hit.url.strip_prefix("http://github.com/"))
            {
                let mut parts = rest.split(['/', '?', '#']).filter(|p| !p.is_empty());
                if let (Some(owner), Some(repo)) = (parts.next(), parts.next()) {
                    let clean_repo = repo.trim_end_matches(".git");
                    let slug = format!("{owner}/{clean_repo}");
                    if is_safe_github_slug(&slug) {
                        return Ok(format!("https://github.com/{slug}"));
                    }
                }
            }
        }
    }
    Err(format!(
        "LOCAL_ROOT_DENIED: {action} denied local path '{trimmed}': not a remote GitHub URL or slug"
    ))
}

pub(crate) async fn run_git(
    args: &Map<String, Value>,
    services: &McpServices,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    let svc = DevService::new(Arc::clone(&services.fetcher));
    let action = opt_str(args, "action")
        .unwrap_or("ingest")
        .to_ascii_lowercase();

    match action.as_str() {
        "ingest" => {
            let raw_target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .or_else(|| opt_str(args, "query"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let subpath = validate_git_subpath(opt_str(args, "subpath"), "git.ingest")?;
            let anatomy = args
                .get("anatomy")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let reverse = match args.get("reverse") {
                None | Some(Value::Null) => false,
                Some(Value::Bool(b)) => *b,
                Some(_) => return Err("INVALID_ARGS: reverse must be a boolean".to_string()),
            };
            let history_file = opt_str(args, "history_file");
            let target =
                resolve_mcp_git_target(raw_target, services, allow_local_roots, "git.ingest")
                    .await?;
            if let Some(file_path) = history_file {
                let limit = parse_limit_strict(args.get("limit"), 20, 1, 100)?;
                let report = bs_dev::git::get_file_history(
                    services.fetcher.as_ref(),
                    &target,
                    file_path,
                    Some(limit),
                    opt_str(args, "branch"),
                )
                .await
                .map_err(|e| e.to_string())?;
                return to_json(&report);
            }
            let mut req = RepoIngestRequest::new(target);
            req.branch = opt_str(args, "branch").map(str::to_string);
            req.subpath = subpath;
            req.compress = args
                .get("compress")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let res = svc.ingest_repo(&req).await.map_err(|e| e.to_string())?;
            if reverse {
                let report = bs_dev::git::build_reverse_prompt(&res);
                return to_json(&report);
            }
            if anatomy {
                let report = bs_dev::git::build_repo_anatomy(&res, 4_000);
                return to_json(&report);
            }
            to_json(&res)
        }
        "diagram" => {
            let raw_target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .or_else(|| opt_str(args, "query"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let subpath = validate_git_subpath(opt_str(args, "subpath"), "git.diagram")?;
            let target =
                resolve_mcp_git_target(raw_target, services, allow_local_roots, "git.diagram")
                    .await?;
            let req = RepoDiagramRequest {
                target,
                branch: opt_str(args, "branch").map(str::to_string),
                subpath,
            };
            let res = svc.diagram_repo(&req).await.map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "wiki" => {
            let raw_target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .or_else(|| opt_str(args, "query"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let subpath = validate_git_subpath(opt_str(args, "subpath"), "git.wiki")?;
            let target =
                resolve_mcp_git_target(raw_target, services, allow_local_roots, "git.wiki").await?;
            let req = RepoWikiRequest {
                target,
                branch: opt_str(args, "branch").map(str::to_string),
                subpath,
            };
            let res = svc.wiki_repo(&req).await.map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "search" => {
            let query = req_str(args, "query")?;
            let ecosystem = match opt_str(args, "ecosystem")
                .unwrap_or("github")
                .to_ascii_lowercase()
                .as_str()
            {
                "github" => EcosystemKind::Github,
                "crates" | "crates.io" | "cargo" => EcosystemKind::Crates,
                "npm" => EcosystemKind::Npm,
                "pypi" | "pip" => EcosystemKind::Pypi,
                other => {
                    return Err(format!(
                        "unsupported ecosystem '{other}': expected github, crates, npm, or pypi"
                    ));
                }
            };
            let limit = parse_limit_strict(args.get("limit"), DEFAULT_LIMIT, 0, 50)?;
            if limit == 0 {
                return to_json(&bs_dev::EcosystemSearchResult {
                    ecosystem,
                    query: query.to_string(),
                    items: Vec::new(),
                });
            }
            let mut req = EcosystemSearchRequest::new(ecosystem, query);
            req.limit = limit;
            let res = svc
                .search_ecosystem(&req)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "awesome" => {
            let query = req_str(args, "query")?;
            let category = opt_str(args, "category");
            let limit = parse_limit_strict(args.get("limit"), DEFAULT_LIMIT, 0, 50)?;
            if limit == 0 {
                return to_json(&json!({
                    "query": query,
                    "category": category,
                    "items": [],
                }));
            }
            let mut res = svc
                .search_awesome(query, category)
                .await
                .map_err(|e| e.to_string())?;
            if limit > 0 {
                res.entries.truncate(limit);
            }
            to_json(&res)
        }
        other => Err(format!(
            "unsupported git action '{other}': expected ingest, diagram, wiki, search, or awesome"
        )),
    }
}

pub(crate) async fn run_design(
    args: &Map<String, Value>,
    services: &McpServices,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    if args
        .get("breakpoints")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return to_json(&bs_dev::design::responsive_breakpoints());
    }
    if let Some(patterns_q) = opt_str(args, "patterns") {
        return to_json(&bs_dev::design::lookup_ux_patterns(patterns_q));
    }
    if let Some(lint_input) = opt_str(args, "lint") {
        let md = if looks_like_design_lint_path(lint_input) {
            let safe_path =
                validate_local_path_for_mcp(lint_input, allow_local_roots, "design.lint")?;
            std::fs::read_to_string(&safe_path)
                .map_err(|e| format!("failed to read lint file '{lint_input}': {e}"))?
        } else {
            lint_input.to_string()
        };
        return to_json(&bs_dev::design::lint_design_md(&md));
    }
    let url = req_str(args, "url")?;
    let mut req = DesignRequest::new(url);
    req.cdp_url = opt_str(args, "cdp_url").map(str::to_string);
    if let Some(w) = args.get("width").and_then(Value::as_u64) {
        req.viewport_width = u32::try_from(w)
            .unwrap_or(req.viewport_width)
            .clamp(1, 7680);
    }
    if let Some(h) = args.get("height").and_then(Value::as_u64) {
        req.viewport_height = u32::try_from(h)
            .unwrap_or(req.viewport_height)
            .clamp(1, 4320);
    }
    let svc = DevService::new(Arc::clone(&services.fetcher));
    let res = svc.extract_design(&req).await.map_err(|e| e.to_string())?;
    let want_grade = args.get("grade").and_then(Value::as_bool).unwrap_or(false)
        || opt_str(args, "action").is_some_and(|a| a.eq_ignore_ascii_case("grade"));
    if want_grade {
        return to_json(&bs_dev::design::grade_design(&res));
    }
    if let Some(fmt) = opt_str(args, "export") {
        return match fmt.to_ascii_lowercase().as_str() {
            "dtcg" | "json" => to_json(&bs_dev::design::export_dtcg_json(&res)),
            "css" | "vars" => to_json(&json!({
                "format": "css",
                "output": bs_dev::design::export_css_vars(&res),
            })),
            "tailwind" | "tw" | "tailwind-v4" => to_json(&json!({
                "format": "tailwind",
                "output": bs_dev::design::export_tailwind_v4_theme(&res),
            })),
            other => Err(format!(
                "unsupported design export format '{other}': expected dtcg, css, or tailwind"
            )),
        };
    }
    to_json(&res)
}

pub(crate) async fn run_audit(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let url = req_str(args, "url")?;
    let cro = args.get("cro").and_then(Value::as_bool).unwrap_or(false);
    let a11y = args.get("a11y").and_then(Value::as_bool).unwrap_or(false);
    let keywords = args
        .get("keywords")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if cro {
        if url.eq_ignore_ascii_case("checklist") {
            let list = cro_checklist(opt_str(args, "domain"));
            return to_json(&list);
        }
        let fetch_req = bs_core::traits::FetchRequest {
            url: url.to_string(),
            method: bs_core::traits::HttpMethod::Get,
            ..Default::default()
        };
        let resp = services
            .fetcher
            .fetch(fetch_req)
            .await
            .map_err(|e| e.to_string())?;
        let html = String::from_utf8_lossy(&resp.body);
        let report = evaluate_cro(&html, url);
        return to_json(&report);
    }
    if keywords && !url.starts_with("http://") && !url.starts_with("https://") && !url.contains('.')
    {
        let report = bs_dev::audit::discover_keywords(
            Some(services.fetcher.as_ref()),
            url,
            &bs_dev::audit::KeywordDiscoveryOptions::default(),
        )
        .await;
        return to_json(&report);
    }
    if a11y {
        let fetch_req = bs_core::traits::FetchRequest {
            url: url.to_string(),
            method: bs_core::traits::HttpMethod::Get,
            ..Default::default()
        };
        let resp = services
            .fetcher
            .fetch(fetch_req)
            .await
            .map_err(|e| e.to_string())?;
        let html = String::from_utf8_lossy(&resp.body);
        let sel = bs_extract::Selector::parse(&html, url);
        let report = bs_dev::audit::check_a11y(&sel);
        return to_json(&report);
    }
    let mut want_sarif = false;
    if let Some(fmt_val) = args.get("format")
        && !fmt_val.is_null()
    {
        let fmt_str = fmt_val
            .as_str()
            .ok_or_else(|| "INVALID_ARGS: format must be a string (json or sarif)".to_string())?;
        if !fmt_str.eq_ignore_ascii_case("json") && !fmt_str.eq_ignore_ascii_case("sarif") {
            return Err(format!(
                "INVALID_ARGS: unsupported audit format '{fmt_str}': expected json or sarif"
            ));
        }
        want_sarif = fmt_str.eq_ignore_ascii_case("sarif");
    }
    let mut req = AuditRequest::new(url);
    req.max_graph_pages = parse_limit_strict(args.get("max_graph_pages"), 0, 0, 50)?;
    let svc = DevService::new(Arc::clone(&services.fetcher));
    let res = svc.audit_site(&req).await.map_err(|e| e.to_string())?;
    if keywords {
        return to_json(&json!({
            "url": res.url,
            "keywords": res.aeo.keywords,
        }));
    }
    if want_sarif {
        let rules: Vec<Value> = res
            .issues
            .iter()
            .map(|issue| {
                json!({
                    "id": issue.code,
                    "shortDescription": { "text": issue.message },
                })
            })
            .collect();
        let results: Vec<Value> = res
            .issues
            .iter()
            .map(|issue| {
                let sev = format!("{:?}", issue.severity).to_ascii_lowercase();
                let level = match sev.as_str() {
                    "error" | "critical" | "high" => "error",
                    "warning" | "warn" | "medium" => "warning",
                    _ => "note",
                };
                json!({
                    "ruleId": issue.code,
                    "level": level,
                    "message": { "text": issue.message },
                    "locations": [{
                        "physicalLocation": {
                            "artifactLocation": { "uri": res.url }
                        }
                    }]
                })
            })
            .collect();
        let sarif = json!({
            "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
            "version": "2.1.0",
            "runs": [{
                "tool": {
                    "driver": {
                        "name": "beast-search",
                        "version": env!("CARGO_PKG_VERSION"),
                        "rules": rules,
                    }
                },
                "results": results,
            }]
        });
        return to_json(&sarif);
    }
    to_json(&res)
}

pub(crate) async fn run_local(
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    if allow_local_roots.is_empty() {
        return Err(
            "LOCAL_ROOT_DENIED: local action is disabled because no allow_local_roots are configured"
                .to_string(),
        );
    }

    if args
        .get("all_drives")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return to_json(&bs_local::list_mounted_drives());
    }
    if let Some(props_path) = opt_str(args, "props") {
        let safe_path = validate_local_path_for_mcp(props_path, allow_local_roots, "local.props")?;
        let info = bs_local::inspect_file_properties(
            &safe_path,
            &bs_local::FilePropertiesOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        return to_json(&info);
    }
    if let Some(scan_path) = opt_str(args, "scan") {
        let safe_path = validate_local_path_for_mcp(scan_path, allow_local_roots, "local.scan")?;
        let report =
            bs_local::scan_file_threats(&safe_path, &bs_local::ThreatScanOptions::default())
                .map_err(|e| e.to_string())?;
        return to_json(&report);
    }

    let limit = parse_number(args.get("limit"), 25).clamp(1, 200);
    let sessions = args
        .get("sessions")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let query = if sessions {
        opt_str(args, "query").unwrap_or("").to_string()
    } else {
        req_str(args, "query")?.to_string()
    };

    if sessions {
        let policy = SecurityPolicy::new(allow_local_roots.to_vec());
        let requested_roots: Vec<String> = args
            .get("roots")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let scoped_roots: Vec<SessionRoot> = if !requested_roots.is_empty() {
            let mut validated = Vec::with_capacity(requested_roots.len());
            for raw_root in &requested_roots {
                let safe =
                    validate_local_path_for_mcp(raw_root, allow_local_roots, "local.sessions")?;
                let safe_dir = policy
                    .validate_root(&safe)
                    .map_err(|e| map_local_err(e, Some(raw_root), "local.sessions"))?;
                validated.push(SessionRoot {
                    path: safe_dir,
                    provider: None,
                });
            }
            validated
        } else {
            default_session_roots()
                .into_iter()
                .filter_map(|sr| {
                    policy
                        .validate_path(&sr.path)
                        .ok()
                        .map(|safe_path| SessionRoot {
                            path: safe_path,
                            provider: sr.provider,
                        })
                })
                .collect()
        };

        if scoped_roots.is_empty() {
            return Err(
                "LOCAL_ROOT_DENIED: local.sessions has no session roots within configured allow_local_roots"
                    .to_string(),
            );
        }

        let cfg = SessionSearchConfig {
            roots: Some(scoped_roots),
            limit,
            ..SessionSearchConfig::default()
        };
        let report = tokio::task::spawn_blocking(move || search_sessions(&query, &cfg))
            .await
            .map_err(|e| format!("local session search panicked: {e}"))?
            .map_err(|e| map_local_err(e, None, "local.sessions"))?;
        return to_json(&report);
    }

    let mode = match opt_str(args, "mode")
        .unwrap_or("hybrid")
        .to_ascii_lowercase()
        .as_str()
    {
        "fuzzy" | "fuzzy_path" => LocalSearchMode::FuzzyPath,
        "bm25" | "content" | "content_bm25" => LocalSearchMode::ContentBm25,
        "hybrid" => LocalSearchMode::Hybrid,
        other => {
            return Err(format!(
                "unsupported local search mode '{other}': expected fuzzy, bm25, or hybrid"
            ));
        }
    };

    let target_roots: Vec<PathBuf> = args
        .get("roots")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| allow_local_roots.to_vec());

    let engine = LocalSearchEngine::new(LocalSearchConfig {
        allow_local_roots: allow_local_roots.to_vec(),
        limit,
        ..LocalSearchConfig::default()
    });
    let res = engine
        .search(&target_roots, &query, mode)
        .await
        .map_err(|e| map_local_err(e, None, "local"))?;
    to_json(&res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::Result as CoreResult;
    use bs_core::traits::{
        ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher,
        SearchProvider, SearchResult,
    };
    use serde_json::json;
    use std::sync::Mutex;

    struct RecordingFetcher {
        urls: Arc<Mutex<Vec<String>>>,
        responder: fn(&str) -> (u16, String),
    }

    #[async_trait]
    impl Fetcher for RecordingFetcher {
        async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
            self.urls.lock().expect("lock").push(req.url.clone());
            let (status, body) = (self.responder)(&req.url);
            Ok(FetchResponse {
                url: req.url,
                status,
                headers: vec![("content-type".to_string(), "application/json".to_string())],
                body: body.into_bytes().into(),
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                title: None,
                text: None,
                elapsed_ms: 0,
            })
        }
    }

    struct EmptySearch;

    #[async_trait]
    impl SearchProvider for EmptySearch {
        fn name(&self) -> &'static str {
            "empty"
        }

        async fn search(&self, _query: &str, _limit: usize) -> CoreResult<SearchResult> {
            Ok(SearchResult::default())
        }
    }

    struct EmptyExtractor;

    impl Extractor for EmptyExtractor {
        fn extract_into(
            &self,
            _: &[u8],
            opts: &ExtractOptions,
            _: &mut String,
        ) -> CoreResult<ExtractedPage> {
            Ok(ExtractedPage {
                url: opts.base_url.clone(),
                title: String::new(),
                text: String::new(),
                link_count: 0,
            })
        }
    }

    fn make_services(fetcher: Arc<dyn Fetcher>) -> McpServices {
        McpServices {
            fetcher,
            search: Arc::new(EmptySearch),
            extractor: Arc::new(EmptyExtractor),
            challenge_solver: None,
            cdp_bridge: None,
        }
    }

    #[tokio::test]
    async fn reddit_limit_zero_short_circuits_without_fetching() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        for case in [
            json!({"query": "rust", "limit": 0}),
            json!({"subreddit": "rust", "limit": 0}),
            json!({"action": "user_posts", "query": "spez", "limit": 0}),
            json!({"action": "user_comments", "query": "spez", "limit": 0}),
        ] {
            let args = case.as_object().expect("object");
            let out = run_reddit(args, &services).await.expect("should succeed");
            let parsed: Value = serde_json::from_str(&out).expect("valid json");
            assert_eq!(parsed["items"], json!([]));
            assert_eq!(parsed["elapsed_ms"], json!(0));
        }
        assert!(
            urls.lock().expect("lock").is_empty(),
            "limit == 0 must not hit upstream endpoints"
        );
    }

    #[tokio::test]
    async fn reddit_empty_query_with_subreddit_routes_to_listing() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |url| {
                if url.contains("arctic-shift.photon-reddit.com/api/posts/search") {
                    (
                        200,
                        r#"{"data":[
                            {
                                "id": "abc123",
                                "title": "Weekly release thread",
                                "subreddit": "rust",
                                "author": "alice",
                                "score": 42,
                                "upvote_ratio": 0.95,
                                "num_comments": 7,
                                "permalink": "/r/rust/comments/abc123/weekly_release_thread/",
                                "url": "https://www.reddit.com/r/rust/comments/abc123/weekly_release_thread/",
                                "selftext": "Share your crates.",
                                "created_utc": 1700000000.0
                            }
                        ]}"#
                        .to_string(),
                    )
                } else {
                    (404, "{}".to_string())
                }
            },
        });
        let services = make_services(fetcher);

        let args = json!({"subreddit": "r/rust", "query": "", "limit": 2});
        let out = run_reddit(args.as_object().expect("object"), &services)
            .await
            .expect("empty query with subreddit should succeed");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(parsed["query"], json!("r/rust"));
        let items = parsed["items"].as_array().expect("items array");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["title"], json!("Weekly release thread"));

        let recorded = urls.lock().expect("lock");
        assert_eq!(recorded.len(), 1);
        assert!(recorded[0].contains("subreddit=rust"));
        assert!(recorded[0].contains("limit=2"));
        assert!(!recorded[0].contains("query="));
    }

    #[test]
    fn intent_text_only_omits_empty_url_and_snippet() {
        let mut payload = json!({
            "query": "note taking",
            "items": [
                {
                    "kind": "alternative",
                    "source": "reddit/r/selfhosted",
                    "title": "Empty fields item",
                    "url": "",
                    "snippet": "",
                    "engagement": 10,
                    "comments": 2
                },
                {
                    "kind": "how_to",
                    "source": "hackernews",
                    "title": "Non-empty fields item",
                    "url": "https://news.ycombinator.com/item?id=1",
                    "snippet": "Try Obsidian",
                    "engagement": 5,
                    "comments": 1
                }
            ]
        });

        strip_empty_intent_fields(&mut payload);

        let first = payload["items"][0].as_object().expect("obj");
        assert!(!first.contains_key("url"));
        assert!(!first.contains_key("snippet"));
        assert_eq!(first["title"], json!("Empty fields item"));

        let second = payload["items"][1].as_object().expect("obj");
        assert_eq!(
            second.get("url"),
            Some(&json!("https://news.ycombinator.com/item?id=1"))
        );
        assert_eq!(second.get("snippet"), Some(&json!("Try Obsidian")));
    }

    #[tokio::test]
    async fn domain_tools_limit_zero_short_circuits_without_fetching() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let r = run_news(
            json!({"query": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("news limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_youtube(
            json!({"query": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("youtube limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_youtube(
            json!({"channel_id": "UC123", "limit": 0})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect("youtube channel_id limit 0");
        assert_eq!(serde_json::from_str::<Value>(&r).unwrap(), json!([]));

        let r = run_doomscroll(
            json!({"topic": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("doomscroll limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_intent(
            json!({"topic": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("intent limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_media(
            json!({"query": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("media limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_papers(
            json!({"query": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("papers limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_startups(
            json!({"query": "rust", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("startups limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_maps(
            json!({"query": "coffee", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("maps limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_social(
            json!({"platform": "x", "query": "rust", "limit": 0})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect("social limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        let r = run_git(
            json!({"action": "search", "query": "rust", "limit": 0})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect("git search limit 0");
        assert_eq!(
            serde_json::from_str::<Value>(&r).unwrap()["items"],
            json!([])
        );

        assert!(
            urls.lock().expect("lock").is_empty(),
            "limit == 0 must not hit upstream endpoints"
        );
    }

    #[tokio::test]
    async fn youtube_unknown_action_errors_and_media_sidecar_returns_status() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let err = run_youtube(
            json!({"action": "bogus", "query": "rust"})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect_err("unknown action should error");
        assert!(err.contains("unsupported youtube action"));

        let out = run_youtube(
            json!({"action": "media_sidecar", "query": "https://youtu.be/dQw4w9WgXcQ"})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect("media_sidecar action should return status payload");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        assert!(matches!(
            parsed["media_sidecar"].as_str(),
            Some("available" | "unavailable")
        ));
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn maps_validates_coords_and_preset_before_fetching() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        for bad in [
            json!({"lat": 37.7}),
            json!({"lon": -122.4}),
            json!({"lat": 95.0, "lon": 0.0}),
            json!({"lat": 0.0, "lon": -200.0}),
            json!({"preset": "bogus-preset", "city": "Berlin"}),
        ] {
            let err = run_maps(bad.as_object().unwrap(), &services)
                .await
                .expect_err(&format!("expected maps error for {bad}"));
            assert!(
                err.contains("lat") || err.contains("lon") || err.contains("preset"),
                "unexpected error: {err}"
            );
        }
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn doomscroll_intent_papers_startups_reddit_validate_enums() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        assert!(
            run_doomscroll(
                json!({"topic": "rust", "platforms": ["bogus"]})
                    .as_object()
                    .unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(
            run_intent(
                json!({"topic": "rust", "kind": "bogus"})
                    .as_object()
                    .unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(
            run_papers(
                json!({"query": "llm", "sources": ["bogus"]})
                    .as_object()
                    .unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(
            run_startups(
                json!({"query": "ai", "mode": "bogus"}).as_object().unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(
            run_reddit(
                json!({"query": "rust", "sort": "bogus"})
                    .as_object()
                    .unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(
            run_reddit(
                json!({"query": "rust", "time": "decade"})
                    .as_object()
                    .unwrap(),
                &services
            )
            .await
            .is_err()
        );
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn design_breakpoints_patterns_and_lint_run_offline() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let bps = run_design(
            json!({"breakpoints": true}).as_object().unwrap(),
            &services,
            &[],
        )
        .await
        .expect("breakpoints");
        assert!(serde_json::from_str::<Value>(&bps).unwrap().is_array());

        let pats = run_design(
            json!({"patterns": "modal"}).as_object().unwrap(),
            &services,
            &[],
        )
        .await
        .expect("patterns");
        assert!(serde_json::from_str::<Value>(&pats).unwrap().is_array());

        let lint = run_design(
            json!({"lint": "# Design\nColors:\n- background: #ffffff\n- text: #111111\n"})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect("lint");
        let parsed: Value = serde_json::from_str(&lint).unwrap();
        assert!(parsed.get("score").is_some());
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn local_git_and_design_lint_fail_closed_with_empty_allow_roots() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let local_err = run_local(json!({"query": "secret"}).as_object().unwrap(), &[])
            .await
            .expect_err("local must fail closed when allow_local_roots is empty");
        assert!(local_err.contains("LOCAL_ROOT_DENIED"));

        let subpath_err = run_git(
            json!({"action": "ingest", "target": "owner/repo", "subpath": "../etc/passwd"})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect_err("git subpath traversal must be rejected");
        assert!(subpath_err.contains("LOCAL_ROOT_DENIED"));

        let lint_err = run_design(
            json!({"lint": "DESIGN.md"}).as_object().unwrap(),
            &services,
            &[],
        )
        .await
        .expect_err("design.lint local file must fail closed when allow_local_roots is empty");
        assert!(lint_err.contains("LOCAL_ROOT_DENIED"));

        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn reddit_rejects_non_reddit_urls_with_invalid_url() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        for bad in [
            "https://example.com/r/rust/comments/abc/title/",
            "https://evilreddit.com/r/rust/",
            "http://127.0.0.1/r/rust/",
        ] {
            let err = run_reddit(json!({"url": bad}).as_object().unwrap(), &services)
                .await
                .expect_err("non-reddit URL must be rejected");
            assert!(
                err.contains("INVALID_URL"),
                "expected INVALID_URL for {bad}, got {err}"
            );
        }
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn youtube_rejects_non_youtube_urls_and_strips_cli_flag_warnings() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        for bad in [
            "https://example.com/watch?v=dQw4w9WgXcQ",
            "https://evilyoutube.com/watch?v=dQw4w9WgXcQ",
            "http://127.0.0.1/watch?v=dQw4w9WgXcQ",
        ] {
            let err = run_youtube(json!({"url": bad}).as_object().unwrap(), &services)
                .await
                .expect_err("non-youtube URL must be rejected");
            assert!(
                err.contains("INVALID_URL"),
                "expected INVALID_URL for {bad}, got {err}"
            );
        }
        assert!(urls.lock().expect("lock").is_empty());

        let mut warnings = vec![
            "Use --stt-sidecar for local transcription".to_string(),
            "Pass --media-sidecar to enable media".to_string(),
            "Pass --oauth-token for authenticated doomscroll".to_string(),
            "Regular rate limit notice".to_string(),
        ];
        strip_cli_flag_warnings(&mut warnings);
        assert_eq!(warnings, vec!["Regular rate limit notice"]);
    }

    #[tokio::test]
    async fn git_and_audit_reject_invalid_param_types_and_values() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let git_err = run_git(
            json!({"action": "ingest", "target": "owner/repo", "reverse": "yes"})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect_err("non-bool reverse must fail");
        assert!(git_err.contains("INVALID_ARGS"));

        let fmt_err = run_audit(
            json!({"url": "https://example.com", "format": "xml"})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect_err("invalid audit format must fail");
        assert!(fmt_err.contains("INVALID_ARGS"));

        let mgp_err = run_audit(
            json!({"url": "https://example.com", "max_graph_pages": -1})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect_err("negative max_graph_pages must fail");
        assert!(mgp_err.contains("invalid limit"));
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn git_awesome_truncates_entries_to_limit() {
        fn awesome_responder(_url: &str) -> (u16, String) {
            (
                200,
                json!({
                    "items": [
                        {"full_name": "org/alpha", "html_url": "https://github.com/org/alpha", "description": "alpha", "language": "Rust"},
                        {"full_name": "org/beta", "html_url": "https://github.com/org/beta", "description": "beta", "language": "Rust"},
                        {"full_name": "org/gamma", "html_url": "https://github.com/org/gamma", "description": "gamma", "language": "Rust"}
                    ]
                })
                .to_string(),
            )
        }
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: awesome_responder,
        });
        let services = make_services(fetcher);

        let out = run_git(
            json!({"action": "awesome", "query": "rust", "limit": 2})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect("awesome search succeeds");
        let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
        let entries = parsed["entries"].as_array().expect("entries array");
        assert_eq!(entries.len(), 2, "expected exactly 2 truncated entries");
    }

    #[tokio::test]
    async fn news_recency_params_wired_without_fallback_warning() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, json!({"hits": []}).to_string()),
        });
        let services = make_services(fetcher);

        let out = run_news(
            json!({
                "query": "rust",
                "sources": ["hn"],
                "window": "7d",
                "days": 7,
                "since": "2026-01-01",
                "until": "2026-01-07",
                "limit": 5
            })
            .as_object()
            .unwrap(),
            &services,
        )
        .await
        .expect("news recency succeeds");
        let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
        let warnings = parsed["warnings"].as_array().cloned().unwrap_or_default();
        assert!(
            !warnings
                .iter()
                .any(|w| w.to_string().contains("not applied by upstream")),
            "unexpected diagnostic-only fallback warning: {warnings:?}"
        );
    }

    #[tokio::test]
    async fn papers_accepts_pubmed_biorxiv_medrxiv_and_clinicaltrials() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| {
                (
                    200,
                    json!({"esearchresult": {"idlist": []}, "collection": [], "studies": []})
                        .to_string(),
                )
            },
        });
        let services = make_services(fetcher);

        for src in ["pubmed", "biorxiv", "medrxiv", "clinicaltrials"] {
            let out = run_papers(
                json!({"query": "mrna", "sources": [src], "limit": 2})
                    .as_object()
                    .unwrap(),
                &services,
            )
            .await
            .unwrap_or_else(|e| panic!("papers source '{src}' should be accepted: {e}"));
            let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
            assert!(parsed["items"].is_array());
        }
    }
}
