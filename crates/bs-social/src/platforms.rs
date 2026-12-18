#![forbid(unsafe_code)]
//! Zero-auth public/dork endpoints for `bs x`, `bs linkedin`, `bs insta`, and `bs tiktok`
//! with explicit `AuthRequired`/`SchemaChanged` diagnostics and optional cookie/CDP fallback.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use bs_extract::{Document, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::reddit_fallback::unwrap_ddg_redirect;
use crate::types::{
    AuthFallbackConfig, PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse,
};
use crate::util::{api_get, elapsed_ms, encode_param, fetch_json, public_html_get, truncate_chars};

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
        }
    }
}

/// Normalized post, profile, or video result from a social platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformPost {
    /// Platform identifier (`"x"`, `"linkedin"`, `"instagram"`, `"tiktok"`).
    pub platform: String,
    /// Post title or author headline.
    pub title: String,
    /// Canonical URL.
    pub url: String,
    /// Author or handle if known.
    pub author: Option<String>,
    /// Extracted text snippet.
    pub snippet: String,
    /// Retrieval mode (`"public_dork"`, `"oembed"`, `"cookie"`, `"cdp"`).
    pub mode: String,
}

/// Searches X, LinkedIn, Instagram, or TikTok using zero-auth public/dork endpoints by default.
pub async fn search_platform(
    fetcher: Arc<dyn Fetcher>,
    query: PlatformQuery,
) -> SocialResult<SocialSearchResponse<PlatformPost>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let platform = query.platform.as_str();
    let mut warnings = Vec::new();

    // Direct TikTok oEmbed when a TikTok URL is provided.
    if query.platform == PlatformKind::TikTok
        && (trimmed.starts_with("https://www.tiktok.com/")
            || trimmed.starts_with("https://tiktok.com/"))
    {
        let oembed_url = format!(
            "https://www.tiktok.com/oembed?url={}",
            encode_param(trimmed)
        );
        match fetch_json::<Value>(&*fetcher, api_get(oembed_url), "tiktok").await {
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
                return Ok(SocialSearchResponse {
                    query: trimmed.to_string(),
                    items: vec![PlatformPost {
                        platform: "tiktok".to_string(),
                        title: title.clone(),
                        url: trimmed.to_string(),
                        author,
                        snippet: title,
                        mode: "oembed".to_string(),
                    }],
                    warnings,
                    elapsed_ms: elapsed_ms(started),
                });
            }
            Err(err) => {
                warnings.push(crate::util::error_to_diagnostic("tiktok", err));
            }
        }
    }

    // Direct FxTwitter lookup when an X / Twitter status URL is provided.
    if query.platform == PlatformKind::X
        && let Some(fx_url) = build_fxtwitter_url(trimmed)
    {
        match fetch_json::<Value>(&*fetcher, api_get(fx_url), "x").await {
            Ok(v) => {
                if let Some(tweet) = v.get("tweet") {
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
                    return Ok(SocialSearchResponse {
                        query: trimmed.to_string(),
                        items: vec![PlatformPost {
                            platform: "x".to_string(),
                            title,
                            url: trimmed.to_string(),
                            author,
                            snippet: truncate_chars(&text, 280),
                            mode: "fxtwitter".to_string(),
                        }],
                        warnings,
                        elapsed_ms: elapsed_ms(started),
                    });
                }
            }
            Err(err) => {
                warnings.push(crate::util::error_to_diagnostic("x", err));
            }
        }
    }

    // Direct public URL fetch if user passed an explicit URL (with optional cookie fallback).
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let mut req = public_html_get(trimmed);
        req.cookies = query.auth.cookies.clone();
        let mode = if req.cookies.is_empty() {
            "public_url"
        } else {
            "cookie"
        };
        let resp = fetcher.fetch(req).await?;
        let auth_blocked = resp.status == 401 || resp.status == 403 || {
            let body = String::from_utf8_lossy(&resp.body);
            is_auth_wall(platform, &body)
        };
        if auth_blocked {
            warnings.push(auth_hint(platform, &query.auth));
            // Fall back to `site:` dork search for public index snippets.
            let dork = format!("site:{} {}", query.platform.domain(), trimmed);
            let dork_url = format!(
                "https://html.duckduckgo.com/html/?q={}",
                encode_param(&dork)
            );
            let items = if let Ok(dresp) = fetcher.fetch(public_html_get(&dork_url)).await
                && dresp.status < 400
            {
                parse_dork_results(
                    &dresp.body,
                    &dork_url,
                    dresp.charset.as_deref(),
                    platform,
                    query.limit.clamp(1, 50),
                )
            } else {
                Vec::new()
            };
            return Ok(SocialSearchResponse {
                query: trimmed.to_string(),
                items,
                warnings,
                elapsed_ms: elapsed_ms(started),
            });
        }
        let doc = Document::parse(&resp.body, trimmed, resp.charset.as_deref());
        let title = doc.title();
        if title.is_empty() {
            warnings.push(PlatformDiagnostic::SchemaChanged {
                platform: platform.to_string(),
                detail: "public page returned empty <title>; DOM schema may require JS/CDP"
                    .to_string(),
            });
            return Ok(SocialSearchResponse {
                query: trimmed.to_string(),
                items: Vec::new(),
                warnings,
                elapsed_ms: elapsed_ms(started),
            });
        }
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: vec![PlatformPost {
                platform: platform.to_string(),
                title: title.clone(),
                url: trimmed.to_string(),
                author: None,
                snippet: title,
                mode: mode.to_string(),
            }],
            warnings,
            elapsed_ms: elapsed_ms(started),
        });
    }

    // Default zero-auth public dork query via DuckDuckGo HTML.
    let dork = format!("site:{} {}", query.platform.domain(), trimmed);
    let dork_url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        encode_param(&dork)
    );
    let mut req = public_html_get(&dork_url);
    req.cookies = query.auth.cookies.clone();
    let resp = fetcher.fetch(req).await?;
    if resp.status == 401 || resp.status == 403 {
        warnings.push(auth_hint(platform, &query.auth));
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings,
            elapsed_ms: elapsed_ms(started),
        });
    }
    let body = String::from_utf8_lossy(&resp.body);
    if is_auth_wall(platform, &body) {
        warnings.push(auth_hint(platform, &query.auth));
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings,
            elapsed_ms: elapsed_ms(started),
        });
    }

    let items = parse_dork_results(
        &resp.body,
        &dork_url,
        resp.charset.as_deref(),
        platform,
        query.limit.clamp(1, 50),
    );
    if items.is_empty() && !body.contains("No results") {
        warnings.push(PlatformDiagnostic::SchemaChanged {
            platform: platform.to_string(),
            detail: "public dork HTML yielded no recognizable result selectors".to_string(),
        });
    }

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

