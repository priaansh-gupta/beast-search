#![forbid(unsafe_code)]
//! 3-tier public/embed/dork endpoints for `bs x`, `bs linkedin`, `bs insta`, and `bs tiktok`
//! with strict domain validation, optional cookie configuration, and explicit diagnostics.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, HttpMethod, ImpersonateProfile};
use bs_extract::{Document, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::reddit_fallback::{is_ddg_bot_wall, unwrap_ddg_redirect};
use crate::session::SocialSessionConfig;
use crate::types::{
    AuthFallbackConfig, PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse,
};
use crate::util::{
    api_get, elapsed_ms, encode_param, fetch_json, public_html_get, truncate_chars,
    url_matches_domain,
};

/// Supported social platforms for `bs x`, `bs linkedin`, `bs insta`, and `bs tiktok`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformKind {
    /// X (formerly Twitter).
    X,
    /// LinkedIn.
    LinkedIn,
    /// Instagram.
    Instagram,
    /// TikTok.
    TikTok,
    /// Facebook.
    Facebook,
}

impl PlatformKind {
    /// Canonical lowercase platform identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::LinkedIn => "linkedin",
            Self::Instagram => "instagram",
            Self::TikTok => "tiktok",
            Self::Facebook => "facebook",
        }
    }

    /// Primary public domain for search dork queries.
    #[must_use]
    pub const fn domain(self) -> &'static str {
        match self {
            Self::X => "x.com",
            Self::LinkedIn => "linkedin.com",
            Self::Instagram => "instagram.com",
            Self::TikTok => "tiktok.com",
            Self::Facebook => "facebook.com",
        }
    }

    /// Allowed domains for strict `site:` dork hit validation.
    #[must_use]
    pub const fn allowed_domains(self) -> &'static [&'static str] {
        match self {
            Self::X => &["x.com", "twitter.com"],
            Self::LinkedIn => &["linkedin.com"],
            Self::Instagram => &["instagram.com"],
            Self::TikTok => &["tiktok.com"],
            Self::Facebook => &["facebook.com"],
        }
    }
}

/// Query parameters for platform search (`bs x`, `bs linkedin`, `bs insta`, `bs tiktok`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformQuery {
    /// Target social platform.
    pub platform: PlatformKind,
    /// Search query or direct public post/profile URL.
    pub query: String,
    /// Maximum results to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Optional cookie or CDP browser fallback configuration.
    #[serde(default)]
    pub auth: AuthFallbackConfig,
    /// When `true`, trims redundant URL/mode fields from outputs to reduce LLM token usage.
    #[serde(default)]
    pub text_only: bool,
}

const fn default_limit() -> usize {
    15
}

impl PlatformQuery {
    /// Creates a zero-auth public/dork platform query.
    #[must_use]
    pub fn new(platform: PlatformKind, query: impl Into<String>) -> Self {
        Self {
            platform,
            query: query.into(),
            limit: 15,
            auth: AuthFallbackConfig::default(),
            text_only: false,
        }
    }
}

const PLATFORM_LEG_TIMEOUT_MS: u64 = 6_000;

/// Normalized post, profile, or video result from a social platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformPost {
    /// Platform identifier (`"x"`, `"linkedin"`, `"instagram"`, `"tiktok"`).
    pub platform: String,
    /// Post title or author headline.
    pub title: String,
    /// Canonical URL.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// Author or handle if known.
    pub author: Option<String>,
    /// Extracted text snippet.
    pub snippet: String,
    /// Retrieval mode (`"public_dork"`, `"oembed"`, `"fxtwitter"`, `"syndication"`, `"og_jsonld"`, `"cookie"`, `"cdp"`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mode: String,
}

