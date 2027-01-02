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
    DEFAULT_MAX_ARCHIVE_ENTRIES, DuplicateOptions, FilePropertiesOptions, LocalSearchConfig,
    LocalSearchEngine, LocalSearchMode, LocalWatcher, SecurityPolicy, SessionSearchConfig,
    ThreatScanOptions, detect_available_av_scanners, find_duplicates, git_status_badge,
    inspect_file_properties, list_archive_entries, list_mounted_drives, scan_file_threats,
    search_sessions,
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
use crate::wire::{build_services, print_cli_text, print_json_or_pretty};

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
        PlatformDiagnostic::FallbackUsed { platform, detail } => {
            format!("info [{platform}] {detail}")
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
        print_json_or_pretty(value, true, "");
        return;
    }
    for w in warnings {
        eprintln!("{}", format_diagnostic(w));
    }
    if !lines.is_empty() {
        print_cli_text(&lines.join("\n"));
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
    query: Option<String>,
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

fn parse_news_sources_checked(sources: &[String]) -> Result<Vec<NewsSource>> {
    let mut parsed = Vec::with_capacity(sources.len());
    for s in sources {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let src = match trimmed.to_ascii_lowercase().as_str() {
            "hn" | "hackernews" | "hacker_news" => NewsSource::HackerNews,
            "lobsters" => NewsSource::Lobsters,
            "producthunt" | "product_hunt" | "ph" => NewsSource::ProductHunt,
            "devto" | "dev.to" => NewsSource::DevTo,
            "hashnode" => NewsSource::Hashnode,
            "google" | "googlenews" | "google_news" | "gnews" => NewsSource::GoogleNews,
            "forexfactory" | "forex_factory" | "ff" | "forex" | "fx" => NewsSource::ForexFactory,
            _ => {
                return Err(BeastError::Config(
                    crate::input_heal::format_invalid_value_hint(
                        "--source",
                        trimmed,
                        &[
                            "hn",
                            "hackernews",
                            "lobsters",
                            "producthunt",
                            "ph",
                            "devto",
                            "hashnode",
                            "google",
                            "googlenews",
                            "gnews",
                            "forexfactory",
                            "forex",
                            "fx",
                        ],
                        &[],
                        "bs news",
                        "bs news --source hn",
                    ),
                ));
            }
        };
        parsed.push(src);
    }
    Ok(parsed)
}

fn validate_news_topic(topic: &str) -> Result<String> {
    let trimmed = topic.trim();
    if bs_social::news::normalize_topic(Some(trimmed)).is_none() {
        return Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "--topic",
                trimmed,
                &[
                    "world",
                    "nation",
                    "business",
                    "technology",
                    "tech",
                    "entertainment",
                    "sports",
                    "science",
                    "health",
                    "finance",
                ],
                &[],
                "bs news",
                "bs news --topic technology",
            ),
        ));
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn is_valid_http_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"));
    let Some(after_scheme) = rest else {
        return false;
    };
    let authority = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, h)| h)
        .split(':')
        .next()
        .unwrap_or("");
    !host.is_empty() && !trimmed.chars().any(char::is_whitespace)
}

fn validate_news_feed_urls(feed_urls: &[String]) -> Result<()> {
    for f in feed_urls {
        if !is_valid_http_url(f) {
            return Err(BeastError::Config(format!(
                "invalid --feed URL '{f}' for bs news; expected an http:// or https:// URL"
            )));
        }
    }
    Ok(())
}

fn parse_media_kind_checked(kind: &str) -> Result<MediaKind> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "" | "all" => Ok(MediaKind::All),
        "image" | "images" => Ok(MediaKind::Image),
        "audio" | "sfx" => Ok(MediaKind::Audio),
        "video" | "videos" => Ok(MediaKind::Video),
        "icon" | "icons" | "svg" => Ok(MediaKind::Icon),
        "gif" | "gifs" => Ok(MediaKind::Gif),
        "3d" | "model3d" | "model_3d" | "glb" | "gltf" | "obj" | "stl" => Ok(MediaKind::Model3d),
        other => Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "--kind",
                other,
                &["all", "image", "audio", "video", "icon", "gif", "3d"],
                &[],
                "bs media",
                "bs media \"sunset\" --kind image",
            ),
        )),
    }
}

fn parse_media_sources_checked(sources: &[String]) -> Result<Vec<MediaSource>> {
    let mut parsed = Vec::with_capacity(sources.len());
    for s in sources {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let src = match trimmed.to_ascii_lowercase().as_str() {
            "openverse" => MediaSource::Openverse,
            "wikimedia" | "commons" | "wikimedia_commons" => MediaSource::WikimediaCommons,
            "archive" | "ia" | "internet_archive" => MediaSource::InternetArchive,
            "iconify" | "icons" => MediaSource::Iconify,
            "nasa" => MediaSource::Nasa,
            "met" | "metmuseum" | "met_museum" => MediaSource::MetMuseum,
            "artinstitute" | "artic" | "art_institute" => MediaSource::ArtInstitute,
            "polyhaven" | "poly_haven" => MediaSource::PolyHaven,
            _ => {
                return Err(BeastError::Config(
                    crate::input_heal::format_invalid_value_hint(
                        "--source",
                        trimmed,
                        &[
                            "openverse",
                            "wikimedia",
                            "archive",
                            "iconify",
                            "nasa",
                            "met",
                            "artinstitute",
                            "polyhaven",
                        ],
                        &[],
                        "bs media",
                        "bs media \"sunset\" --source openverse",
                    ),
                ));
            }
        };
        parsed.push(src);
    }
    Ok(parsed)
}

fn parse_paper_sources_checked(sources: &[String]) -> Result<Vec<PaperSource>> {
    let mut parsed = Vec::with_capacity(sources.len());
    for s in sources {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let src = match trimmed.to_ascii_lowercase().as_str() {
            "arxiv" => PaperSource::Arxiv,
            "openalex" => PaperSource::OpenAlex,
            "semanticscholar" | "semantic_scholar" | "s2" => PaperSource::SemanticScholar,
            "europepmc" | "europe_pmc" | "pmc" => PaperSource::EuropePmc,
            "pubmed" | "pmid" => PaperSource::PubMed,
            "biorxiv" => PaperSource::BioRxiv,
            "medrxiv" => PaperSource::MedRxiv,
            "clinicaltrials" | "clinical_trials" | "ct" => PaperSource::ClinicalTrials,
            _ => {
                return Err(BeastError::Config(
                    crate::input_heal::format_invalid_value_hint(
                        "--source",
                        trimmed,
                        &[
                            "arxiv",
                            "openalex",
                            "semanticscholar",
                            "s2",
                            "europepmc",
                            "pmc",
                            "pubmed",
                            "biorxiv",
                            "medrxiv",
                            "clinicaltrials",
                        ],
                        &[],
                        "bs papers",
                        "bs papers \"transformers\" --source arxiv",
                    ),
                ));
            }
        };
        parsed.push(src);
    }
    Ok(parsed)
}

fn validate_maps_coords(lat: Option<f64>, lon: Option<f64>) -> Result<()> {
    match (lat, lon) {
        (Some(_), None) | (None, Some(_)) => {
            return Err(BeastError::Config(
                "bs maps requires both --lat and --lon together".to_string(),
            ));
        }
        (Some(la), Some(lo)) => {
            if !la.is_finite() || !(-90.0..=90.0).contains(&la) {
                return Err(BeastError::Config(format!(
                    "invalid --lat {la} for bs maps; expected a finite number in -90.0..=90.0"
                )));
            }
            if !lo.is_finite() || !(-180.0..=180.0).contains(&lo) {
                return Err(BeastError::Config(format!(
                    "invalid --lon {lo} for bs maps; expected a finite number in -180.0..=180.0"
                )));
            }
        }
        (None, None) => {}
    }
    Ok(())
}

