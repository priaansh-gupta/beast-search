#![forbid(unsafe_code)]
//! CLI command handlers for `bs-social`, `bs-dev`, and `bs-local`.

use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
use bs_core::traits::Fetcher;
use bs_dev::{
    AuditRequest, DesignRequest, DevService, EcosystemKind, EcosystemSearchRequest,
    RepoDiagramRequest, RepoIngestRequest, RepoWikiRequest, cro_checklist, evaluate_cro,
};
use bs_local::{
    LocalSearchConfig, LocalSearchEngine, LocalSearchMode, LocalWatcher, SecurityPolicy,
    SessionSearchConfig, search_sessions,
};
use bs_mcp::{
    PageCache,
    batch::{parse_batch_request, run_batch_with_roots},
    tools::McpServices,
};
use bs_social::{
    AuthFallbackConfig, DoomscrollPlatform, DoomscrollQuery, IntentKind, IntentQuery, MapBackend,
    MapsQuery, MediaKind, MediaQuery, MediaSource, NewsQuery, NewsSource, PaperQuery, PaperSource,
    PatentQuery, PlatformDiagnostic, PlatformKind, PlatformQuery, RedditSearchQuery, RedditSort,
    RedditTime, SocialService, StartupQuery, detect_country_code,
};
use serde::Serialize;

use crate::config::BsConfig;
use crate::resolve::{
    normalize_x_target, resolve_git_target, resolve_reddit_target, resolve_target_url,
};
use crate::wire::build_services;

fn parse_cookie_file_contents(raw: &str) -> Vec<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[')
        && let Ok(serde_json::Value::Array(arr)) = serde_json::from_str(trimmed)
    {
        return arr
            .into_iter()
            .filter_map(|item| {
                let name = item.get("name")?.as_str()?.trim();
                let value = item.get("value")?.as_str()?.trim();
                (!name.is_empty()).then(|| (name.to_string(), value.to_string()))
            })
            .collect();
    }
    if trimmed.starts_with('{')
        && let Ok(serde_json::Value::Object(map)) = serde_json::from_str(trimmed)
    {
        return map
            .into_iter()
            .filter_map(|(k, v)| {
                let val = v.as_str()?;
                (!k.trim().is_empty()).then(|| (k.trim().to_string(), val.to_string()))
            })
            .collect();
    }
    let mut cookies = Vec::new();
    let has_tabs = trimmed
        .lines()
        .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#') && l.contains('\t'));
    if has_tabs {
        for line in trimmed.lines() {
            let line = line.trim();
            if line.is_empty() || (line.starts_with('#') && !line.starts_with("#HttpOnly_")) {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 7 && !cols[5].trim().is_empty() {
                cookies.push((cols[5].trim().to_string(), cols[6].trim().to_string()));
            }
        }
        return cookies;
    }
    for pair in trimmed.split(';') {
        if let Some((k, v)) = pair.split_once('=') {
            let k = k.trim();
            if !k.is_empty() {
                cookies.push((k.to_string(), v.trim().to_string()));
            }
        }
    }
    cookies
}

/// Builds an [`AuthFallbackConfig`] from explicit CLI flags, falling back to
/// `BS_COOKIES_FILE` and `BS_CDP_URL` environment variables.
pub fn build_auth_fallback(
    cookie_file: Option<&Path>,
    cdp_url: Option<String>,
) -> Result<AuthFallbackConfig> {
    let env_cookie_file = std::env::var_os("BS_COOKIES_FILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let effective_cookie_file = cookie_file.map(Path::to_path_buf).or(env_cookie_file);
    let cookies = if let Some(path) = effective_cookie_file {
        let raw = std::fs::read_to_string(&path).map_err(|e| {
            BeastError::Config(format!(
                "failed to read --cookie-file {}: {e}",
                path.display()
            ))
        })?;
        parse_cookie_file_contents(&raw)
    } else {
        Vec::new()
    };

    let cdp_endpoint = cdp_url.or_else(|| {
        std::env::var("BS_CDP_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    });

    Ok(AuthFallbackConfig {
        cookies,
        cdp_endpoint,
    })
}

fn format_diagnostic(d: &PlatformDiagnostic) -> String {
    match d {
        PlatformDiagnostic::AuthRequired { platform, hint } => {
            format!("warn [{platform}] auth_required: {hint}")
        }
        PlatformDiagnostic::SchemaChanged { platform, detail } => {
            format!("warn [{platform}] schema_changed: {detail}")
        }
        PlatformDiagnostic::RateLimited {
            platform,
            retry_after_secs,
        } => match retry_after_secs {
            Some(s) => format!("warn [{platform}] rate_limited (retry after {s}s)"),
            None => format!("warn [{platform}] rate_limited"),
        },
        PlatformDiagnostic::CdpRequired { platform, hint } => {
            format!("warn [{platform}] cdp_required: {hint}")
        }
        PlatformDiagnostic::SourceError { platform, detail } => {
            format!("warn [{platform}] {detail}")
        }
    }
}

fn print_social_response<T: Serialize>(
    value: &T,
    as_json: bool,
    lines: &[String],
    warnings: &[PlatformDiagnostic],
) {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_default()
        );
        return;
    }
    for w in warnings {
        eprintln!("{}", format_diagnostic(w));
    }
    if !lines.is_empty() {
        println!("{}", lines.join("\n"));
    }
}

fn print_json_or_pretty<T: Serialize>(value: &T, as_json: bool, summary: &str) {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_default()
        );
    } else {
        println!("{summary}");
    }
}

fn social_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::ExtractionFailed(err.to_string())
}