/// Searches X, LinkedIn, Instagram, or TikTok using a 3-tier public/embed/dork strategy.
pub async fn search_platform(
    fetcher: Arc<dyn Fetcher>,
    query: PlatformQuery,
) -> SocialResult<SocialSearchResponse<PlatformPost>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse::new(trimmed));
    }
    let started = Instant::now();
    let platform = query.platform.as_str();
    let session = SocialSessionConfig::from_env();
    let mut warnings = Vec::new();

    // Direct TikTok oEmbed via GET only for video URLs (never HEAD, since TikTok responds with 302 redirects).
    if query.platform == PlatformKind::TikTok && is_tiktok_video_url(trimmed) {
        let oembed_url = format!(
            "https://www.tiktok.com/oembed?url={}",
            encode_param(trimmed)
        );
        let mut req = api_get(oembed_url);
        req.method = HttpMethod::Get;
        req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
        session.apply_to_request(&mut req, platform, &query.auth.cookies);
        match fetcher.fetch(req).await {
            Ok(resp) if resp.status < 400 => {
                if resp.body.trim_ascii().is_empty() {
                    warnings.push(PlatformDiagnostic::SourceError {
                        platform: "tiktok".to_string(),
                        detail: "TikTok oEmbed returned an empty response body".to_string(),
                    });
                } else {
                    match serde_json::from_slice::<Value>(&resp.body) {
                        Ok(v) => {
                            let title = v
                                .get("title")
                                .and_then(Value::as_str)
                                .unwrap_or("TikTok Video")
                                .to_string();
                            let author = v
                                .get("author_name")
                                .and_then(Value::as_str)
                                .map(str::to_string);
                            return Ok(finish_platform_response(
                                trimmed,
                                vec![PlatformPost {
                                    platform: "tiktok".to_string(),
                                    title: title.clone(),
                                    url: trimmed.to_string(),
                                    author,
                                    snippet: title,
                                    mode: "oembed".to_string(),
                                }],
                                warnings,
                                started,
                                query.text_only,
                            ));
                        }
                        Err(err) => {
                            warnings.push(PlatformDiagnostic::SourceError {
                                platform: "tiktok".to_string(),
                                detail: format!("failed to parse TikTok oEmbed JSON: {err}"),
                            });
                        }
                    }
                }
            }
            Ok(resp) => {
                warnings.push(PlatformDiagnostic::SourceError {
                    platform: "tiktok".to_string(),
                    detail: format!("TikTok oEmbed returned HTTP {}", resp.status),
                });
            }
            Err(err) => {
                warnings.push(crate::util::error_to_diagnostic("tiktok", err.into()));
            }
        }
    }

    // Direct X/Twitter status or profile URL: FxTwitter -> cdn.syndication.twimg.com embed fallback (status only).
    if query.platform == PlatformKind::X
        && let Some((fx_url, tweet_id_opt)) = build_x_lookup_urls(trimmed)
    {
        let mut fx_req = api_get(fx_url);
        fx_req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
        session.apply_to_request(&mut fx_req, "x", &query.auth.cookies);
        match fetch_json::<Value>(&*fetcher, fx_req, "x").await {
            Ok(v) => {
                if let Some(post) =
                    parse_fxtwitter_post(&v, trimmed).or_else(|| parse_fxtwitter_user(&v, trimmed))
                {
                    return Ok(finish_platform_response(
                        trimmed,
                        vec![post],
                        warnings,
                        started,
                        query.text_only,
                    ));
                }
            }
            Err(err) => {
                warnings.push(crate::util::error_to_diagnostic("x", err));
            }
        }

        if let Some(tweet_id) = tweet_id_opt {
            let syn_url = format!(
                "https://cdn.syndication.twimg.com/tweet-result?id={}&token=0",
                encode_param(&tweet_id)
            );
            let mut syn_req = api_get(syn_url);
            syn_req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
            session.apply_to_request(&mut syn_req, "x", &query.auth.cookies);
            match fetch_json::<Value>(&*fetcher, syn_req, "x").await {
                Ok(v) => {
                    if let Some(post) = parse_syndication_post(&v, trimmed) {
                        return Ok(finish_platform_response(
                            trimmed,
                            vec![post],
                            warnings,
                            started,
                            query.text_only,
                        ));
                    }
                }
                Err(err) => {
                    warnings.push(crate::util::error_to_diagnostic("x", err));
                }
            }
        }
    }

    // Direct Instagram public web_profile_info probe (stealth TLS + X-IG-App-ID).
    if query.platform == PlatformKind::Instagram
        && let Some(handle) = extract_instagram_handle(trimmed)
    {
        let api_url = format!(
            "https://www.instagram.com/api/v1/users/web_profile_info/?username={}",
            encode_param(&handle)
        );
        let mut ig_req = api_get(api_url);
        ig_req.impersonate = ImpersonateProfile::Chrome;
        ig_req.stealthy_headers = true;
        ig_req
            .headers
            .push(("X-IG-App-ID".to_string(), "936619743392459".to_string()));
        session.apply_to_request(&mut ig_req, "instagram", &query.auth.cookies);
        match fetch_json::<Value>(&*fetcher, ig_req, "instagram").await {
            Ok(v) => {
                if let Some(post) = parse_ig_profile_info(&v, &handle, trimmed) {
                    return Ok(finish_platform_response(
                        trimmed,
                        vec![post],
                        warnings,
                        started,
                        query.text_only,
                    ));
                }
            }
            Err(err) => {
                warnings.push(crate::util::error_to_diagnostic("instagram", err));
            }
        }
    }

    // Direct public URL fetch with OG/JSON-LD metadata probe (and optional session cookies).
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let mut req = public_html_get(trimmed);
        if query.platform == PlatformKind::TikTok {
            req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
        }
        if matches!(
            query.platform,
            PlatformKind::X
                | PlatformKind::LinkedIn
                | PlatformKind::Instagram
                | PlatformKind::Facebook
        ) {
            req.impersonate = ImpersonateProfile::Chrome;
            req.stealthy_headers = true;
        }
        session.apply_to_request(&mut req, platform, &query.auth.cookies);
        let mode = if req.cookies.is_empty() {
            "og_jsonld"
        } else {
            "cookie"
        };
        let resp = match fetcher.fetch(req).await {
            Ok(resp) => resp,
            Err(
                bs_core::BeastError::HttpStatus(404)
                | bs_core::BeastError::Blocked {
                    status: Some(404), ..
                },
            ) => {
                warnings.push(PlatformDiagnostic::SourceError {
                    platform: platform.to_string(),
                    detail: format!(
                        "{platform} returned HTTP 404 (page not found or unavailable without login)"
                    ),
                });
                return Ok(finish_platform_response(
                    trimmed,
                    Vec::new(),
                    warnings,
                    started,
                    query.text_only,
                ));
            }
            Err(
                bs_core::BeastError::HttpStatus(401 | 403)
                | bs_core::BeastError::Blocked {
                    status: Some(401 | 403),
                    ..
                },
            ) => {
                warnings.push(auth_hint(platform, &query.auth, &session));
                let items = run_dork_search(
                    &*fetcher,
                    query.platform,
                    trimmed,
                    query.limit.clamp(1, 50),
                    &query.auth,
                    &session,
                )
                .await;
                return Ok(finish_platform_response(
                    trimmed,
                    items,
                    warnings,
                    started,
                    query.text_only,
                ));
            }
            Err(err) => return Err(err.into()),
        };
        if resp.status == 404 {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: platform.to_string(),
                detail: format!(
                    "{platform} returned HTTP 404 (page not found or unavailable without login)"
                ),
            });
            return Ok(finish_platform_response(
                trimmed,
                Vec::new(),
                warnings,
                started,
                query.text_only,
            ));
        }
        let body_str = String::from_utf8_lossy(&resp.body);
        let http_auth_blocked = resp.status == 401 || resp.status == 403;
        let final_url_auth_wall = resp.url.to_ascii_lowercase().contains("/authwall")
            || resp.url.to_ascii_lowercase().contains("/checkpoint/")
            || (platform == "linkedin" && resp.url.to_ascii_lowercase().contains("/login"));
        let page_auth_wall =
            !http_auth_blocked && (final_url_auth_wall || is_auth_wall(platform, &body_str));
        if http_auth_blocked {
            warnings.push(auth_hint(platform, &query.auth, &session));
            let items = run_dork_search(
                &*fetcher,
                query.platform,
                trimmed,
                query.limit.clamp(1, 50),
                &query.auth,
                &session,
            )
            .await;
            return Ok(finish_platform_response(
                trimmed,
                items,
                warnings,
                started,
                query.text_only,
            ));
        }
        if page_auth_wall {
            warnings.push(auth_hint(platform, &query.auth, &session));
            if platform != "instagram" {
                let items = run_dork_search(
                    &*fetcher,
                    query.platform,
                    trimmed,
                    query.limit.clamp(1, 50),
                    &query.auth,
                    &session,
                )
                .await;
                return Ok(finish_platform_response(
                    trimmed,
                    items,
                    warnings,
                    started,
                    query.text_only,
                ));
            }
        }

        if let Some(post) =
            extract_og_jsonld_post(&resp.body, trimmed, resp.charset.as_deref(), platform, mode)
        {
            if platform == "instagram" {
                let is_rich_profile = !page_auth_wall
                    || post.title.contains("(@")
                    || post.snippet.contains("Followers");
                warnings.retain(|w| {
                    !matches!(
                        w,
                        PlatformDiagnostic::SourceError { platform: p, detail }
                            if p == "instagram" && detail.contains("404")
                    ) && !(is_rich_profile
                        && matches!(
                            w,
                            PlatformDiagnostic::AuthRequired { platform: p, .. } if p == "instagram"
                        ))
                });
            }
            return Ok(finish_platform_response(
                trimmed,
                vec![post],
                warnings,
                started,
                query.text_only,
            ));
        }

        if !page_auth_wall {
            warnings.push(PlatformDiagnostic::SchemaChanged {
                platform: platform.to_string(),
                detail: "public page returned no OG/JSON-LD metadata or <title> (or only a bare placeholder shell); falling back to dork".to_string(),
            });
        }
        let items = run_dork_search(
            &*fetcher,
            query.platform,
            trimmed,
            query.limit.clamp(1, 50),
            &query.auth,
            &session,
        )
        .await;
        return Ok(finish_platform_response(
            trimmed,
            items,
            warnings,
            started,
            query.text_only,
        ));
    }

    // Default zero-auth domain-validated `site:` dork search via DuckDuckGo HTML.
    let dork = build_platform_dork(query.platform, trimmed);
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork)
    );
    let mut req = public_html_get(&dork_url);
    req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
    session.apply_to_request(&mut req, platform, &query.auth.cookies);
    let resp = match tokio::time::timeout(
        std::time::Duration::from_millis(PLATFORM_LEG_TIMEOUT_MS),
        fetcher.fetch(req),
    )
    .await
    {
        Ok(Ok(resp)) => resp,
        Ok(Err(
            bs_core::BeastError::HttpStatus(status @ (401 | 403 | 429))
            | bs_core::BeastError::Blocked {
                status: Some(status @ (401 | 403 | 429)),
                ..
            },
        )) => {
            warnings.push(dork_blocked_diagnostic(platform, Some(status)));
            return Ok(finish_platform_response(
                trimmed,
                Vec::new(),
                warnings,
                started,
                query.text_only,
            ));
        }
        Ok(Err(bs_core::BeastError::Timeout)) | Err(_) => {
            warnings.push(PlatformDiagnostic::SourceError {
                platform: platform.to_string(),
                detail: format!(
                    "public dork search for {platform} timed out after {PLATFORM_LEG_TIMEOUT_MS}ms; retry later or provide a direct URL"
                ),
            });
            return Ok(finish_platform_response(
                trimmed,
                Vec::new(),
                warnings,
                started,
                query.text_only,
            ));
        }
        Ok(Err(err)) => return Err(err.into()),
    };
    if matches!(resp.status, 202 | 401 | 403 | 429) {
        warnings.push(dork_blocked_diagnostic(platform, Some(resp.status)));
        return Ok(finish_platform_response(
            trimmed,
            Vec::new(),
            warnings,
            started,
            query.text_only,
        ));
    }
    let body = String::from_utf8_lossy(&resp.body);
    if is_ddg_bot_wall(&body) {
        warnings.push(dork_blocked_diagnostic(platform, None));
        return Ok(finish_platform_response(
            trimmed,
            Vec::new(),
            warnings,
            started,
            query.text_only,
        ));
    }

    let items = parse_dork_results(
        &resp.body,
        &dork_url,
        resp.charset.as_deref(),
        query.platform,
        query.limit.clamp(1, 50),
    );
    if items.is_empty() && !body.contains("No results") {
        warnings.push(PlatformDiagnostic::SchemaChanged {
            platform: platform.to_string(),
            detail: "public dork HTML yielded no domain-matched result selectors".to_string(),
        });
    }

    Ok(finish_platform_response(
        trimmed,
        items,
        warnings,
        started,
        query.text_only,
    ))
}

