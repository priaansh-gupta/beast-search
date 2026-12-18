#![forbid(unsafe_code)]
//! Execution handlers for domain MCP tools (`bs-social`, `bs-dev`, `bs-local`).

use std::path::PathBuf;
use std::sync::Arc;

use bs_dev::{
    AuditRequest, DesignRequest, DevService, EcosystemKind, EcosystemSearchRequest,
    RepoDiagramRequest, RepoIngestRequest, RepoWikiRequest,
};
use bs_local::{
    LocalSearchConfig, LocalSearchEngine, LocalSearchMode, SessionSearchConfig, search_sessions,
};
use bs_social::{
    DoomscrollQuery, IntentQuery, MapsQuery, MediaQuery, NewsQuery, PaperQuery, PlatformKind,
    PlatformQuery, RedditSearchQuery, SocialService, StartupQuery,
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
    let query = req_str(args, "query")?;
    let mut q = NewsQuery::new(query);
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
    if let Some(thread_url) = opt_str(args, "url") {
        let max_depth = parse_number(args.get("max_depth"), 4).clamp(1, 10);
        let max_comments = parse_number(args.get("max_comments"), 50).clamp(1, 200);
        let thread = svc
            .reddit_thread(thread_url, max_depth, max_comments)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&thread);
    }

    let query = req_str(args, "query")?;
    let mut q = RedditSearchQuery::new(query);
    q.subreddit = opt_str(args, "subreddit").map(str::to_string);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let res = svc.reddit(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_youtube(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    if let Some(video) = opt_str(args, "video").or_else(|| opt_str(args, "url")) {
        let lang = opt_str(args, "lang");
        let quote = opt_str(args, "quote");
        let transcript = svc
            .youtube_transcript(video, lang, quote)
            .await
            .map_err(|e| e.to_string())?;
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
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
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
    let query = req_str(args, "query")?;
    let mut q = MapsQuery::new(query);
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
        other => {
            return Err(format!(
                "unsupported social platform '{other}': expected x, linkedin, insta, or tiktok"
            ));
        }
    };
    let query = req_str(args, "query")?;
    let mut q = PlatformQuery::new(platform, query);
    q.limit = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 50);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.platform(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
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
            let target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let mut req = RepoIngestRequest::new(target);
            req.branch = opt_str(args, "branch").map(str::to_string);
            req.subpath = opt_str(args, "subpath").map(str::to_string);
            req.compress = args
                .get("compress")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let res = svc.ingest_repo(&req).await.map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "diagram" => {
            let target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let req = RepoDiagramRequest {
                target: target.to_string(),
                branch: opt_str(args, "branch").map(str::to_string),
                subpath: opt_str(args, "subpath").map(str::to_string),
            };
            let res = svc.diagram_repo(&req).await.map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "wiki" => {
            let target = opt_str(args, "target")
                .or_else(|| opt_str(args, "url"))
                .ok_or_else(|| "target or url must be a non-empty string".to_string())?;
            let req = RepoWikiRequest {
                target: target.to_string(),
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