fn local_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::Config(err.to_string())
}

/// Executes `bs news`.
pub async fn run_news(
    query: String,
    sources: Vec<String>,
    feed_urls: Vec<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    run_news_with_options(
        query, sources, feed_urls, None, None, None, None, false, limit, as_json,
    )
    .await
}

/// Executes `bs news` with optional Google News country/topic, Forex Factory currency/impact, and local country.
#[allow(clippy::too_many_arguments)]
pub async fn run_news_with_options(
    query: String,
    sources: Vec<String>,
    feed_urls: Vec<String>,
    country: Option<String>,
    topic: Option<String>,
    currency: Option<String>,
    impact: Option<String>,
    local: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher.clone());
    let effective_country = if let Some(cc) = country {
        Some(cc.trim().to_ascii_uppercase())
    } else if local {
        Some(detect_country_code(svc.fetcher.as_ref()).await)
    } else {
        None
    };
    let parsed_sources: Vec<NewsSource> = sources
        .iter()
        .filter_map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "hn" | "hackernews" | "hacker_news" => Some(NewsSource::HackerNews),
            "lobsters" => Some(NewsSource::Lobsters),
            "producthunt" | "product_hunt" | "ph" => Some(NewsSource::ProductHunt),
            "devto" | "dev.to" => Some(NewsSource::DevTo),
            "hashnode" => Some(NewsSource::Hashnode),
            "google" | "googlenews" | "google_news" | "gnews" => Some(NewsSource::GoogleNews),
            "forexfactory" | "forex_factory" | "ff" | "forex" | "fx" => {
                Some(NewsSource::ForexFactory)
            }
            _ => None,
        })
        .collect();
    let res = social
        .news(NewsQuery {
            query,
            sources: parsed_sources,
            feed_urls,
            country: effective_country,
            topic: topic.map(|t| t.trim().to_ascii_lowercase()),
            currency: currency.map(|c| c.trim().to_ascii_uppercase()),
            impact: impact.map(|i| i.trim().to_string()),
            limit,
        })
        .await
        .map_err(social_err)?;
    let mut lines = Vec::with_capacity(res.items.len());
    for (idx, item) in res.items.iter().enumerate() {
        lines.push(format!(
            "{}. [{}] {} ({})",
            idx + 1,
            item.source,
            item.title,
            item.url
        ));
    }
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs reddit`.
#[allow(clippy::too_many_arguments)]
pub async fn run_reddit(
    query: String,
    subreddit: Option<String>,
    thread: bool,
    sort: String,
    time: String,
    limit: usize,
    oauth_token: Option<String>,
    as_json: bool,
) -> Result<()> {
    let auth = build_auth_fallback(None, None)?;
    run_reddit_with_auth(
        query,
        subreddit,
        thread,
        false,
        false,
        false,
        false,
        sort,
        time,
        limit,
        oauth_token,
        auth,
        as_json,
    )
    .await
}

/// Executes `bs reddit` with explicit [`AuthFallbackConfig`].
#[allow(clippy::too_many_arguments)]
pub async fn run_reddit_with_auth(
    query: String,
    subreddit: Option<String>,
    thread: bool,
    post: bool,
    user_posts: bool,
    user_comments: bool,
    text_only: bool,
    sort: String,
    time: String,
    limit: usize,
    oauth_token: Option<String>,
    auth: AuthFallbackConfig,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(thread || post)?;
    let social = SocialService::new(svc.fetcher);
    if user_posts {
        let res = social
            .reddit_user_posts(&query, limit, text_only)
            .await
            .map_err(social_err)?;
        let lines: Vec<String> = res
            .items
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "{}. [r/{}] {} (score: {}) {}",
                    i + 1,
                    p.subreddit,
                    p.title,
                    p.score,
                    p.url
                )
            })
            .collect();
        print_social_response(&res, as_json, &lines, &res.warnings);
        return Ok(());
    }
    if user_comments {
        let res = social
            .reddit_user_comments(&query, limit, text_only)
            .await
            .map_err(social_err)?;
        let lines: Vec<String> = res
            .items
            .iter()
            .enumerate()
            .map(|(i, c)| {
                format!(
                    "{}. [u/{}] {} (score: {})",
                    i + 1,
                    c.author,
                    c.body.replace('\n', " "),
                    c.score
                )
            })
            .collect();
        print_social_response(&res, as_json, &lines, &res.warnings);
        return Ok(());
    }
    if post || thread {
        let resolved = resolve_reddit_target(&query, true, svc.search.as_ref()).await?;
        let th = if post {
            social
                .reddit_post(&resolved, 4, limit.max(20), text_only)
                .await
                .map_err(social_err)?
        } else {
            social
                .reddit_thread(&resolved, 4, limit.max(20))
                .await
                .map_err(social_err)?
        };
        let summary = format!(
            "# {}\n{}\n\nComments: {}",
            th.post.title,
            th.post.url,
            th.comments.len()
        );
        print_json_or_pretty(&th, as_json, &summary);
        return Ok(());
    }
    let sort_mode = match sort.trim().to_ascii_lowercase().as_str() {
        "hot" => RedditSort::Hot,
        "new" => RedditSort::New,
        "top" => RedditSort::Top,
        "comments" => RedditSort::Comments,
        _ => RedditSort::Relevance,
    };
    let time_mode = match time.trim().to_ascii_lowercase().as_str() {
        "hour" => RedditTime::Hour,
        "day" => RedditTime::Day,
        "week" => RedditTime::Week,
        "month" => RedditTime::Month,
        "year" => RedditTime::Year,
        _ => RedditTime::All,
    };
    let res = social
        .reddit(RedditSearchQuery {
            query,
            subreddit,
            sort: sort_mode,
            time: time_mode,
            limit,
            auth,
            oauth_token,
            text_only,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "{}. [r/{}] {} (score: {}) {}",
                i + 1,
                p.subreddit,
                p.title,
                p.score,
                p.url
            )
        })
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs youtube`.
pub async fn run_youtube(
    query: String,
    transcript: bool,
    rss: bool,
    lang: Option<String>,
    quote: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    if transcript {
        let tr = social
            .youtube_transcript(&query, lang.as_deref(), quote.as_deref())
            .await
            .map_err(social_err)?;
        let summary = tr
            .segments
            .iter()
            .map(|s| format!("[{:.1}s] {}", s.start_secs, s.text))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&tr, as_json, &summary);
        return Ok(());
    }
    if rss {
        let videos = social
            .youtube_channel_rss(&query, limit)
            .await
            .map_err(social_err)?;
        let summary = videos
            .iter()
            .enumerate()
            .map(|(i, v)| format!("{}. {} ({})", i + 1, v.title, v.url))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&videos, as_json, &summary);
        return Ok(());
    }
    let res = social.youtube(&query, limit).await.map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{}. {} ({})", i + 1, v.title, v.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs doomscroll`.