fn parse_dork_results(
    body: &[u8],
    base_url: &str,
    charset: Option<&str>,
    platform: &str,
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
        .take(limit)
        .filter_map(|(idx, el)| {
            let href = unwrap_ddg_redirect(el.attr("href")?);
            let title = el.text();
            if title.is_empty() || href.is_empty() {
                return None;
            }
            let snippet = snippets
                .get(idx)
                .map(|s| truncate_chars(s, 280))
                .unwrap_or_default();
            Some(PlatformPost {
                platform: platform.to_string(),
                title,
                url: href,
                author: None,
                snippet,
                mode: "public_dork".to_string(),
            })
        })
        .collect()
}

fn build_fxtwitter_url(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "x.com" && host != "www.x.com" && host != "twitter.com" && host != "www.twitter.com"
    {
        return None;
    }
    let segs: Vec<&str> = parsed.path_segments()?.collect();
    if segs.len() >= 3 && segs[1].eq_ignore_ascii_case("status") && !segs[2].is_empty() {
        return Some(format!(
            "https://api.fxtwitter.com/{}/status/{}",
            segs[0], segs[2]
        ));
    }
    None
}

fn is_auth_wall(platform: &str, html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("authwall")
        || lower.contains("checkpoint/challenge")
        || lower.contains("anomaly-modal")
        || (platform == "instagram" && lower.contains("login/?next="))
        || (platform == "x" && lower.contains("log in to x"))
}

fn auth_hint(platform: &str, auth: &AuthFallbackConfig) -> PlatformDiagnostic {
    let mode_hint = if auth.cdp_endpoint.is_some() {
        "CDP endpoint configured but session is unauthenticated"
    } else if !auth.cookies.is_empty() {
        "provided cookies were rejected or expired"
    } else {
        "supply session cookies or --cdp browser fallback"
    };
    PlatformDiagnostic::AuthRequired {
        platform: platform.to_string(),
        hint: format!("{platform} gated by auth/bot wall; {mode_hint}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn platform_dork_extracts_public_results_and_tiktok_oembed() {
        let dork_html = r#"<html><body>
            <div class="result"><a class="result__a" href="https://x.com/rustlang/status/1">Rust 1.98</a><div class="result__snippet">Released today!</div></div>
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
        assert_eq!(x_res.items.len(), 1);
        assert_eq!(x_res.items[0].mode, "public_dork");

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
        assert_eq!(tt_res.items[0].mode, "oembed");
        assert_eq!(tt_res.items[0].author.as_deref(), Some("ferris"));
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
}