/// Trims redundant URL/mode metadata from a [`PlatformPost`] when `text_only` is requested.
#[must_use]
pub fn trim_platform_post_text_only(mut post: PlatformPost) -> PlatformPost {
    post.url.clear();
    post.mode.clear();
    post
}

fn finish_platform_response(
    query: &str,
    items: Vec<PlatformPost>,
    warnings: Vec<PlatformDiagnostic>,
    started: Instant,
    text_only: bool,
) -> SocialSearchResponse<PlatformPost> {
    let items = if text_only {
        items
            .into_iter()
            .map(trim_platform_post_text_only)
            .collect()
    } else {
        items
    };
    SocialSearchResponse {
        query: query.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    }
}

fn build_platform_dork(platform: PlatformKind, query: &str) -> String {
    let trimmed = query.trim();
    if platform == PlatformKind::X
        && let Some(handle) = trimmed.strip_prefix("from:")
    {
        let handle = handle.trim().trim_start_matches('@');
        if !handle.is_empty() && !handle.chars().any(char::is_whitespace) {
            return format!("site:x.com/{handle}");
        }
    }
    format!("site:{} {trimmed}", platform.domain())
}

async fn run_dork_search(
    fetcher: &dyn Fetcher,
    platform: PlatformKind,
    query: &str,
    limit: usize,
    auth: &AuthFallbackConfig,
    session: &SocialSessionConfig,
) -> Vec<PlatformPost> {
    let dork = build_platform_dork(platform, query);
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork)
    );
    let mut req = public_html_get(&dork_url);
    req.timeout_ms = PLATFORM_LEG_TIMEOUT_MS;
    session.apply_to_request(&mut req, platform.as_str(), &auth.cookies);
    if let Ok(dresp) = fetcher.fetch(req).await
        && dresp.status < 400
    {
        parse_dork_results(
            &dresp.body,
            &dork_url,
            dresp.charset.as_deref(),
            platform,
            limit,
        )
    } else {
        Vec::new()
    }
}