pub async fn run_doomscroll(
    topic: String,
    platforms: Vec<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let auth = build_auth_fallback(None, None)?;
    run_doomscroll_with_auth(topic, platforms, limit, auth, as_json).await
}

/// Executes `bs doomscroll` with explicit [`AuthFallbackConfig`].
pub async fn run_doomscroll_with_auth(
    topic: String,
    platforms: Vec<String>,
    limit: usize,
    auth: AuthFallbackConfig,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let parsed: Vec<DoomscrollPlatform> = platforms
        .iter()
        .filter_map(|p| match p.trim().to_ascii_lowercase().as_str() {
            "reddit" => Some(DoomscrollPlatform::Reddit),
            "news" => Some(DoomscrollPlatform::News),
            "youtube" | "yt" => Some(DoomscrollPlatform::YouTube),
            "github" | "gh" => Some(DoomscrollPlatform::GitHub),
            "x" | "twitter" => Some(DoomscrollPlatform::X),
            _ => None,
        })
        .collect();
    let res = social
        .doomscroll(DoomscrollQuery {
            topic,
            platforms: parsed,
            limit,
            auth,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "{}. [{}] {} (velocity: {:.1}) {}",
                i + 1,
                t.platform,
                t.title,
                t.velocity_score,
                t.url
            )
        })
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs intent`.
pub async fn run_intent(
    topic: String,
    kind: Option<String>,
    days: Option<u64>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let parsed_kind = kind
        .as_deref()
        .and_then(|k| match k.trim().to_ascii_lowercase().as_str() {
            "alternative" | "alternatives" => Some(IntentKind::Alternative),
            "pain" | "pain_point" | "painpoint" => Some(IntentKind::PainPoint),
            "howto" | "how_to" => Some(IntentKind::HowTo),
            "comparison" | "vs" => Some(IntentKind::Comparison),
            _ => None,
        });
    let res = social
        .intent(IntentQuery {
            topic,
            kind: parsed_kind,
            limit,
            days,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| format!("{}. [{:?}] {} ({})", i + 1, it.kind, it.title, it.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs media`.
