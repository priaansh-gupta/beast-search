#![forbid(unsafe_code)]
//! Execution handlers for domain MCP tools (`bs-social`, `bs-dev`, `bs-local`).

use std::path::PathBuf;
use std::sync::Arc;

use bs_dev::{
    AuditRequest, DesignRequest, DevService, EcosystemKind, EcosystemSearchRequest,
    RepoDiagramRequest, RepoIngestRequest, RepoWikiRequest, cro_checklist, evaluate_cro,
};
use bs_local::{
    LocalSearchConfig, LocalSearchEngine, LocalSearchMode, SessionSearchConfig, search_sessions,
};
use bs_social::{
    DoomscrollQuery, IntentQuery, MapsQuery, MediaKind, MediaQuery, MediaSource, NewsQuery,
    NewsSource, PaperQuery, PlatformKind, PlatformQuery, RedditSearchQuery, SocialService,
    StartupQuery,
};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::tools::{DEFAULT_LIMIT, McpServices, parse_number};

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

pub(crate) async fn run_news(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let mut parsed_sources = Vec::new();
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        parsed_sources = arr
            .iter()
            .filter_map(Value::as_str)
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
    q.currency = opt_str(args, "currency").map(|s| s.to_ascii_uppercase());
    q.impact = opt_str(args, "impact").map(str::to_string);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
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
        let res = svc
            .reddit_user_posts(user, limit, text_only)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    if action == "user_comments" {
        let user = req_str(args, "query")?;
        let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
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
        let resolved = if raw_target.starts_with("http://")
            || raw_target.starts_with("https://")
            || raw_target.starts_with("/r/")
        {
            raw_target.to_string()
        } else if raw_target.starts_with("r/") {
            format!("/{raw_target}")
        } else {
            let sq = format!("site:reddit.com {raw_target} comments");
            services
                .search
                .search(&sq, 5)
                .await
                .ok()
                .and_then(|r| {
                    r.hits
                        .iter()
                        .find(|h| h.url.contains("reddit.com/r/") && h.url.contains("/comments/"))
                        .or_else(|| r.hits.first())
                        .map(|h| h.url.clone())
                })
                .unwrap_or_else(|| raw_target.to_string())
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
    let mut q = RedditSearchQuery::new(query);
    q.subreddit = subreddit;
    q.text_only = text_only;
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).min(50);
    let res = svc.reddit(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_youtube(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let media_sidecar = args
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
    }
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    if let Some(video) = opt_str(args, "video").or_else(|| opt_str(args, "url")) {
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
        if media_sidecar {
            transcript
                .warnings
                .retain(|w| !w.contains("--media-sidecar"));
        }
        return to_json(&transcript);
    }
    if let Some(channel_id) = opt_str(args, "channel_id") {
        let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
        let videos = svc
            .youtube_channel_rss(channel_id, limit)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&videos);
    }
    let query = req_str(args, "query")?;
    if bs_social::youtube::extract_post_id(query).is_some() {
        let res = bs_social::youtube::fetch_community_post(Arc::clone(&services.fetcher), query)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    if let Some(vid) = bs_social::youtube::extract_video_id(query) {
        let started = std::time::Instant::now();
        let oembed = bs_social::youtube::fetch_oembed(Arc::clone(&services.fetcher), query)
            .await
            .map_err(|e| e.to_string())?;
        let watch_url = format!("https://www.youtube.com/watch?v={vid}");
        let title = oembed.title.unwrap_or_else(|| vid.clone());
        return to_json(&serde_json::json!({
            "query": query,
            "video_id": vid,
            "title": title,
            "author_name": oembed.author_name,
            "channel": oembed.author_name,
            "url": watch_url,
            "thumbnail_url": oembed.thumbnail_url,
            "elapsed_ms": started.elapsed().as_millis() as u64,
            "warnings": [],
        }));
    }
    let limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let res = svc.youtube(query, limit).await.map_err(|e| e.to_string())?;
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
    q.limit = parse_number(args.get("limit"), 20).clamp(1, 100);
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.doomscroll(q).await.map_err(|e| e.to_string())?;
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
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.intent(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_media(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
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
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    q.text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.media(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_papers(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut q = PaperQuery::new(query);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.papers(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_startups(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut q = StartupQuery::new(query);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.startups(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_maps(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let city = opt_str(args, "city");
    let preset = opt_str(args, "preset");
    let lat = args.get("lat").and_then(Value::as_f64);
    let lon = args.get("lon").and_then(Value::as_f64);
    let fallback_query = match (opt_str(args, "query"), preset, city, lat, lon) {
        (Some(q), _, _, _, _) => q.to_string(),
        (None, Some(p), Some(c), _, _) => format!("{p} in {c}"),
        (None, Some(p), None, Some(la), Some(lo)) => format!("{p} near {la},{lo}"),
        (None, None, Some(c), _, _) => c.to_string(),
        (None, None, None, Some(la), Some(lo)) => format!("{la},{lo}"),
        _ => return Err("query, city, preset, or lat/lon must be provided".to_string()),
    };
    let mut q = MapsQuery::new(fallback_query);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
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
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.platform(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

async fn resolve_mcp_git_target(raw: &str, services: &McpServices) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || std::path::Path::new(trimmed).exists()
        || (trimmed.split('/').count() == 2 && !trimmed.chars().any(char::is_whitespace))
    {
        return trimmed.to_string();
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
                    return format!("{owner}/{}", repo.trim_end_matches(".git"));
                }
            }
        }
    }
    trimmed.to_string()
}

pub(crate) async fn run_git(
    args: &Map<String, Value>,
    services: &McpServices,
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
            let anatomy = args
                .get("anatomy")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let target = resolve_mcp_git_target(raw_target, services).await;
            let mut req = RepoIngestRequest::new(target);
            req.branch = opt_str(args, "branch").map(str::to_string);
            req.subpath = opt_str(args, "subpath").map(str::to_string);
            req.compress = args
                .get("compress")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let res = if anatomy && std::path::Path::new(raw_target).exists() {
                let local_req = RepoIngestRequest::new(raw_target);
                bs_dev::git::ingest_local_dir(&local_req).map_err(|e| e.to_string())?
            } else {
                svc.ingest_repo(&req).await.map_err(|e| e.to_string())?
            };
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
            let target = resolve_mcp_git_target(raw_target, services).await;
            let req = RepoDiagramRequest {
                target,
                branch: opt_str(args, "branch").map(str::to_string),
                subpath: opt_str(args, "subpath").map(str::to_string),
            };
            let res = svc.diagram_repo(&req).await.map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "wiki" => {
            let raw_target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .or_else(|| opt_str(args, "query"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let target = resolve_mcp_git_target(raw_target, services).await;
            let req = RepoWikiRequest {
                target,
                branch: opt_str(args, "branch").map(str::to_string),
                subpath: opt_str(args, "subpath").map(str::to_string),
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
            let mut req = EcosystemSearchRequest::new(ecosystem, query);
            req.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
            let res = svc
                .search_ecosystem(&req)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "awesome" => {
            let query = req_str(args, "query")?;
            let category = opt_str(args, "category");
            let res = svc
                .search_awesome(query, category)
                .await
                .map_err(|e| e.to_string())?;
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
) -> Result<String, String> {
    let url = req_str(args, "url")?;
    let mut req = DesignRequest::new(url);
    req.cdp_url = opt_str(args, "cdp_url").map(str::to_string);
    let svc = DevService::new(Arc::clone(&services.fetcher));
    let res = svc.extract_design(&req).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_audit(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let url = req_str(args, "url")?;
    let cro = args.get("cro").and_then(Value::as_bool).unwrap_or(false);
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
    let mut req = AuditRequest::new(url);
    req.max_graph_pages = parse_number(args.get("max_graph_pages"), 0).min(50);
    let svc = DevService::new(Arc::clone(&services.fetcher));
    let res = svc.audit_site(&req).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_local(
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    if allow_local_roots.is_empty() {
        return Err("Unknown tool: local".to_string());
    }

    if args
        .get("all_drives")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return to_json(&bs_local::list_mounted_drives());
    }
    if let Some(props_path) = opt_str(args, "props") {
        let info = bs_local::inspect_file_properties(
            std::path::Path::new(props_path),
            &bs_local::FilePropertiesOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        return to_json(&info);
    }
    if let Some(scan_path) = opt_str(args, "scan") {
        let report = bs_local::scan_file_threats(
            std::path::Path::new(scan_path),
            &bs_local::ThreatScanOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        return to_json(&report);
    }

    let query = req_str(args, "query")?.to_string();
    let limit = parse_number(args.get("limit"), 25).clamp(1, 200);
    let sessions = args
        .get("sessions")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if sessions {
        let cfg = SessionSearchConfig {
            limit,
            ..SessionSearchConfig::default()
        };
        let report = tokio::task::spawn_blocking(move || search_sessions(&query, &cfg))
            .await
            .map_err(|e| format!("local session search panicked: {e}"))?
            .map_err(|e| e.to_string())?;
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
        .map_err(|e| e.to_string())?;
    to_json(&res)
}