fn parse_dork_results(
    body: &[u8],
    base_url: &str,
    charset: Option<&str>,
    platform: PlatformKind,
    limit: usize,
) -> Vec<PlatformPost> {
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
            let href = unwrap_ddg_redirect(el.attr("href")?);
            // Strictly drop any hit whose URL does not match the target platform domain.
            if !url_matches_domain(&href, platform.allowed_domains()) {
                return None;
            }
            let title = el.text();
            if title.is_empty() || href.is_empty() {
                return None;
            }
            let snippet = snippets
                .get(idx)
                .map(|s| truncate_chars(s, 280))
                .unwrap_or_default();
            Some(PlatformPost {
                platform: platform.as_str().to_string(),
                title,
                url: href,
                author: None,
                snippet,
                mode: "public_dork".to_string(),
            })
        })
        .take(limit)
        .collect()
}

fn extract_og_jsonld_post(
    body: &[u8],
    url: &str,
    charset: Option<&str>,
    platform: &str,
    mode: &str,
) -> Option<PlatformPost> {
    let sel = Selector::parse_bytes(body, url, charset);
    let og_title = meta_content(&sel, "meta[property='og:title']")
        .or_else(|| meta_content(&sel, "meta[name='twitter:title']"));
    let og_desc = meta_content(&sel, "meta[property='og:description']")
        .or_else(|| meta_content(&sel, "meta[name='description']"))
        .or_else(|| meta_content(&sel, "meta[name='twitter:description']"));
    let (ld_title, ld_desc, ld_author) = extract_jsonld_metadata(&sel);

    let doc = Document::parse(body, url, charset);
    let page_title = doc.title();

    let title = og_title
        .or(ld_title)
        .or_else(|| (!page_title.is_empty()).then_some(page_title))?;
    let snippet = truncate_chars(&og_desc.or(ld_desc).unwrap_or_else(|| title.clone()), 400);
    if is_generic_platform_shell(platform, &title, &snippet) {
        return None;
    }

    Some(PlatformPost {
        platform: platform.to_string(),
        title,
        url: url.to_string(),
        author: ld_author,
        snippet,
        mode: mode.to_string(),
    })
}

fn is_generic_platform_shell(platform: &str, title: &str, snippet: &str) -> bool {
    let t = title.trim().to_ascii_lowercase();
    let s = snippet.trim().to_ascii_lowercase();
    match platform {
        "x" => {
            let bare_title = matches!(
                t.as_str(),
                "x" | "twitter"
                    | "x (formerly twitter)"
                    | "home / x"
                    | "x. it’s what’s happening / x"
                    | "x. it's what's happening / x"
            );
            let bare_snippet = s.is_empty()
                || s == t
                || matches!(s.as_str(), "x" | "twitter" | "x (formerly twitter)");
            bare_title && bare_snippet
        }
        "instagram" => {
            t == "instagram"
                && (s.is_empty() || s == t || s == "create an account or log in to instagram")
        }
        "tiktok" => {
            let bare_title = matches!(t.as_str(), "tiktok" | "tiktok - make your day");
            let bare_snippet = s.is_empty() || s == t || s == "tiktok - make your day";
            bare_title && bare_snippet
        }
        _ => false,
    }
}

fn dork_blocked_diagnostic(platform: &str, status: Option<u16>) -> PlatformDiagnostic {
    if status == Some(429) {
        return PlatformDiagnostic::RateLimited {
            platform: platform.to_string(),
            retry_after_secs: None,
        };
    }
    let suffix = status.map_or_else(String::new, |s| format!(" (HTTP {s})"));
    PlatformDiagnostic::SourceError {
        platform: platform.to_string(),
        detail: format!(
            "DuckDuckGo search fallback for {platform} was blocked by a bot-wall/rate-limit{suffix}; retry later or provide a direct URL"
        ),
    }
}

fn meta_content(sel: &Selector, css: &str) -> Option<String> {
    let els = sel.css(css).ok()?;
    for el in els {
        if let Some(val) = el.attr("content").map(str::trim).filter(|s| !s.is_empty()) {
            return Some(val.to_string());
        }
    }
    None
}

fn extract_jsonld_metadata(sel: &Selector) -> (Option<String>, Option<String>, Option<String>) {
    let Ok(scripts) = sel.css("script[type='application/ld+json']") else {
        return (None, None, None);
    };
    for script in scripts {
        let raw = script.text();
        let Ok(val) = serde_json::from_str::<Value>(raw.trim()) else {
            continue;
        };
        let title = val
            .get("name")
            .or_else(|| val.get("headline"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let desc = val
            .get("description")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let author = val
            .get("author")
            .and_then(|a| a.get("name").or(Some(a)))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if title.is_some() || desc.is_some() || author.is_some() {
            return (title, desc, author);
        }
    }
    (None, None, None)
}

fn parse_fxtwitter_post(v: &Value, raw_url: &str) -> Option<PlatformPost> {
    let tweet = v.get("tweet")?;
    let text = tweet
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let author = tweet
        .get("author")
        .and_then(|a| a.get("screen_name"))
        .and_then(Value::as_str)
        .map(|s| format!("@{s}"));
    let title = author.as_deref().map_or_else(
        || truncate_chars(&text, 100),
        |a| format!("{a}: {}", truncate_chars(&text, 80)),
    );
    Some(PlatformPost {
        platform: "x".to_string(),
        title,
        url: raw_url.to_string(),
        author,
        snippet: truncate_chars(&text, 280),
        mode: "fxtwitter".to_string(),
    })
}

fn parse_syndication_post(v: &Value, raw_url: &str) -> Option<PlatformPost> {
    let text = v
        .get("text")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())?
        .to_string();
    let author = v
        .get("user")
        .and_then(|u| u.get("screen_name"))
        .and_then(Value::as_str)
        .map(|s| format!("@{s}"));
    let title = author.as_deref().map_or_else(
        || truncate_chars(&text, 100),
        |a| format!("{a}: {}", truncate_chars(&text, 80)),
    );
    Some(PlatformPost {
        platform: "x".to_string(),
        title,
        url: raw_url.to_string(),
        author,
        snippet: truncate_chars(&text, 280),
        mode: "syndication".to_string(),
    })
}

fn is_tiktok_video_url(raw: &str) -> bool {
    if !url_matches_domain(raw, &["tiktok.com"]) {
        return false;
    }
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "vm.tiktok.com" || host == "vt.tiktok.com" {
        return true;
    }
    parsed.path().contains("/video/")
}

fn extract_instagram_handle(raw: &str) -> Option<String> {
    if !url_matches_domain(raw, &["instagram.com"]) {
        return None;
    }
    let parsed = url::Url::parse(raw.trim()).ok()?;
    let seg = parsed.path_segments()?.find(|s| !s.is_empty())?;
    let lower = seg.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "p" | "reel" | "reels" | "tv" | "stories" | "explore" | "accounts" | "direct"
    ) {
        return None;
    }
    Some(seg.trim_start_matches('@').to_string())
}