pub async fn run_media(
    query: String,
    kind: String,
    sources: Vec<String>,
    license: Option<String>,
    category: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let parsed_kind = match kind.trim().to_ascii_lowercase().as_str() {
        "image" | "images" => MediaKind::Image,
        "audio" | "sfx" => MediaKind::Audio,
        "video" | "videos" => MediaKind::Video,
        "icon" | "icons" | "svg" => MediaKind::Icon,
        _ => MediaKind::All,
    };
    let parsed_sources: Vec<MediaSource> = sources
        .iter()
        .filter_map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "openverse" => Some(MediaSource::Openverse),
            "wikimedia" | "commons" | "wikimedia_commons" => Some(MediaSource::WikimediaCommons),
            "archive" | "ia" | "internet_archive" => Some(MediaSource::InternetArchive),
            "iconify" | "icons" => Some(MediaSource::Iconify),
            _ => None,
        })
        .collect();
    let res = social
        .media(MediaQuery {
            query,
            kind: parsed_kind,
            sources: parsed_sources,
            license,
            category,
            limit,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, m)| format!("{}. [{}] {} ({})", i + 1, m.media_type, m.title, m.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs papers`.
pub async fn run_papers(
    query: String,
    sources: Vec<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let parsed_sources: Vec<PaperSource> = sources
        .iter()
        .filter_map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "arxiv" => Some(PaperSource::Arxiv),
            "openalex" => Some(PaperSource::OpenAlex),
            "semanticscholar" | "semantic_scholar" | "s2" => Some(PaperSource::SemanticScholar),
            "europepmc" | "europe_pmc" | "pmc" => Some(PaperSource::EuropePmc),
            _ => None,
        })
        .collect();
    let res = social
        .papers(PaperQuery {
            query,
            sources: parsed_sources,
            limit,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}. [{:?}] {} ({})", i + 1, p.source, p.title, p.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs patents`.
pub async fn run_patents(query: String, limit: usize, as_json: bool) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let res = social
        .patents(PatentQuery { query, limit })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let assignee = p.assignee.as_deref().unwrap_or("");
            let date = p
                .pub_date
                .as_deref()
                .or(p.filing_date.as_deref())
                .unwrap_or("");
            let id = if p.patent_id.is_empty() {
                p.source.as_str()
            } else {
                p.patent_id.as_str()
            };
            if !assignee.is_empty() || !date.is_empty() {
                format!(
                    "{}. [{}] {} — {} ({}) {}",
                    i + 1,
                    id,
                    p.title,
                    assignee,
                    date,
                    p.url
                )
            } else {
                format!("{}. [{}] {} ({})", i + 1, id, p.title, p.url)
            }
        })
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs startups`.
pub async fn run_startups(
    query: String,
    batch: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let res = social
        .startups(StartupQuery {
            query,
            batch,
            directories: Vec::new(),
            limit,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{}. [{:?}] {} ({})", i + 1, s.directory, s.name, s.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs maps`.