fn parse_git_search_ecosystem(eco: &str) -> Result<EcosystemKind> {
    match eco.trim().to_ascii_lowercase().as_str() {
        "github" | "gh" => Ok(EcosystemKind::Github),
        "crates" | "crates.io" | "cargo" => Ok(EcosystemKind::Crates),
        "npm" => Ok(EcosystemKind::Npm),
        "pypi" | "pip" => Ok(EcosystemKind::Pypi),
        other => Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "--search ecosystem",
                other,
                &["github", "crates", "npm", "pypi"],
                &[],
                "bs git",
                "bs git tokio --search crates",
            ),
        )),
    }
}

fn is_explicit_local_path(target: &str) -> bool {
    let t = target.trim();
    t.starts_with("./")
        || t.starts_with("../")
        || t.starts_with(".\\")
        || t.starts_with("..\\")
        || Path::new(t).is_absolute()
        || (t.starts_with('/') && !t.starts_with("//") && t.len() > 1)
}

fn validate_explicit_local_git_target(target: &str) -> Result<()> {
    let t = target.trim();
    if is_explicit_local_path(t) && !Path::new(t).exists() {
        return Err(BeastError::Config(format!(
            "local path does not exist for bs git: '{t}'"
        )));
    }
    Ok(())
}

fn validate_audit_target(target: &str) -> Result<()> {
    let t = target.trim();
    let candidate = if is_valid_http_url(t) {
        t.to_string()
    } else if crate::resolve::is_bare_domain(t) {
        format!("https://{t}")
    } else {
        return Err(BeastError::Config(format!(
            "invalid URL or domain '{t}' for bs audit; expected an http(s):// URL or bare domain (e.g. example.com)"
        )));
    };
    bs_core::ssrf::validate_public_http_url(&candidate).map_err(|e| {
        BeastError::Config(format!(
            "invalid URL or domain '{t}' for bs audit (SSRF protection): {e}"
        ))
    })?;
    Ok(())
}

/// Executes `bs news` with optional Google News country/topic, Forex Factory currency/impact, and local country.
#[allow(clippy::too_many_arguments)]
pub async fn run_news_with_options(
    query: Option<String>,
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
    run_news_with_recency(
        query, sources, feed_urls, country, topic, currency, impact, local, None, None, None, None,
        limit, as_json,
    )
    .await
}

/// Executes `bs news` with optional post-hoc recency filters (`--window`, `--days`, `--since`, `--until`).
#[allow(clippy::too_many_arguments)]
pub async fn run_news_with_recency(
    query: Option<String>,
    sources: Vec<String>,
    feed_urls: Vec<String>,
    country: Option<String>,
    topic: Option<String>,
    currency: Option<String>,
    impact: Option<String>,
    local: bool,
    window: Option<String>,
    days: Option<u64>,
    since: Option<String>,
    until: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let parsed_sources = parse_news_sources_checked(&sources)?;
    validate_news_feed_urls(&feed_urls)?;
    let validated_topic = topic.as_deref().map(validate_news_topic).transpose()?;
    let (cutoff_from, cutoff_to) = resolve_news_recency_bounds(
        window.as_deref(),
        days,
        since.as_deref(),
        until.as_deref(),
        bs_research::CivilDate::today_utc(),
    )?;
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher.clone());
    let effective_country = if let Some(cc) = country {
        Some(cc.trim().to_ascii_uppercase())
    } else if local {
        Some(detect_country_code(svc.fetcher.as_ref()).await)
    } else {
        None
    };
    let has_forexfactory = parsed_sources.contains(&NewsSource::ForexFactory);
    let query_text = query.unwrap_or_default();
    if query_text.trim().is_empty()
        && !has_forexfactory
        && validated_topic.is_none()
        && feed_urls.is_empty()
        && !local
        && effective_country.is_none()
    {
        return Err(BeastError::Config(
            "bs news requires <query> unless --source forexfactory, --topic, --feed, --country, or --local is set".to_string(),
        ));
    }
    let recency_spec = if let Some(w) = window.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(w.to_string())
    } else if let Some(d) = days {
        Some(format!("{d}d"))
    } else if since.is_some() || until.is_some() {
        Some(format!(
            "{}..{}",
            since.as_deref().unwrap_or(""),
            until.as_deref().unwrap_or("")
        ))
    } else {
        None
    };
    let mut res = bs_social::news::search_news_with_recency(
        svc.fetcher.clone(),
        NewsQuery {
            query: query_text,
            sources: parsed_sources,
            feed_urls,
            country: effective_country,
            topic: validated_topic,
            currency: currency.map(|c| c.trim().to_ascii_uppercase()),
            impact: impact.map(|i| i.trim().to_string()),
            limit,
            window: window.clone(),
            days: days.and_then(|d| u32::try_from(d).ok()),
            since: since.clone(),
            until: until.clone(),
        },
        recency_spec.as_deref(),
    )
    .await
    .map_err(social_err)?;
    let _ = social;
    if cutoff_from.is_some() || cutoff_to.is_some() {
        filter_news_items_by_bounds(&mut res.items, cutoff_from, cutoff_to);
    }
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

fn resolve_news_recency_bounds(
    window: Option<&str>,
    days: Option<u64>,
    since: Option<&str>,
    until: Option<&str>,
    today: bs_research::CivilDate,
) -> Result<(
    Option<bs_research::CivilDate>,
    Option<bs_research::CivilDate>,
)> {
    let mut from_date = match since.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(bs_research::CivilDate::parse_ymd(raw).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --since date '{raw}' (expected YYYY-MM-DD)"
            ))
        })?),
        None => None,
    };
    let mut to_date = match until.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(bs_research::CivilDate::parse_ymd(raw).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --until date '{raw}' (expected YYYY-MM-DD)"
            ))
        })?),
        None => None,
    };

    if let Some(raw_win) = window.map(str::trim).filter(|s| !s.is_empty()) {
        let tf = bs_research::TimeFilter::window(raw_win);
        if let Some(range) = tf
            .resolve(today)
            .map_err(|e| BeastError::Config(e.to_string()))?
        {
            if let Some(rf) = range.from {
                from_date = Some(from_date.map_or(rf, |cur| cur.max(rf)));
            }
            if let Some(rt) = range.to {
                to_date = Some(to_date.map_or(rt, |cur| cur.min(rt)));
            }
        }
    }

    if let Some(d) = days {
        let dur = bs_research::DurationSpec::parse(&format!("{d}d"))
            .map_err(|e| BeastError::Config(e.to_string()))?;
        if let Some(spec) = dur {
            let start = today.subtract(spec);
            from_date = Some(from_date.map_or(start, |cur| cur.max(start)));
            to_date = Some(to_date.map_or(today, |cur| cur.min(today)));
        }
    }

    if let (Some(f), Some(t)) = (from_date, to_date)
        && f > t
    {
        return Err(BeastError::Config(format!(
            "invalid news date range: start ({}) is after end ({})",
            f.format_ymd(),
            t.format_ymd()
        )));
    }
    Ok((from_date, to_date))
}