fn parse_ig_profile_info(v: &Value, handle: &str, raw_url: &str) -> Option<PlatformPost> {
    let user = v.pointer("/data/user")?;
    let full_name = user
        .get("full_name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(handle);
    let bio = user
        .get("biography")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let followers = user
        .pointer("/edge_followed_by/count")
        .and_then(Value::as_u64);
    let snippet = match followers {
        Some(f) if !bio.is_empty() => format!("{f} followers — {}", truncate_chars(bio, 300)),
        Some(f) => format!("{f} followers"),
        None => truncate_chars(bio, 300),
    };
    Some(PlatformPost {
        platform: "instagram".to_string(),
        title: format!("{full_name} (@{handle})"),
        url: raw_url.to_string(),
        author: Some(format!("@{handle}")),
        snippet,
        mode: "ig_profile_api".to_string(),
    })
}

fn parse_fxtwitter_user(v: &Value, raw_url: &str) -> Option<PlatformPost> {
    let user = v.get("user")?;
    let screen_name = user
        .get("screen_name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())?;
    let name = user
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(screen_name);
    let bio = user
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let followers = user.get("followers").and_then(Value::as_u64);
    let snippet = match followers {
        Some(f) if !bio.is_empty() => format!("{f} followers — {}", truncate_chars(bio, 260)),
        Some(f) => format!("{f} followers"),
        None => truncate_chars(bio, 280),
    };
    Some(PlatformPost {
        platform: "x".to_string(),
        title: format!("{name} (@{screen_name})"),
        url: raw_url.to_string(),
        author: Some(format!("@{screen_name}")),
        snippet,
        mode: "fxtwitter".to_string(),
    })
}

fn build_x_lookup_urls(raw: &str) -> Option<(String, Option<String>)> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "x.com" && host != "www.x.com" && host != "twitter.com" && host != "www.twitter.com"
    {
        return None;
    }
    let segs: Vec<&str> = parsed.path_segments()?.filter(|s| !s.is_empty()).collect();
    if segs.len() >= 3 && segs[1].eq_ignore_ascii_case("status") && !segs[2].is_empty() {
        let id = segs[2].to_string();
        return Some((
            format!("https://api.fxtwitter.com/{}/status/{id}", segs[0]),
            Some(id),
        ));
    }
    if segs.len() == 1 {
        let handle = segs[0].trim_start_matches('@');
        let lower = handle.to_ascii_lowercase();
        if !handle.is_empty()
            && !matches!(
                lower.as_str(),
                "home" | "explore" | "notifications" | "messages" | "search" | "i" | "settings"
            )
        {
            return Some((format!("https://api.fxtwitter.com/{handle}"), None));
        }
    }
    None
}

fn is_auth_wall(platform: &str, html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("authwall")
        || lower.contains("checkpoint/challenge")
        || lower.contains("anomaly-modal")
        || (platform == "linkedin"
            && (lower.contains("sign in to linkedin")
                || lower.contains("join linkedin")
                || lower.contains("linkedin.com/uas/login")
                || lower.contains("session_key")))
        || (platform == "instagram" && lower.contains("login/?next="))
        || (platform == "x" && lower.contains("log in to x"))
}

fn auth_hint(
    platform: &str,
    auth: &AuthFallbackConfig,
    session: &SocialSessionConfig,
) -> PlatformDiagnostic {
    let mode_hint = if auth.cdp_endpoint.is_some() {
        "CDP endpoint configured but session is unauthenticated"
    } else if !auth.cookies.is_empty() || session.has_auth_for(platform) {
        "provided cookies were rejected or expired"
    } else {
        "supply optional session cookies or --cdp browser fallback"
    };
    PlatformDiagnostic::AuthRequired {
        platform: platform.to_string(),
        hint: format!("{platform} gated by auth/bot wall; {mode_hint}"),
    }
}

/// Public zero-key Bluesky XRPC API base URL.
pub const BLUESKY_PUBLIC_API_BASE: &str = "https://public.api.bsky.app/xrpc";

/// Builds a public zero-key Bluesky post search XRPC URL (`public.api.bsky.app`).
#[must_use]
pub fn build_bluesky_search_url(query: &str, limit: usize) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || limit == 0 {
        return None;
    }
    let capped = limit.clamp(1, 100);
    Some(format!(
        "{BLUESKY_PUBLIC_API_BASE}/app.bsky.feed.searchPosts?q={}&limit={capped}",
        encode_param(trimmed)
    ))
}

/// Parses a public Bluesky `app.bsky.feed.searchPosts` JSON payload into [`PlatformPost`] items.
#[must_use]
pub fn parse_bluesky_posts_json(val: &Value, limit: usize) -> Vec<PlatformPost> {
    let Some(posts) = val.get("posts").and_then(Value::as_array) else {
        return Vec::new();
    };
    posts
        .iter()
        .take(limit)
        .filter_map(|p| {
            let text = p
                .pointer("/record/text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())?;
            let handle = p
                .pointer("/author/handle")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let uri = p.get("uri").and_then(Value::as_str).unwrap_or("");
            let rkey = uri.rsplit('/').next().unwrap_or("");
            let url = match (handle, rkey) {
                (Some(h), k) if !k.is_empty() => {
                    format!("https://bsky.app/profile/{h}/post/{k}")
                }
                _ => uri.to_string(),
            };
            let title = handle.map_or_else(
                || truncate_chars(text, 100),
                |h| format!("@{h}: {}", truncate_chars(text, 80)),
            );
            Some(PlatformPost {
                platform: "bluesky".to_string(),
                title,
                url,
                author: handle.map(|h| format!("@{h}")),
                snippet: truncate_chars(text, 280),
                mode: "bluesky_xrpc".to_string(),
            })
        })
        .collect()
}

/// Validates and normalizes a bare public host name (no scheme, path, query, or whitespace).
fn normalize_public_host(raw: &str) -> Option<String> {
    let host = raw
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    if host.is_empty()
        || !host.contains('.')
        || host.contains('/')
        || host.contains('?')
        || host.contains('#')
        || host.contains('@')
        || host.chars().any(char::is_whitespace)
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return None;
    }
    Some(host)
}