pub async fn run_maps(
    query: String,
    osm: bool,
    google: bool,
    overpass_ql: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let auth = build_auth_fallback(None, None)?;
    run_maps_with_auth(query, osm, google, overpass_ql, limit, auth, as_json).await
}

/// Executes `bs maps` with explicit [`AuthFallbackConfig`].
pub async fn run_maps_with_auth(
    query: String,
    osm: bool,
    google: bool,
    overpass_ql: Option<String>,
    limit: usize,
    auth: AuthFallbackConfig,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let backend = if google && !osm {
        MapBackend::GoogleMaps
    } else {
        MapBackend::Osm
    };
    let res = social
        .maps(MapsQuery {
            query,
            backend,
            overpass_ql,
            limit,
            auth,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, m)| {
            format!(
                "{}. {} ({}, {})",
                i + 1,
                m.name,
                m.address.as_deref().unwrap_or(""),
                m.url
            )
        })
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs x`, `bs linkedin`, `bs insta`, or `bs tiktok`.
pub async fn run_platform(
    platform: PlatformKind,
    query: String,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let auth = build_auth_fallback(None, None)?;
    run_platform_with_auth(platform, query, limit, false, auth, as_json).await
}

/// Executes `bs x`, `bs linkedin`, `bs insta`, or `bs tiktok` with explicit [`AuthFallbackConfig`].
pub async fn run_platform_with_auth(
    platform: PlatformKind,
    query: String,
    limit: usize,
    text_only: bool,
    auth: AuthFallbackConfig,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let effective_query = if platform == PlatformKind::X {
        normalize_x_target(&query)
    } else {
        query
    };
    let res = social
        .platform(PlatformQuery {
            platform,
            query: effective_query,
            limit,
            auth,
            text_only,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}. {} — {} ({})", i + 1, p.title, p.snippet, p.url))
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs git`.
#[allow(clippy::too_many_arguments)]
pub async fn run_git(
    target: String,
    ingest: bool,
    compress: bool,
    diagram: bool,
    wiki: bool,
    search: Option<String>,
    awesome: bool,
    branch: Option<String>,
    subpath: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let need_search = !awesome && search.is_none();
    let svc = build_services(need_search)?;
    let dev = DevService::new(svc.fetcher);

    if awesome {
        let res = dev.search_awesome(&target, None).await?;
        let summary = res
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| format!("{}. {} — {} ({})", i + 1, e.name, e.description, e.url))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&res, as_json, &summary);
        return Ok(());
    }

    if let Some(eco) = search {
        let kind = match eco.trim().to_ascii_lowercase().as_str() {
            "crates" | "crates.io" | "cargo" => EcosystemKind::Crates,
            "npm" => EcosystemKind::Npm,
            "pypi" | "pip" => EcosystemKind::Pypi,
            _ => EcosystemKind::Github,
        };
        let mut req = EcosystemSearchRequest::new(kind, &target);
        req.limit = limit;
        let res = dev.search_ecosystem(&req).await?;
        let summary = res
            .items
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}. {} — {} ({})", i + 1, p.name, p.description, p.url))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&res, as_json, &summary);
        return Ok(());
    }

    let resolved_target = resolve_git_target(&target, svc.search.as_ref()).await?;

    if diagram {
        let res = dev
            .diagram_repo(&RepoDiagramRequest {
                target: resolved_target,
                branch,
                subpath,
            })
            .await?;
        print_json_or_pretty(&res, as_json, &res.mermaid);
        return Ok(());
    }

    if wiki {
        let res = dev
            .wiki_repo(&RepoWikiRequest {
                target: resolved_target,
                branch,
                subpath,
            })
            .await?;
        print_json_or_pretty(&res, as_json, &res.llms_txt);
        return Ok(());
    }

    let _ = ingest;
    let mut req = RepoIngestRequest::new(resolved_target);
    req.branch = branch;
    req.subpath = subpath;
    req.compress = compress;
    let digest = dev.ingest_repo(&req).await?;
    let summary = format!(
        "{}\n\n{}\n\n{}",
        digest.summary, digest.tree, digest.content
    );
    print_json_or_pretty(&digest, as_json, &summary);
    Ok(())
}