/// Parses an ISO-8601 (`YYYY-MM-DD...`) or RFC-2822 (`Mon, 01 Jan 2026 ...`) timestamp into a civil date.
fn parse_news_date_ymd(raw: &str) -> Option<bs_research::CivilDate> {
    let s = raw.trim();
    if let Some(d) = bs_research::CivilDate::parse_ymd(s) {
        return Some(d);
    }
    // RFC-2822: optional "Day, " prefix followed by "DD Mon YYYY"
    let after_comma = s.split_once(',').map_or(s, |(_, rest)| rest.trim());
    let mut parts = after_comma.split_whitespace();
    let day = parts.next()?.parse::<u8>().ok()?;
    let mon_str = parts.next()?;
    let month = match mon_str.to_ascii_lowercase().as_str() {
        "jan" | "january" => 1,
        "feb" | "february" => 2,
        "mar" | "march" => 3,
        "apr" | "april" => 4,
        "may" => 5,
        "jun" | "june" => 6,
        "jul" | "july" => 7,
        "aug" | "august" => 8,
        "sep" | "sept" | "september" => 9,
        "oct" | "october" => 10,
        "nov" | "november" => 11,
        "dec" | "december" => 12,
        _ => return None,
    };
    let year = parts.next()?.parse::<i32>().ok()?;
    bs_research::CivilDate::new(year, month, day)
}