/// Builds a public zero-key Mastodon trends API URL (`statuses`, `tags`, or `links`).
#[must_use]
pub fn build_mastodon_trends_url(instance: &str, kind: &str, limit: usize) -> Option<String> {
    let host = normalize_public_host(instance)?;
    let endpoint = match kind.trim().to_ascii_lowercase().as_str() {
        "statuses" | "posts" => "statuses",
        "tags" | "hashtags" => "tags",
        "links" | "articles" => "links",
        _ => return None,
    };
    let capped = limit.clamp(1, 40);
    Some(format!(
        "https://{host}/api/v1/trends/{endpoint}?limit={capped}"
    ))
}

/// Parses a Mastodon `/api/v1/trends/{statuses|tags|links}` JSON array into [`PlatformPost`] items.
#[must_use]
pub fn parse_mastodon_trends_json(val: &Value, instance: &str, limit: usize) -> Vec<PlatformPost> {
    let Some(items) = val.as_array() else {
        return Vec::new();
    };
    let host = normalize_public_host(instance).unwrap_or_else(|| instance.trim().to_string());
    items
        .iter()
        .take(limit)
        .filter_map(|item| {
            // Status object
            if let Some(content) = item.get("content").and_then(Value::as_str) {
                let plain = crate::util::strip_html_tags(content);
                let acct = item
                    .pointer("/account/acct")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let url = item
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let title = acct.map_or_else(
                    || truncate_chars(&plain, 100),
                    |a| format!("@{a}: {}", truncate_chars(&plain, 80)),
                );
                return Some(PlatformPost {
                    platform: "mastodon".to_string(),
                    title,
                    url,
                    author: acct.map(|a| format!("@{a}")),
                    snippet: truncate_chars(&plain, 280),
                    mode: "mastodon_trends".to_string(),
                });
            }
            // Tag or link object
            let name = item
                .get("title")
                .or_else(|| item.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())?;
            let url = item
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("https://{host}/tags/{name}"));
            let snippet = item
                .get("description")
                .and_then(Value::as_str)
                .map(|d| truncate_chars(d, 280))
                .unwrap_or_else(|| format!("Trending on {host}: {name}"));
            Some(PlatformPost {
                platform: "mastodon".to_string(),
                title: name.to_string(),
                url,
                author: None,
                snippet,
                mode: "mastodon_trends".to_string(),
            })
        })
        .collect()
}