/// Executes `bs design <url>`.
pub async fn run_design(
    url: String,
    cdp_url: Option<String>,
    width: u32,
    height: u32,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(true)?;
    let resolved_url = resolve_target_url(&url, svc.search.as_ref()).await?;
    let dev = DevService::new(svc.fetcher);
    let mut req = DesignRequest::new(resolved_url);
    req.cdp_url = cdp_url;
    req.viewport_width = width;
    req.viewport_height = height;
    let spec = dev.extract_design(&req).await?;
    print_json_or_pretty(&spec, as_json, &spec.design_md);
    Ok(())
}

/// Executes `bs audit <url>` (alias `seo`).
pub async fn run_audit(
    url: String,
    keywords: bool,
    cro: bool,
    max_graph_pages: usize,
    graph_db: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    if cro && url.eq_ignore_ascii_case("checklist") {
        let list = cro_checklist(None);
        let summary = list
            .iter()
            .map(|e| format!("- {} ({}): {}", e.framework, e.expert, e.core_principle))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&list, as_json, &summary);
        return Ok(());
    }
    let svc = build_services(true)?;
    let resolved_url = resolve_target_url(&url, svc.search.as_ref()).await?;
    if cro {
        let fetch_req = bs_core::traits::FetchRequest {
            url: resolved_url.clone(),
            method: bs_core::traits::HttpMethod::Get,
            ..Default::default()
        };
        let resp = svc.fetcher.fetch(fetch_req).await?;
        let html = String::from_utf8_lossy(&resp.body);
        let report = evaluate_cro(&html, &resolved_url);
        let summary = format!(
            "CRO Audit: {} ({}/{} frameworks with signals)\n{}",
            report.url,
            report.frameworks_with_signals,
            report.total_frameworks,
            report
                .findings
                .iter()
                .map(|f| format!(
                    "- [{}] {} ({}): {}",
                    if f.signals_detected { "PASS" } else { "MISS" },
                    f.framework,
                    f.expert,
                    f.recommendations.first().map(String::as_str).unwrap_or("")
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
    let dev = DevService::new(svc.fetcher);
    let mut req = AuditRequest::new(resolved_url);
    req.max_graph_pages = max_graph_pages;
    req.graph_db_path = graph_db;
    let report = dev.audit_site(&req).await?;
    if keywords && !as_json {
        println!("{}", report.aeo.keywords.join(", "));
        return Ok(());
    }
    let summary = format!(
        "Score: {}/100 (critical: {}, warning: {}, notice: {})\nKeywords: {}",
        report.score,
        report.critical_count,
        report.warning_count,
        report.notice_count,
        report.aeo.keywords.join(", ")
    );
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs local`.
pub async fn run_local(
    query: Option<String>,
    sessions: bool,
    allow_local_roots: Vec<PathBuf>,
    watch: bool,
    mode: String,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if sessions {
        let q = query.unwrap_or_default();
        let report = search_sessions(&q, &SessionSearchConfig::default()).map_err(local_err)?;
        let summary = report
            .results
            .iter()
            .enumerate()
            .map(|(i, h)| {
                format!(
                    "{}. [{}] {} — {}",
                    i + 1,
                    h.provider_id,
                    h.path.display(),
                    h.snippet
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }

    let mut roots = allow_local_roots;
    if roots.is_empty()
        && let Ok(cfg) = BsConfig::load()
    {
        roots = cfg.allow_local_roots;
    }

    if watch {
        let policy = SecurityPolicy::new(roots.clone());
        let (_watcher, mut rx) = LocalWatcher::watch_roots(&roots, &policy).map_err(local_err)?;
        println!("Watching {} root(s); press Ctrl+C to stop...", roots.len());
        loop {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => break,
                ev = rx.recv() => {
                    let Some(ev) = ev else { break };
                    if as_json {
                        println!("{}", serde_json::to_string(&ev).unwrap_or_default());
                    } else {
                        println!("[{:?}] {:?}", ev.kind, ev.paths);
                    }
                }
            }
        }
        return Ok(());
    }

    let q = query.ok_or_else(|| {
        BeastError::Config("bs local requires <query> or --sessions / --watch".into())
    })?;
    let search_mode = match mode.trim().to_ascii_lowercase().as_str() {
        "fuzzy" | "path" => LocalSearchMode::FuzzyPath,
        "bm25" | "content" => LocalSearchMode::ContentBm25,
        _ => LocalSearchMode::Hybrid,
    };
    let engine = LocalSearchEngine::new(LocalSearchConfig {
        allow_local_roots: roots.clone(),
        limit,
        ..Default::default()
    });
    let res = engine
        .search(&roots, &q, search_mode)
        .await
        .map_err(local_err)?;
    let mut lines = Vec::new();
    for h in &res.path_hits {
        lines.push(format!("[path:{}] {}", h.score, h.path.display()));
    }
    for h in &res.content_hits {
        lines.push(format!(
            "[bm25:{:.2}] {} — {}",
            h.score,
            h.path.display(),
            h.snippet
        ));
    }
    for w in &res.warnings {
        eprintln!("warn [local] {w}");
        if lines.is_empty() {
            lines.push(format!("warn [local] {w}"));
        }
    }
    print_json_or_pretty(&res, as_json, &lines.join("\n"));
    Ok(())
}

/// Executes `bs batch` DAG runner from inline JSON or `@path/to/batch.json`.
pub async fn run_batch_cli(
    spec: String,
    compact: bool,
    no_fallbacks: bool,
    as_json: bool,
) -> Result<()> {
    let raw = if let Some(path) = spec.strip_prefix('@') {
        std::fs::read_to_string(path)?
    } else {
        spec
    };
    let mut val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| BeastError::Config(format!("invalid batch JSON: {e}")))?;
    if compact && let Some(obj) = val.as_object_mut() {
        obj.insert("compact".to_string(), serde_json::Value::Bool(true));
    }
    let obj = val
        .as_object()
        .ok_or_else(|| BeastError::Config("batch JSON must be an object with `steps`".into()))?;
    let req = parse_batch_request(obj).map_err(BeastError::Config)?;

    let svc = build_services(true)?;
    let services = McpServices {
        fetcher: svc.fetcher,
        search: svc.search,
        extractor: svc.extractor,
        challenge_solver: svc.challenge_solver,
        cdp_bridge: None,
    };
    let cache = PageCache::new();
    let roots = BsConfig::load()
        .map(|c| c.allow_local_roots)
        .unwrap_or_default();
    let outcome = run_batch_with_roots(req, &services, &cache, no_fallbacks, &roots)
        .await
        .map_err(BeastError::Config)?;

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&outcome).unwrap_or_default()
        );
    } else {
        println!(
            "Batch: {}/{} succeeded, {} failed, {} skipped ({}ms)",
            outcome.succeeded,
            outcome.steps.len(),
            outcome.failed,
            outcome.skipped,
            outcome.total_ms
        );
        for step in &outcome.steps {
            println!(
                "  - {} [{:?}] ({}ms)",
                step.id, step.status, step.elapsed_ms
            );
        }
    }
    Ok(())
}