/// Drops items whose parseable `published_at` falls outside `[from_date, to_date]`.
/// Items without a parseable timestamp are retained so undated feeds are not silently emptied.
fn filter_news_items_by_bounds(
    items: &mut Vec<bs_social::news::NewsItem>,
    from_date: Option<bs_research::CivilDate>,
    to_date: Option<bs_research::CivilDate>,
) {
    items.retain(|item| {
        let Some(raw) = item.published_at.as_deref() else {
            return true;
        };
        let Some(dt) = parse_news_date_ymd(raw) else {
            return true;
        };
        if let Some(f) = from_date
            && dt < f
        {
            return false;
        }
        if let Some(t) = to_date
            && dt > t
        {
            return false;
        }
        true
    });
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
    if limit == 0 && !post && !thread && !query.trim().is_empty() {
        let res = bs_social::SocialSearchResponse::<bs_social::RedditPost> {
            query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_social_response(&res, as_json, &[], &res.warnings);
        return Ok(());
    }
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
        let is_bare_post_id = {
            let trimmed = query.trim();
            (5..=10).contains(&trimmed.len()) && trimmed.chars().all(|c| c.is_ascii_alphanumeric())
        };
        let resolved = if thread && is_bare_post_id {
            query.trim().to_string()
        } else {
            resolve_reddit_target(&query, true, svc.search.as_ref()).await?
        };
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
        "relevance" => RedditSort::Relevance,
        "hot" => RedditSort::Hot,
        "new" => RedditSort::New,
        "top" => RedditSort::Top,
        "comments" => RedditSort::Comments,
        other => {
            return Err(BeastError::Config(
                crate::input_heal::format_invalid_value_hint(
                    "--sort",
                    other,
                    &["relevance", "hot", "new", "top", "comments"],
                    &[],
                    "bs reddit",
                    "bs reddit rust --sort top",
                ),
            ));
        }
    };
    let time_mode = match time.trim().to_ascii_lowercase().as_str() {
        "all" => RedditTime::All,
        "hour" => RedditTime::Hour,
        "day" => RedditTime::Day,
        "week" => RedditTime::Week,
        "month" => RedditTime::Month,
        "year" => RedditTime::Year,
        other => {
            return Err(BeastError::Config(
                crate::input_heal::format_invalid_value_hint(
                    "--time",
                    other,
                    &["all", "hour", "day", "week", "month", "year"],
                    &[],
                    "bs reddit",
                    "bs reddit rust --time week",
                ),
            ));
        }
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
#[allow(clippy::too_many_arguments)]
pub async fn run_youtube(
    query: String,
    transcript: bool,
    rss: bool,
    list_tracks: bool,
    stt_sidecar: bool,
    lang: Option<String>,
    quote: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if stt_sidecar {
        let cfg = bs_social::youtube::CompactSttConfig {
            enabled: true,
            audio_path: Some(query),
            language: lang,
        };
        let err_msg = bs_social::youtube::compact_stt_hook(&cfg)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_else(|| "compact_stt sidecar hook invoked".to_string());
        let note = serde_json::json!({
            "stt_sidecar": "optional_stub",
            "supported_languages": bs_social::youtube::COMPACT_STT_SUPPORTED_LANGUAGES,
            "weights_bundled": false,
            "note": err_msg,
        });
        print_json_or_pretty(&note, as_json, &err_msg);
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    if list_tracks {
        let mut tracks = bs_social::youtube::list_caption_tracks(social.fetcher().clone(), &query)
            .await
            .map_err(social_err)?;
        for t in &mut tracks {
            t.base_url = t.redacted_base_url();
        }
        let summary = tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let kind = if t.is_asr { "auto" } else { "manual" };
                let label = t.name.as_deref().unwrap_or(&t.language_code);
                format!("{}. [{}] {} ({kind})", i + 1, t.language_code, label)
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&tracks, as_json, &summary);
        return Ok(());
    }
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
    if bs_social::youtube::extract_post_id(&query).is_some() {
        let res = bs_social::youtube::fetch_community_post(social.fetcher().clone(), &query)
            .await
            .map_err(social_err)?;
        let lines: Vec<String> = res
            .items
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}. [{}] {} ({})", i + 1, p.author, p.text, p.url))
            .collect();
        print_social_response(&res, as_json, &lines, &res.warnings);
        return Ok(());
    }
    let query_lower = query.to_ascii_lowercase();
    let looks_like_yt_url = query_lower.starts_with("http://")
        || query_lower.starts_with("https://")
        || query_lower.contains("youtube.com/")
        || query_lower.contains("youtu.be/");
    if looks_like_yt_url && let Some(vid) = bs_social::youtube::extract_video_id(&query) {
        if let Ok(tr) = social.youtube_transcript(&query, None, None).await {
            let title = tr.title.clone().unwrap_or_else(|| vid.clone());
            let author = tr.author.clone().unwrap_or_default();
            let watch_url = format!("https://www.youtube.com/watch?v={vid}");
            let lines = vec![if author.is_empty() {
                format!("1. {title} ({watch_url}) [{} segments]", tr.segments.len())
            } else {
                format!(
                    "1. {title} - {author} ({watch_url}) [{} segments]",
                    tr.segments.len()
                )
            }];
            print_social_response(&tr, as_json, &lines, &[]);
            return Ok(());
        }
        let started = std::time::Instant::now();
        let oembed = bs_social::youtube::fetch_oembed(social.fetcher().clone(), &query)
            .await
            .map_err(social_err)?;
        let watch_url = format!("https://www.youtube.com/watch?v={vid}");
        let title = oembed.title.unwrap_or_else(|| vid.clone());
        let author = oembed.author_name.clone().unwrap_or_default();
        let payload = serde_json::json!({
            "query": query,
            "video_id": vid,
            "title": title,
            "author_name": oembed.author_name,
            "channel": oembed.author_name,
            "url": watch_url,
            "thumbnail_url": oembed.thumbnail_url,
            "elapsed_ms": started.elapsed().as_millis() as u64,
            "warnings": [],
        });
        let lines = vec![if author.is_empty() {
            format!("1. {title} ({watch_url})")
        } else {
            format!("1. {title} - {author} ({watch_url})")
        }];
        print_social_response(&payload, as_json, &lines, &[]);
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
    run_doomscroll_with_auth(topic, platforms, limit, auth, false, as_json).await
}

fn parse_doomscroll_platforms_checked(platforms: &[String]) -> Result<Vec<DoomscrollPlatform>> {
    let mut parsed = Vec::with_capacity(platforms.len());
    for p in platforms {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        let plat = match trimmed.to_ascii_lowercase().as_str() {
            "reddit" => DoomscrollPlatform::Reddit,
            "news" => DoomscrollPlatform::News,
            "youtube" | "yt" => DoomscrollPlatform::YouTube,
            "github" | "gh" => DoomscrollPlatform::GitHub,
            "x" | "twitter" => DoomscrollPlatform::X,
            _ => {
                return Err(BeastError::Config(
                    crate::input_heal::format_invalid_value_hint(
                        "--platform",
                        trimmed,
                        &[
                            "reddit", "news", "youtube", "yt", "github", "gh", "x", "twitter",
                        ],
                        &[],
                        "bs doomscroll",
                        "bs doomscroll rust --platform reddit",
                    ),
                ));
            }
        };
        parsed.push(plat);
    }
    Ok(parsed)
}

/// Executes `bs doomscroll` with explicit [`AuthFallbackConfig`].
pub async fn run_doomscroll_with_auth(
    topic: String,
    platforms: Vec<String>,
    limit: usize,
    auth: AuthFallbackConfig,
    text_only: bool,
    as_json: bool,
) -> Result<()> {
    let parsed = parse_doomscroll_platforms_checked(&platforms)?;
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let res = social
        .doomscroll(DoomscrollQuery {
            topic,
            platforms: parsed,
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
        .map(|(i, t)| {
            if t.url.is_empty() {
                format!(
                    "{}. [{}] {} (velocity: {:.1})",
                    i + 1,
                    t.platform,
                    t.title,
                    t.velocity_score
                )
            } else {
                format!(
                    "{}. [{}] {} (velocity: {:.1}) {}",
                    i + 1,
                    t.platform,
                    t.title,
                    t.velocity_score,
                    t.url
                )
            }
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
    text_only: bool,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let parsed_kind = match kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(k) => match k.to_ascii_lowercase().as_str() {
            "alternative" | "alternatives" => Some(IntentKind::Alternative),
            "pain" | "pain_point" | "painpoint" => Some(IntentKind::PainPoint),
            "howto" | "how_to" => Some(IntentKind::HowTo),
            "comparison" | "vs" => Some(IntentKind::Comparison),
            "buying_intent" | "buying-intent" => {
                return Err(BeastError::Config(
                    "unsupported --kind 'buying_intent': dedicated buying-intent filtering is not yet available (use alternative, pain, howto, or comparison)"
                        .to_string(),
                ));
            }
            other => {
                return Err(BeastError::Config(
                    crate::input_heal::format_invalid_value_hint(
                        "--kind",
                        other,
                        &[
                            "buying_intent",
                            "alternative",
                            "pain",
                            "howto",
                            "comparison",
                        ],
                        &[],
                        "bs intent",
                        "bs intent notion --kind alternative",
                    ),
                ));
            }
        },
    };
    let res = social
        .intent(IntentQuery {
            topic,
            kind: parsed_kind,
            limit,
            days,
            text_only,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            if it.url.is_empty() {
                format!("{}. [{:?}] {}", i + 1, it.kind, it.title)
            } else {
                format!("{}. [{:?}] {} ({})", i + 1, it.kind, it.title, it.url)
            }
        })
        .collect();
    print_social_response(&res, as_json, &lines, &res.warnings);
    Ok(())
}

/// Executes `bs media`.
#[allow(clippy::too_many_arguments)]
pub async fn run_media(
    query: String,
    kind: String,
    sources: Vec<String>,
    license: Option<String>,
    category: Option<String>,
    limit: usize,
    text_only: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_kind = parse_media_kind_checked(&kind)?;
    let parsed_sources = parse_media_sources_checked(&sources)?;
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let res = social
        .media(MediaQuery {
            query,
            kind: parsed_kind,
            sources: parsed_sources,
            license,
            category,
            limit,
            text_only,
        })
        .await
        .map_err(social_err)?;
    let lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, m)| {
            if m.url.is_empty() {
                format!("{}. [{}] {}", i + 1, m.media_type, m.title)
            } else {
                format!("{}. [{}] {} ({})", i + 1, m.media_type, m.title, m.url)
            }
        })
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
    run_papers_with_opts(query, sources, limit, false, None, as_json).await
}

/// Executes `bs papers` with optional legal OA PDF/EPUB extraction and download.
pub async fn run_papers_with_opts(
    query: String,
    sources: Vec<String>,
    limit: usize,
    extract: bool,
    download: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    let parsed_sources = parse_paper_sources_checked(&sources)?;
    if limit == 0 {
        let res = bs_social::SocialSearchResponse::<bs_social::PaperItem> {
            query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_social_response(&res, as_json, &[], &res.warnings);
        return Ok(());
    }
    let svc = build_services(false)?;
    let fetcher = svc.fetcher.clone();
    let social = SocialService::new(svc.fetcher);
    let res = social
        .papers(PaperQuery {
            query,
            sources: parsed_sources,
            limit,
        })
        .await
        .map_err(social_err)?;
    let mut lines: Vec<String> = res
        .items
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{}. [{:?}] {} ({})", i + 1, p.source, p.title, p.url))
        .collect();
    if (extract || download.is_some())
        && let Some(first) = res.items.iter().find(|p| p.pdf_url.is_some())
        && let Some(pdf_url) = first.pdf_url.as_deref()
    {
        match crate::sources_cli::download_or_extract_oa_doc(
            fetcher.as_ref(),
            pdf_url,
            &first.title,
            download.as_deref(),
            extract,
        )
        .await
        {
            Ok((saved, md)) => {
                if let Some(p) = saved {
                    lines.push(format!("saved: {}", p.display()));
                }
                if let Some(m) = md {
                    lines.push(format!("\n--- extracted markdown ---\n{m}"));
                }
            }
            Err(e) => eprintln!("warn [papers:oa] {e}"),
        }
    }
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
    run_startups_with_opts(
        query,
        "launches".to_string(),
        batch,
        None,
        None,
        false,
        false,
        None,
        limit,
        as_json,
    )
    .await
}

/// Executes `bs startups` with `--mode launches|funding|funded|launch` and grant filters.
#[allow(clippy::too_many_arguments)]
pub async fn run_startups_with_opts(
    query: String,
    mode: String,
    batch: Option<String>,
    country: Option<String>,
    program_type: Option<String>,
    open_only: bool,
    equity_free: bool,
    ics_out: Option<PathBuf>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    use bs_social::grants::{
        FundedQuery, FundingQuery, export_opportunities_ics, search_accelerators,
        search_funded_precedents, search_funding, search_launch_directories,
    };

    let mode_norm = mode.trim().to_ascii_lowercase();
    if mode_norm == "sponsors" {
        return crate::wire_e3::run_sponsors(query, None, None, limit, as_json).await;
    }
    if mode_norm == "investors" {
        return crate::wire_e3::run_investors(query, None, None, country, limit, as_json).await;
    }
    if limit == 0 && matches!(mode_norm.as_str(), "launches" | "funding" | "funded") {
        let res = bs_social::SocialSearchResponse::<bs_social::StartupItem> {
            query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_social_response(&res, as_json, &[], &res.warnings);
        return Ok(());
    }
    let svc = build_services(false)?;
    match mode_norm.as_str() {
        "launches" => {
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
                .map(|(i, s)| format!("{}. [{}] {} ({})", i + 1, s.directory, s.name, s.url))
                .collect();
            print_social_response(&res, as_json, &lines, &res.warnings);
            Ok(())
        }
        "funding" => {
            let mut fq = FundingQuery::new(query);
            fq.country = country;
            fq.open_only = open_only;
            fq.equity_free_only = equity_free;
            fq.limit = limit.clamp(1, 50);
            let mut res = search_funding(svc.fetcher, fq).await.map_err(social_err)?;
            if let Some(ref pt) = program_type {
                let pt_l = pt.trim().to_ascii_lowercase();
                res.items
                    .retain(|o| o.program_type.to_ascii_lowercase().contains(&pt_l));
            }
            if let Some(ref path) = ics_out {
                let ics = export_opportunities_ics(&res.items, "Beast Search Funding");
                bs_core::fs_atomic::atomic_write_with_backup(path, &ics)?;
                if !as_json {
                    println!(
                        "wrote {} funding event(s) to {}",
                        res.items.len(),
                        path.display()
                    );
                }
            }
            let lines: Vec<String> = res
                .items
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    format!(
                        "{}. [{}] {} ({}) — {}",
                        i + 1,
                        o.country.as_deref().unwrap_or("GLOBAL"),
                        o.title,
                        o.program_type,
                        o.source_url
                    )
                })
                .collect();
            print_social_response(&res, as_json, &lines, &res.warnings);
            Ok(())
        }
        "funded" => {
            let mut fq = FundedQuery::new(query);
            fq.limit = limit.clamp(1, 50);
            let res = search_funded_precedents(svc.fetcher, fq)
                .await
                .map_err(social_err)?;
            let lines: Vec<String> = res
                .items
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    format!(
                        "{}. [{}] {} — {}",
                        i + 1,
                        o.country.as_deref().unwrap_or("GLOBAL"),
                        o.title,
                        o.source_url
                    )
                })
                .collect();
            print_social_response(&res, as_json, &lines, &res.warnings);
            Ok(())
        }
        "launch" => {
            let dirs = search_launch_directories(&query, program_type.as_deref());
            let accels = search_accelerators(&query, country.as_deref(), equity_free);
            let payload = serde_json::json!({
                "attribution": bs_social::CC_BY_4_ATTRIBUTION,
                "launch_directories": dirs,
                "accelerators": accels,
            });
            let mut lines = Vec::new();
            for (i, d) in dirs.iter().enumerate() {
                lines.push(format!("{}. [dir] {} — {}", i + 1, d.name, d.url));
            }
            for (i, a) in accels.iter().enumerate() {
                lines.push(format!("{}. [accel] {} — {}", i + 1, a.name, a.url));
            }
            lines.push(bs_social::CC_BY_4_ATTRIBUTION.to_string());
            print_json_or_pretty(&payload, as_json, &lines.join("\n"));
            Ok(())
        }
        other => Err(BeastError::Config(
            crate::input_heal::format_invalid_value_hint(
                "--mode",
                other,
                &[
                    "launches",
                    "funding",
                    "funded",
                    "launch",
                    "sponsors",
                    "investors",
                ],
                &[],
                "bs startups",
                "bs startups ai --mode launches",
            ),
        )),
    }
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
    run_maps_with_auth(
        query,
        osm,
        google,
        overpass_ql,
        limit,
        None,
        None,
        None,
        false,
        auth,
        as_json,
    )
    .await
}

/// Executes `bs maps` with explicit [`AuthFallbackConfig`].
#[allow(clippy::too_many_arguments)]
pub async fn run_maps_with_auth(
    query: String,
    osm: bool,
    google: bool,
    overpass_ql: Option<String>,
    limit: usize,
    city: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    missing_website: bool,
    auth: AuthFallbackConfig,
    as_json: bool,
) -> Result<()> {
    validate_maps_coords(lat, lon)?;
    if missing_website {
        return Err(BeastError::Config(
            "unsupported flag '--missing-website': website-absence filtering is not yet available"
                .to_string(),
        ));
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let backend = if google && !osm {
        MapBackend::GoogleMaps
    } else {
        MapBackend::Osm
    };
    let effective_query = if query.trim().is_empty() {
        city.clone().unwrap_or_default()
    } else {
        query
    };
    let effective_overpass = if let Some(preset_name) = overpass_ql
        .as_deref()
        .and_then(|s| s.strip_prefix("preset:"))
        && let Some(preset) = bs_social::MapPreset::parse(preset_name)
    {
        if let Some((la, lo)) = lat.zip(lon) {
            Some(bs_social::build_preset_overpass_ql(preset, la, lo, 5_000))
        } else {
            let geo_query = city
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(effective_query.trim())
                .to_string();
            let geo = social
                .maps(MapsQuery {
                    query: geo_query.clone(),
                    backend: MapBackend::Osm,
                    overpass_ql: None,
                    limit: 1,
                    city: None,
                    lat: None,
                    lon: None,
                    auth: auth.clone(),
                })
                .await
                .map_err(social_err)?;
            if let Some((la, lo)) = geo.items.first().and_then(|p| p.lat.zip(p.lon)) {
                Some(bs_social::build_preset_overpass_ql(preset, la, lo, 5_000))
            } else {
                return Err(BeastError::Config(format!(
                    "could not geocode '{geo_query}' for maps --preset {}",
                    preset.as_str()
                )));
            }
        }
    } else {
        overpass_ql
    };
    let res = social
        .maps(MapsQuery {
            query: effective_query,
            backend,
            overpass_ql: effective_overpass,
            limit,
            city,
            lat,
            lon,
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
        .map(|(i, p)| {
            if p.url.is_empty() {
                format!("{}. {} — {}", i + 1, p.title, p.snippet)
            } else {
                format!("{}. {} — {} ({})", i + 1, p.title, p.snippet, p.url)
            }
        })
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
    arch: bool,
    budget_tokens: Option<usize>,
    advise: bool,
    no_redact: bool,
    search: Option<String>,
    awesome: bool,
    branch: Option<String>,
    subpath: Option<String>,
    since: Option<String>,
    author: Option<String>,
    limit: usize,
    as_json: bool,
    reverse: bool,
    history: Option<String>,
) -> Result<()> {
    if let Some(ref s) = since {
        if s.trim().is_empty() {
            return Err(BeastError::Config(
                "invalid --since for bs git: ref must not be empty".to_string(),
            ));
        }
        eprintln!(
            "warn [git] --since '{s}' is not yet applied to git ingest output; use --history <file> for per-file commit timelines"
        );
    }
    if let Some(ref a) = author {
        if a.trim().is_empty() {
            return Err(BeastError::Config(
                "invalid --author for bs git: author must not be empty".to_string(),
            ));
        }
        eprintln!(
            "warn [git] --author '{a}' is not yet applied to git ingest output; use --history <file> for per-file commit timelines"
        );
    }
    if advise {
        let req = bs_dev::git::ArchAdvisorRequest {
            system: target,
            ..Default::default()
        };
        let report = bs_dev::git::advise_architecture(&req);
        print_json_or_pretty(&report, as_json, &report.adr_markdown);
        return Ok(());
    }
    let need_search = !awesome && search.is_none();
    let svc = build_services(need_search)?;
    let fetcher = std::sync::Arc::clone(&svc.fetcher);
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
        let kind = parse_git_search_ecosystem(&eco)?;
        let mut req = EcosystemSearchRequest::new(kind, &target);
        req.limit = limit;
        if limit == 0 {
            let empty = bs_dev::EcosystemSearchResult {
                ecosystem: kind,
                query: target,
                items: Vec::new(),
            };
            print_json_or_pretty(&empty, as_json, "");
            return Ok(());
        }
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

    validate_explicit_local_git_target(&target)?;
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

    if let Some(file_path) = history {
        let report = bs_dev::git::get_file_history(
            fetcher.as_ref(),
            &resolved_target,
            &file_path,
            Some(limit),
            branch.as_deref(),
        )
        .await?;
        let mut lines = vec![format!(
            "History for {} ({}, ref {}):",
            report.file_path, report.target, report.git_ref
        )];
        for c in &report.commits {
            lines.push(format!(
                "- {} {} ({}): {}",
                c.short_hash, c.date, c.author, c.subject
            ));
        }
        if let Some(ref u) = report.githistory_url {
            lines.push(format!("Timeline: {u}"));
        }
        print_json_or_pretty(&report, as_json, &lines.join("\n"));
        return Ok(());
    }

    let _ = ingest;
    let mut req = RepoIngestRequest::new(resolved_target);
    req.branch = branch;
    req.subpath = subpath;
    req.compress = compress;
    req.no_redact = no_redact;
    let mut digest = dev.ingest_repo(&req).await?;
    if reverse {
        let report = bs_dev::git::build_reverse_prompt(&digest);
        let mut pretty = report.prompt.clone();
        if let Some(ref u) = report.gitreverse_url {
            pretty.push_str(&format!("\n\ngitreverse: {u}"));
        }
        print_json_or_pretty(&report, as_json, &pretty);
        return Ok(());
    }
    if arch {
        let report = bs_dev::git::build_arch_map(&digest, budget_tokens.unwrap_or(2_000));
        print_json_or_pretty(&report, as_json, &report.rendered_markdown);
        return Ok(());
    }
    cap_git_digest_output(&mut digest, limit);
    let summary = format!(
        "{}\n\n{}\n\n{}",
        digest.summary, digest.tree, digest.content
    );
    print_json_or_pretty(&digest, as_json, &summary);
    Ok(())
}

fn cap_git_digest_output(digest: &mut bs_dev::git::RepoDigest, limit: usize) {
    let max_bytes = if limit == 0 {
        0
    } else {
        limit.saturating_mul(8_000).clamp(8_000, 64_000)
    };
    if digest.content.len() > max_bytes {
        let mut end = max_bytes;
        while end > 0 && !digest.content.is_char_boundary(end) {
            end -= 1;
        }
        digest.content.truncate(end);
        if max_bytes > 0 {
            digest
                .content
                .push_str("\n... [truncated; pass a higher --limit or --arch/--compress]");
        }
        digest.truncated = true;
    }
}

/// Executes `bs design <url>`.
#[allow(clippy::too_many_arguments)]
pub async fn run_design(
    url: Option<String>,
    cdp_url: Option<String>,
    width: u32,
    height: u32,
    lint: Option<PathBuf>,
    export: Option<String>,
    patterns: Option<String>,
    breakpoints: bool,
    grade: bool,
    as_json: bool,
) -> Result<()> {
    if breakpoints {
        let bps = bs_dev::design::responsive_breakpoints();
        let summary = bps
            .iter()
            .map(|b| format!("- {} ({}px): {}", b.token, b.min_width_px, b.target_device))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&bps, as_json, &summary);
        return Ok(());
    }
    if let Some(q) = patterns {
        let hits = bs_dev::design::lookup_ux_patterns(&q);
        let summary = hits
            .iter()
            .map(|p| format!("- {} [{}]: {}", p.name, p.category, p.problem))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&hits, as_json, &summary);
        return Ok(());
    }
    if let Some(path) = lint {
        let md = std::fs::read_to_string(&path)
            .map_err(|e| BeastError::Config(format!("failed to read {}: {e}", path.display())))?;
        let report = bs_dev::design::lint_design_md(&md);
        print_json_or_pretty(&report, as_json, &report.summary);
        return Ok(());
    }
    let url = url.ok_or_else(|| {
        BeastError::Config(
            "URL is required unless --breakpoints, --patterns, or --lint is provided".into(),
        )
    })?;
    if let Some(ref cdp) = cdp_url {
        let trimmed = cdp.trim();
        let after_scheme = trimmed
            .strip_prefix("ws://")
            .or_else(|| trimmed.strip_prefix("wss://"))
            .or_else(|| trimmed.strip_prefix("http://"))
            .or_else(|| trimmed.strip_prefix("https://"));
        let valid_cdp = after_scheme.is_some_and(|rest| {
            let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
            !authority.is_empty() && !trimmed.chars().any(char::is_whitespace)
        });
        if !valid_cdp {
            return Err(BeastError::Config(format!(
                "invalid --cdp-url '{cdp}' for bs design (expected ws://, wss://, http://, or https:// URL)"
            )));
        }
    }
    let svc = build_services(true)?;
    let resolved_url = resolve_target_url(&url, svc.search.as_ref()).await?;
    let dev = DevService::new(svc.fetcher);
    let mut req = DesignRequest::new(resolved_url);
    req.cdp_url = cdp_url;
    req.viewport_width = width;
    req.viewport_height = height;
    let spec = dev.extract_design(&req).await?;
    if grade {
        let report = bs_dev::design::grade::grade_design(&spec);
        print_json_or_pretty(&report, as_json, &report.summary);
        return Ok(());
    }
    if let Some(fmt) = export {
        match fmt.trim().to_ascii_lowercase().as_str() {
            "dtcg" | "json" => {
                let val = bs_dev::design::export_dtcg_json(&spec);
                print_json_or_pretty(&val, true, "");
                return Ok(());
            }
            "css" | "vars" => {
                let css = bs_dev::design::export_css_vars(&spec);
                let payload = serde_json::json!({ "format": "css", "output": css });
                print_json_or_pretty(&payload, as_json, &css);
                return Ok(());
            }
            "tailwind" | "tw" | "tailwind-v4" => {
                let tw = bs_dev::design::export_tailwind_v4_theme(&spec);
                let payload = serde_json::json!({ "format": "tailwind", "output": tw });
                print_json_or_pretty(&payload, as_json, &tw);
                return Ok(());
            }
            other => {
                return Err(BeastError::Config(format!(
                    "unsupported --export format '{other}' (expected dtcg, css, or tailwind)"
                )));
            }
        }
    }
    print_json_or_pretty(&spec, as_json, &spec.design_md);
    Ok(())
}

/// Executes `bs audit <url>` (alias `seo`).
#[allow(clippy::too_many_arguments)]
pub async fn run_audit(
    url: String,
    keywords: bool,
    a11y: bool,
    cro: bool,
    format: String,
    max_graph_pages: usize,
    graph_db: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    let use_sarif = match format.trim().to_ascii_lowercase().as_str() {
        "json" | "" => false,
        "sarif" => true,
        other => {
            return Err(BeastError::Config(
                crate::input_heal::format_invalid_value_hint(
                    "--format",
                    other,
                    &["json", "sarif"],
                    &[],
                    "bs audit",
                    "bs audit https://example.com --format sarif",
                ),
            ));
        }
    };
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
    if keywords
        && !url.trim().is_empty()
        && !url.starts_with("http://")
        && !url.starts_with("https://")
        && !url.contains('.')
    {
        let svc = build_services(false)?;
        let report = bs_dev::audit::discover_keywords(
            Some(svc.fetcher.as_ref()),
            &url,
            &bs_dev::audit::KeywordDiscoveryOptions::default(),
        )
        .await;
        let summary = report
            .keywords
            .iter()
            .enumerate()
            .map(|(i, k)| format!("{}. {}", i + 1, k.keyword))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
    validate_audit_target(&url)?;
    let svc = build_services(true)?;
    let resolved_url = resolve_target_url(&url, svc.search.as_ref()).await?;
    if a11y {
        let fetch_req = bs_core::traits::FetchRequest {
            url: resolved_url.clone(),
            method: bs_core::traits::HttpMethod::Get,
            ..Default::default()
        };
        let resp = svc.fetcher.fetch(fetch_req).await?;
        let html = String::from_utf8_lossy(&resp.body);
        let sel = bs_extract::Selector::parse(&html, &resolved_url);
        let report = bs_dev::audit::check_a11y(&sel);
        let summary = if report.is_clean() {
            format!("A11y Audit: {resolved_url} — clean (0 issues)")
        } else {
            let lines: Vec<String> = report
                .findings
                .iter()
                .map(|f| format!("- [{:?}] {} — {}", f.kind, f.element, f.message))
                .collect();
            format!(
                "A11y Audit: {resolved_url} ({} finding(s))\n{}",
                report.findings.len(),
                lines.join("\n")
            )
        };
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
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
    if use_sarif {
        let sarif = bs_dev::audit::format_sarif(&report);
        print_json_or_pretty(&sarif, true, "");
        return Ok(());
    }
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
#[allow(clippy::too_many_arguments)]
pub async fn run_local(
    query: Option<String>,
    sessions: bool,
    allow_local_roots: Vec<PathBuf>,
    watch: bool,
    mode: String,
    limit: usize,
    props: Option<PathBuf>,
    all_drives: bool,
    list_archive: Option<PathBuf>,
    duplicates: bool,
    scan: Option<PathBuf>,
    check_scanners: bool,
    git_status: Option<PathBuf>,
    ext: Vec<String>,
    min_size: Option<u64>,
    max_size: Option<u64>,
    mime: Option<String>,
    snapshot: Option<PathBuf>,
    from_snapshot: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    if let (Some(min), Some(max)) = (min_size, max_size)
        && min > max
    {
        return Err(BeastError::Config(format!(
            "invalid size range for bs local: --min-size ({min}) must be <= --max-size ({max})"
        )));
    }
    if !ext.is_empty()
        || min_size.is_some()
        || max_size.is_some()
        || mime.is_some()
        || snapshot.is_some()
        || from_snapshot.is_some()
    {
        return Err(BeastError::Config(
            "unsupported filter or snapshot flag(s) for bs local in this build".to_string(),
        ));
    }
    if check_scanners {
        let scanners = detect_available_av_scanners();
        let summary = scanners
            .iter()
            .map(|s| format!("- {}: available ({})", s.name, s.executable.display()))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&scanners, as_json, &summary);
        return Ok(());
    }
    if all_drives {
        let drives = list_mounted_drives();
        let summary = drives
            .iter()
            .map(|d| {
                format!(
                    "- {} [{}] {}",
                    d.path.display(),
                    d.kind,
                    d.label.as_deref().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&drives, as_json, &summary);
        return Ok(());
    }
    if let Some(target) = props {
        let info = inspect_file_properties(&target, &FilePropertiesOptions::default())
            .map_err(local_err)?;
        let summary = format!(
            "{} ({} bytes, mime={}, sha256={})",
            info.path.display(),
            info.size_bytes,
            info.detected_magic
                .as_ref()
                .map(|m| m.mime.as_str())
                .unwrap_or("unknown"),
            info.sha256.as_deref().unwrap_or("skipped")
        );
        print_json_or_pretty(&info, as_json, &summary);
        return Ok(());
    }
    if let Some(archive) = list_archive {
        let listing =
            list_archive_entries(&archive, DEFAULT_MAX_ARCHIVE_ENTRIES).map_err(local_err)?;
        let summary = listing
            .entries
            .iter()
            .map(|e| format!("- {} ({} bytes)", e.name, e.size_bytes))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&listing, as_json, &summary);
        return Ok(());
    }
    if let Some(target) = scan {
        let report =
            scan_file_threats(&target, &ThreatScanOptions::default()).map_err(local_err)?;
        let summary = if report.findings.is_empty() {
            format!("CLEAN: {} (0 findings)", target.display())
        } else {
            report
                .findings
                .iter()
                .map(|f| format!("[{:?}] {} — {}", f.severity, f.rule_id, f.description))
                .collect::<Vec<_>>()
                .join("\n")
        };
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }
    if let Some(target) = git_status {
        let badge = git_status_badge(&target);
        let payload = serde_json::json!({
            "path": target.display().to_string(),
            "git_status": badge,
        });
        let summary = format!(
            "{}: {}",
            target.display(),
            badge.as_deref().unwrap_or("none")
        );
        print_json_or_pretty(&payload, as_json, &summary);
        return Ok(());
    }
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

    if duplicates {
        if roots.is_empty() {
            return Err(BeastError::Config(
                "bs local --duplicates requires at least one --allow-local-root / --root".into(),
            ));
        }
        let report = find_duplicates(&roots, &DuplicateOptions::default()).map_err(local_err)?;
        let summary = if report.duplicate_groups.is_empty() {
            format!(
                "No duplicate files found across {} scanned file(s).",
                report.scanned_files
            )
        } else {
            report
                .duplicate_groups
                .iter()
                .map(|g| {
                    format!(
                        "- {} ({} bytes x {}, wasted {} bytes)",
                        g.sha256,
                        g.size_bytes,
                        g.paths.len(),
                        g.wasted_bytes
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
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
        "hybrid" => LocalSearchMode::Hybrid,
        "fuzzy" | "path" => LocalSearchMode::FuzzyPath,
        "bm25" | "content" => LocalSearchMode::ContentBm25,
        other => {
            return Err(BeastError::Config(
                crate::input_heal::format_invalid_value_hint(
                    "--mode",
                    other,
                    &["hybrid", "fuzzy", "path", "bm25", "content"],
                    &[],
                    "bs local",
                    "bs local \"tokio\" --mode hybrid",
                ),
            ));
        }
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
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| BeastError::Config(format!("invalid batch JSON: {e}")))?;
    if compact && let Some(obj) = val.as_object_mut() {
        obj.insert("compact".to_string(), serde_json::Value::Bool(true));
    }
    let obj = val
        .as_object()
        .ok_or_else(|| BeastError::Config("batch JSON must be an object with `steps`".into()))?;
    let req = parse_batch_request(obj).map_err(|e| {
        BeastError::Config(format!(
            "{e}. Hint: pass a recipe file with `bs batch @recipe.json` or inline JSON with at least one step, e.g. `{{\"steps\":[{{\"id\":\"s1\",\"tool\":\"search\",\"args\":{{\"query\":\"rust\"}}}}]}}`"
        ))
    })?;
    if req.steps.is_empty() {
        return Err(BeastError::Config(
            "batch steps must not be empty. Hint: pass a recipe file with `bs batch @recipe.json` or inline JSON with at least one step, e.g. `{\"steps\":[{\"id\":\"s1\",\"tool\":\"search\",\"args\":{\"query\":\"rust\"}}]}`"
                .to_string(),
        ));
    }
    if req.steps.len() > bs_mcp::batch::MAX_BATCH_STEPS {
        return Err(BeastError::Config(format!(
            "batch steps ({}) exceeds maximum of {} per batch",
            req.steps.len(),
            bs_mcp::batch::MAX_BATCH_STEPS
        )));
    }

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
        let mut val = serde_json::to_value(&outcome)
            .map_err(|e| BeastError::ExtractionFailed(format!("serialize batch outcome: {e}")))?;
        parse_batch_step_outputs_json(&mut val);
        print_json_or_pretty(&val, true, "");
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

fn parse_batch_step_outputs_json(outcome: &mut serde_json::Value) {
    if let Some(steps) = outcome
        .get_mut("steps")
        .and_then(serde_json::Value::as_array_mut)
    {
        for step in steps {
            if let Some(raw) = step.get("output").and_then(serde_json::Value::as_str) {
                let trimmed = raw.trim();
                if (trimmed.starts_with('{') || trimmed.starts_with('['))
                    && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed)
                {
                    step["output"] = parsed;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_git_digest_output_truncates_and_marks_truncated() {
        let mut digest = bs_dev::git::RepoDigest {
            repository: "owner/repo".to_string(),
            branch: None,
            commit: None,
            subpath: None,
            files_analyzed: 10,
            total_bytes: 100_000,
            estimated_tokens: 25_000,
            truncated: false,
            summary: "summary".to_string(),
            tree: "tree".to_string(),
            content: "a".repeat(100_000),
            files: Vec::new(),
        };
        cap_git_digest_output(&mut digest, 2);
        assert!(digest.truncated);
        assert!(digest.content.len() < 17_000);
        assert!(digest.content.contains("[truncated;"));

        digest.truncated = false;
        cap_git_digest_output(&mut digest, 0);
        assert!(digest.truncated);
        assert!(digest.content.is_empty());
    }

    #[test]
    fn parse_batch_step_outputs_json_unnests_valid_json_and_keeps_plain_text() {
        let mut val = serde_json::json!({
            "steps": [
                {"id": "s1", "output": "{\"hits\":[1,2]}"},
                {"id": "s2", "output": "[{\"a\":true}]"},
                {"id": "s3", "output": "plain text output"},
                {"id": "s4", "output": "{not valid json"}
            ]
        });
        parse_batch_step_outputs_json(&mut val);
        assert_eq!(
            val["steps"][0]["output"],
            serde_json::json!({"hits": [1, 2]})
        );
        assert_eq!(val["steps"][1]["output"], serde_json::json!([{"a": true}]));
        assert_eq!(
            val["steps"][2]["output"],
            serde_json::json!("plain text output")
        );
        assert_eq!(
            val["steps"][3]["output"],
            serde_json::json!("{not valid json")
        );
    }

    #[tokio::test]
    async fn reddit_limit_zero_short_circuits_without_network() {
        run_reddit_with_auth(
            "rust".to_string(),
            None,
            false,
            false,
            false,
            false,
            false,
            "relevance".to_string(),
            "all".to_string(),
            0,
            None,
            AuthFallbackConfig::default(),
            true,
        )
        .await
        .expect("limit 0 should return Ok immediately");
    }

    #[test]
    fn news_validators_reject_bogus_source_topic_and_feed() {
        assert!(matches!(
            parse_news_sources_checked(&["bogus".to_string()]).unwrap_err(),
            BeastError::Config(_)
        ));
        assert!(matches!(
            validate_news_topic("bogus").unwrap_err(),
            BeastError::Config(_)
        ));
        assert_eq!(validate_news_topic("technology").unwrap(), "technology");
        assert!(matches!(
            validate_news_feed_urls(&["not-a-url".to_string()]).unwrap_err(),
            BeastError::Config(_)
        ));
        validate_news_feed_urls(&["https://example.com/feed.xml".to_string()]).unwrap();
    }

    #[test]
    fn media_and_paper_validators_reject_bogus_values() {
        assert!(matches!(
            parse_media_kind_checked("bogus").unwrap_err(),
            BeastError::Config(_)
        ));
        assert!(matches!(
            parse_media_sources_checked(&["bogus".to_string()]).unwrap_err(),
            BeastError::Config(_)
        ));
        assert!(matches!(
            parse_paper_sources_checked(&["bogus".to_string()]).unwrap_err(),
            BeastError::Config(_)
        ));
    }

    #[tokio::test]
    async fn papers_limit_zero_short_circuits() {
        run_papers_with_opts("attention".to_string(), vec![], 0, false, None, true)
            .await
            .expect("papers limit 0 should return Ok");
    }

    #[test]
    fn maps_coords_validator_enforces_pair_finite_and_bounds() {
        assert!(validate_maps_coords(None, None).is_ok());
        assert!(validate_maps_coords(Some(37.7), Some(-122.4)).is_ok());
        for (la, lo) in [
            (Some(37.7), None),
            (None, Some(-122.4)),
            (Some(91.0), Some(0.0)),
            (Some(0.0), Some(181.0)),
            (Some(f64::NAN), Some(0.0)),
            (Some(0.0), Some(f64::INFINITY)),
        ] {
            assert!(
                matches!(
                    validate_maps_coords(la, lo).unwrap_err(),
                    BeastError::Config(_)
                ),
                "lat={la:?} lon={lo:?}"
            );
        }
    }

    #[test]
    fn git_search_and_local_path_validators() {
        assert!(matches!(
            parse_git_search_ecosystem("bogus").unwrap_err(),
            BeastError::Config(_)
        ));
        assert!(matches!(
            parse_git_search_ecosystem("crates").unwrap(),
            EcosystemKind::Crates
        ));
        let err =
            validate_explicit_local_git_target("./definitely-does-not-exist-xyz-123").unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(validate_explicit_local_git_target("owner/repo").is_ok());
    }

    #[test]
    fn doomscroll_platforms_validator_rejects_unknown() {
        let err = parse_doomscroll_platforms_checked(&["bogus".to_string()]).unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("reddit"));
        let ok =
            parse_doomscroll_platforms_checked(&["reddit".to_string(), "yt".to_string()]).unwrap();
        assert_eq!(ok.len(), 2);
    }

    #[test]
    fn audit_target_validator_rejects_plain_words() {
        assert!(matches!(
            validate_audit_target("not-a-url").unwrap_err(),
            BeastError::Config(_)
        ));
        for bad in [
            "http://127.0.0.1/",
            "http://localhost:8080/",
            "http://168.63.129.16/",
            "http://[3fff::1]/",
            "metadata.google.internal",
            "file:///etc/passwd",
        ] {
            assert!(
                matches!(
                    validate_audit_target(bad).unwrap_err(),
                    BeastError::Config(_)
                ),
                "expected SSRF/invalid rejection for '{bad}'"
            );
        }
        assert!(validate_audit_target("example.com").is_ok());
        assert!(validate_audit_target("https://example.com/path").is_ok());
    }

    #[test]
    fn news_recency_bounds_and_post_hoc_filter() {
        let today = bs_research::CivilDate::new(2026, 6, 15).unwrap();
        let (from_d, to_d) =
            resolve_news_recency_bounds(Some("7d"), None, None, None, today).unwrap();
        assert_eq!(from_d.unwrap().format_ymd(), "2026-06-08");
        assert_eq!(to_d.unwrap().format_ymd(), "2026-06-15");

        let (from_days, to_days) =
            resolve_news_recency_bounds(None, Some(3), None, None, today).unwrap();
        assert_eq!(from_days.unwrap().format_ymd(), "2026-06-12");
        assert_eq!(to_days.unwrap().format_ymd(), "2026-06-15");

        let (from_rng, to_rng) =
            resolve_news_recency_bounds(None, None, Some("2026-06-01"), Some("2026-06-10"), today)
                .unwrap();
        assert_eq!(from_rng.unwrap().format_ymd(), "2026-06-01");
        assert_eq!(to_rng.unwrap().format_ymd(), "2026-06-10");

        assert!(
            resolve_news_recency_bounds(None, None, Some("2026-06-20"), Some("2026-06-10"), today)
                .is_err()
        );
        assert!(resolve_news_recency_bounds(None, None, Some("bad-date"), None, today).is_err());

        assert_eq!(
            parse_news_date_ymd("2026-06-14T12:30:00Z")
                .unwrap()
                .format_ymd(),
            "2026-06-14"
        );
        assert_eq!(
            parse_news_date_ymd("Sun, 14 Jun 2026 09:00:00 GMT")
                .unwrap()
                .format_ymd(),
            "2026-06-14"
        );

        let make_item = |title: &str, published_at: Option<&str>| bs_social::news::NewsItem {
            title: title.to_string(),
            url: "https://example.com/a".to_string(),
            source: "hn".to_string(),
            author: None,
            points: None,
            comments: None,
            snippet: String::new(),
            published_at: published_at.map(ToString::to_string),
            score: 1.0,
        };
        let mut items = vec![
            make_item("recent-iso", Some("2026-06-14T08:00:00Z")),
            make_item("recent-rfc", Some("Fri, 12 Jun 2026 08:00:00 GMT")),
            make_item("old-iso", Some("2026-05-01T08:00:00Z")),
            make_item("undated", None),
        ];
        filter_news_items_by_bounds(&mut items, from_d, to_d);
        let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["recent-iso", "recent-rfc", "undated"]);
    }
}