/// Builds a public zero-key Telegram `/s/` web preview URL for a channel handle or `t.me` URL.
#[must_use]
pub fn build_telegram_preview_url(channel: &str) -> Option<String> {
    let raw = channel.trim();
    let stripped = raw
        .strip_prefix("https://t.me/s/")
        .or_else(|| raw.strip_prefix("http://t.me/s/"))
        .or_else(|| raw.strip_prefix("https://t.me/"))
        .or_else(|| raw.strip_prefix("http://t.me/"))
        .or_else(|| raw.strip_prefix("t.me/s/"))
        .or_else(|| raw.strip_prefix("t.me/"))
        .unwrap_or(raw)
        .trim_start_matches('@')
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    if stripped.len() < 3
        || stripped.len() > 64
        || !stripped
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(format!("https://t.me/s/{stripped}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn platform_dork_filters_domains_and_uses_tiktok_get_oembed() {
        let dork_html = r#"<html><body>
            <div class="result"><a class="result__a" href="https://spam.example.com/fake">Spam</a><div class="result__snippet">drop me</div></div>
            <div class="result"><a class="result__a" href="https://x.com/rustlang/status/1">Rust 1.98</a><div class="result__snippet">Released today!</div></div>
            <div class="result"><a class="result__a" href="https://twitter.com/rustlang/status/2">Mirror</a><div class="result__snippet">Also allowed</div></div>
        </body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("html.duckduckgo.com", dork_html)
                .with_json(
                    "tiktok.com/oembed",
                    r#"{"title":"Rust CLI Demo","author_name":"ferris"}"#,
                ),
        );

        let x_res = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::X, "rust 1.98"),
        )
        .await
        .expect("x");
        assert_eq!(x_res.items.len(), 2);
        assert!(x_res.items.iter().all(|i| i.mode == "public_dork"));
        assert!(
            x_res
                .items
                .iter()
                .all(|i| !i.url.contains("spam.example.com"))
        );

        let tt_res = search_platform(
            mock.clone(),
            PlatformQuery::new(
                PlatformKind::TikTok,
                "https://www.tiktok.com/@ferris/video/123",
            ),
        )
        .await
        .expect("tiktok");
        mock.assert_no_fallbacks();
        let tt_req = mock
            .recorded_requests()
            .into_iter()
            .find(|r| r.url.contains("tiktok.com/oembed"))
            .expect("tiktok request");
        assert_eq!(tt_req.method, HttpMethod::Get);
        assert_eq!(tt_res.items[0].mode, "oembed");
        assert_eq!(tt_res.items[0].author.as_deref(), Some("ferris"));
    }

    #[tokio::test]
    async fn x_status_falls_back_from_fxtwitter_to_syndication() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("api.fxtwitter.com", 502, "text/plain", "bad gateway")
                .with_json(
                    "cdn.syndication.twimg.com/tweet-result",
                    r#"{"text":"Hello from syndication","user":{"screen_name":"ferris"}}"#,
                ),
        );

        let res = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::X, "https://x.com/ferris/status/12345"),
        )
        .await
        .expect("x syndication");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].mode, "syndication");
        assert_eq!(res.items[0].author.as_deref(), Some("@ferris"));
    }

    #[tokio::test]
    async fn linkedin_and_insta_probe_og_and_jsonld_metadata() {
        let li_html = r#"<html><head>
            <meta property="og:title" content="Ferris Crab - Engineer" />
            <meta property="og:description" content="Systems programmer in Rust" />
            <script type="application/ld+json">{"@type":"Person","name":"Ferris Crab","author":{"name":"Ferris"}}</script>
        </head><body></body></html>"#;
        let ig_html = r#"<html><head>
            <meta property="og:title" content="@ferris on Instagram" />
            <meta name="description" content="Crab photos" />
        </head><body></body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("linkedin.com/in/ferris", li_html)
                .with_html("instagram.com/ferris", ig_html),
        );

        let li = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::LinkedIn, "https://www.linkedin.com/in/ferris"),
        )
        .await
        .expect("li");
        assert_eq!(li.items.len(), 1);
        assert_eq!(li.items[0].mode, "og_jsonld");
        assert_eq!(li.items[0].author.as_deref(), Some("Ferris"));
        assert!(li.items[0].snippet.contains("Systems programmer"));

        let ig = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::Instagram, "https://www.instagram.com/ferris"),
        )
        .await
        .expect("ig");
        mock.assert_no_fallbacks();
        assert_eq!(ig.items.len(), 1);
        assert_eq!(ig.items[0].mode, "og_jsonld");
        assert_eq!(ig.items[0].snippet, "Crab photos");
    }

    #[tokio::test]
    async fn platform_authwall_and_schema_change_emit_explicit_diagnostics() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("linkedin.com", "<html><body>authwall sign in</body></html>")
                .with_html(
                    "html.duckduckgo.com",
                    "<html><body><div>changed markup</div></body></html>",
                ),
        );

        let li = search_platform(
            mock.clone(),
            PlatformQuery::new(
                PlatformKind::LinkedIn,
                "https://www.linkedin.com/in/someone",
            ),
        )
        .await
        .expect("li");
        assert!(matches!(
            li.warnings.first(),
            Some(PlatformDiagnostic::AuthRequired { platform, .. }) if platform == "linkedin"
        ));

        let ig = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::Instagram, "rust"),
        )
        .await
        .expect("ig");
        mock.assert_no_fallbacks();
        assert!(matches!(
            ig.warnings.first(),
            Some(PlatformDiagnostic::SchemaChanged { platform, .. }) if platform == "instagram"
        ));
    }

    #[tokio::test]
    async fn instagram_profile_api_and_facebook_probe_use_stealth_tls() {
        let fb_html = r#"<html><head>
            <meta property="og:title" content="Beast Labs" />
            <meta property="og:description" content="Open search engine" />
        </head><body></body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "instagram.com/api/v1/users/web_profile_info/",
                    r#"{"data":{"user":{"full_name":"Ferris Crab","biography":"Rust mascot","edge_followed_by":{"count":4200}}}}"#,
                )
                .with_html("facebook.com/beastlabs", fb_html),
        );

        let ig = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::Instagram, "https://www.instagram.com/ferris/"),
        )
        .await
        .expect("ig profile api");
        assert_eq!(ig.items.len(), 1);
        assert_eq!(ig.items[0].mode, "ig_profile_api");
        assert_eq!(ig.items[0].author.as_deref(), Some("@ferris"));
        assert!(ig.items[0].snippet.contains("4200 followers"));

        let fb = search_platform(
            mock.clone(),
            PlatformQuery::new(PlatformKind::Facebook, "https://www.facebook.com/beastlabs"),
        )
        .await
        .expect("fb");
        assert_eq!(fb.items.len(), 1);
        assert_eq!(fb.items[0].mode, "og_jsonld");
        assert_eq!(fb.items[0].title, "Beast Labs");

        let reqs = mock.recorded_requests();
        assert!(reqs.iter().any(|r| {
            r.url.contains("web_profile_info")
                && r.impersonate == ImpersonateProfile::Chrome
                && r.stealthy_headers
                && r.headers
                    .iter()
                    .any(|(k, v)| k == "X-IG-App-ID" && v == "936619743392459")
        }));
        assert!(reqs.iter().any(|r| {
            r.url.contains("facebook.com/beastlabs")
                && r.impersonate == ImpersonateProfile::Chrome
                && r.stealthy_headers
        }));
    }

    #[tokio::test]
    async fn x_bare_placeholder_shell_is_rejected_with_warning() {
        let shell_html = r#"<html><head>
            <title>X</title>
            <meta property="og:title" content="X" />
        </head><body></body></html>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("x.com/someuser", shell_html)
                .with_html(
                    "html.duckduckgo.com",
                    "<html><body>No results</body></html>",
                ),
        );

        let res = search_platform(
            mock,
            PlatformQuery::new(PlatformKind::X, "https://x.com/someuser"),
        )
        .await
        .expect("x shell");

        assert!(
            res.items.is_empty(),
            "bare X shell must not be returned as a valid post: {:?}",
            res.items
        );
        assert!(
            !res.warnings.is_empty(),
            "expected diagnostic warning when X returns a bare placeholder shell"
        );
    }

    #[tokio::test]
    async fn platform_dork_bot_wall_is_not_mislabeled_as_auth_required() {
        let bot_wall_html =
            r#"<html><body><div class="anomaly-modal">Unusual traffic</div></body></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("html.duckduckgo.com", bot_wall_html));

        let res = search_platform(mock, PlatformQuery::new(PlatformKind::X, "rustlang"))
            .await
            .expect("x dork bot-wall");

        assert!(res.items.is_empty());
        assert!(
            !res.warnings
                .iter()
                .any(|w| matches!(w, PlatformDiagnostic::AuthRequired { .. })),
            "DDG bot-wall must not be mislabeled as AuthRequired: {:?}",
            res.warnings
        );
        assert!(res.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { detail, .. }
                if detail.contains("blocked") && detail.contains("bot-wall")
        )));
    }

    #[tokio::test]
    async fn instagram_login_next_preserves_partial_og_with_warning() {
        let ig_html = r#"<html><head>
            <meta property="og:title" content="Ferris on Instagram: &quot;Hello Rust!&quot;" />
            <meta property="og:description" content="120 likes, 5 comments - Ferris" />
        </head><body><a href="/accounts/login/?next=/p/abc123/">Log in</a></body></html>"#;
        let mock = Arc::new(MockFetcher::new().with_html("instagram.com/p/abc123", ig_html));

        let res = search_platform(
            mock,
            PlatformQuery::new(
                PlatformKind::Instagram,
                "https://www.instagram.com/p/abc123/",
            ),
        )
        .await
        .expect("ig partial og");

        assert_eq!(res.items.len(), 1);
        assert!(res.items[0].title.contains("Ferris on Instagram"));
        assert!(res.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::AuthRequired { platform, .. } if platform == "instagram"
        )));
    }

    #[tokio::test]
    async fn linkedin_and_facebook_404_return_structured_diagnostic_empty() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("linkedin.com/in/missing", 404, "text/html", "not found")
                .with_status("facebook.com/missing", 404, "text/html", "not found"),
        );

        let li = search_platform(
            mock.clone(),
            PlatformQuery::new(
                PlatformKind::LinkedIn,
                "https://www.linkedin.com/in/missing",
            ),
        )
        .await
        .expect("li 404");
        assert!(li.items.is_empty());
        assert!(li.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "linkedin" && detail.contains("404")
        )));

        let fb = search_platform(
            mock,
            PlatformQuery::new(PlatformKind::Facebook, "https://www.facebook.com/missing"),
        )
        .await
        .expect("fb 404");
        assert!(fb.items.is_empty());
        assert!(fb.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "facebook" && detail.contains("404")
        )));
    }

    #[test]
    fn text_only_platform_post_omits_empty_url_and_mode() {
        let post = trim_platform_post_text_only(PlatformPost {
            platform: "instagram".to_string(),
            title: "NASA".to_string(),
            url: "https://www.instagram.com/nasa/".to_string(),
            author: Some("@nasa".to_string()),
            snippet: "Space".to_string(),
            mode: "og_jsonld".to_string(),
        });
        let json = serde_json::to_value(&post).expect("serialize");
        assert!(json.get("url").is_none(), "expected url omitted: {json}");
        assert!(json.get("mode").is_none(), "expected mode omitted: {json}");
    }

    #[test]
    fn tiktok_oembed_restricted_to_video_urls() {
        assert!(is_tiktok_video_url(
            "https://www.tiktok.com/@nasa/video/1234567890"
        ));
        assert!(is_tiktok_video_url("https://vm.tiktok.com/ZM12345/"));
        assert!(is_tiktok_video_url("https://vt.tiktok.com/ZS12345/"));
        assert!(!is_tiktok_video_url("https://www.tiktok.com/@nasa"));
    }

    #[test]
    fn x_lookup_supports_profiles_and_rewrites_from_dork() {
        assert_eq!(
            build_x_lookup_urls("https://x.com/rustlang"),
            Some(("https://api.fxtwitter.com/rustlang".to_string(), None))
        );
        assert_eq!(
            build_x_lookup_urls("https://x.com/rustlang/status/12345"),
            Some((
                "https://api.fxtwitter.com/rustlang/status/12345".to_string(),
                Some("12345".to_string())
            ))
        );
        assert_eq!(
            build_platform_dork(PlatformKind::X, "from:rustlang"),
            "site:x.com/rustlang"
        );
    }

    #[tokio::test]
    async fn platform_dork_timeout_returns_empty_with_warning() {
        struct TimeoutFetcher;
        #[async_trait::async_trait]
        impl Fetcher for TimeoutFetcher {
            async fn fetch(
                &self,
                _req: bs_core::traits::FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                Err(bs_core::BeastError::Timeout)
            }
        }

        let res = search_platform(
            Arc::new(TimeoutFetcher),
            PlatformQuery::new(PlatformKind::X, "rust"),
        )
        .await
        .expect("dork timeout should return graceful empty response");
        assert!(res.items.is_empty());
        assert!(res.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "x" && detail.contains("timed out")
        )));
    }

    #[tokio::test]
    async fn platform_limit_zero_short_circuits_without_fetching() {
        struct PanicFetcher;
        #[async_trait::async_trait]
        impl Fetcher for PanicFetcher {
            async fn fetch(
                &self,
                _req: bs_core::traits::FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                panic!("must not fetch when limit == 0");
            }
        }

        for kind in [
            PlatformKind::X,
            PlatformKind::Instagram,
            PlatformKind::Facebook,
        ] {
            let mut q = PlatformQuery::new(kind, "rust");
            q.limit = 0;
            let res = search_platform(Arc::new(PanicFetcher), q)
                .await
                .expect("limit 0 returns empty response");
            assert!(res.items.is_empty());
            assert!(res.warnings.is_empty());
            assert_eq!(res.elapsed_ms, 0);
        }
    }

    #[test]
    fn bluesky_mastodon_and_telegram_helpers_parse_cleanly() {
        let bsky_url = build_bluesky_search_url("rust async", 10).expect("bsky url");
        assert!(bsky_url.starts_with("https://public.api.bsky.app/xrpc/app.bsky.feed.searchPosts"));
        let bsky_json: Value = serde_json::from_str(
            r#"{"posts":[{"uri":"at://did:plc:abc/app.bsky.feed.post/3k123","author":{"handle":"ferris.bsky.social"},"record":{"text":"Hello Bluesky!"}}]}"#,
        )
        .expect("bsky json");
        let bsky_posts = parse_bluesky_posts_json(&bsky_json, 5);
        assert_eq!(bsky_posts.len(), 1);
        assert_eq!(
            bsky_posts[0].url,
            "https://bsky.app/profile/ferris.bsky.social/post/3k123"
        );
        assert_eq!(bsky_posts[0].author.as_deref(), Some("@ferris.bsky.social"));

        let masto_url = build_mastodon_trends_url("mastodon.social", "statuses", 5).expect("masto");
        assert_eq!(
            masto_url,
            "https://mastodon.social/api/v1/trends/statuses?limit=5"
        );
        assert!(build_mastodon_trends_url("evil/path", "statuses", 5).is_none());
        let masto_json: Value = serde_json::from_str(
            r#"[{"url":"https://mastodon.social/@rust/1","account":{"acct":"rust"},"content":"<p>Rust 2026</p>"}]"#,
        )
        .expect("masto json");
        let masto_posts = parse_mastodon_trends_json(&masto_json, "mastodon.social", 5);
        assert_eq!(masto_posts.len(), 1);
        assert_eq!(masto_posts[0].snippet, "Rust 2026");

        assert_eq!(
            build_telegram_preview_url("@rustlang_news").as_deref(),
            Some("https://t.me/s/rustlang_news")
        );
        assert_eq!(
            build_telegram_preview_url("https://t.me/rustlang_news/42").as_deref(),
            Some("https://t.me/s/rustlang_news")
        );
        assert!(build_telegram_preview_url("ab").is_none());
    }

    #[test]
    fn linkedin_authwall_phrases_detected() {
        assert!(is_auth_wall(
            "linkedin",
            "<html><title>Sign In to LinkedIn</title><input name=\"session_key\"/></html>"
        ));
        assert!(is_auth_wall(
            "linkedin",
            "<html><body>Join LinkedIn to view profile</body></html>"
        ));
        assert!(!is_auth_wall(
            "linkedin",
            "<html><body>Public engineering blog post</body></html>"
        ));
    }
}
