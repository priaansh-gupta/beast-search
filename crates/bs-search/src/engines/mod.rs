#![forbid(unsafe_code)]
//! Search engine adapter registry, CAPTCHA/429 detection, and SERP fetching.

pub mod archive_org;
pub mod bing;
pub mod ddg;
pub mod marginalia;
pub mod meta;
pub mod mojeek_startpage;
pub mod openlibrary;
pub mod searxng;
pub mod stackexchange;
pub mod wiby;
pub mod wikidata;
pub mod wikipedia;
pub mod yahoo;

pub use meta::{run_meta_search, run_meta_search_filtered};

/// Canonical names of all supported search engine adapters (including optional `searxng`).
pub const KNOWN_ENGINE_NAMES: &[&str] = &[
    "duckduckgo",
    "bing",
    "yahoo",
    "startpage",
    "mojeek",
    "ddg_instant",
    "wiby",
    "wikipedia",
    "marginalia",
    "archive_org",
    "stackexchange",
    "wikidata",
    "openlibrary",
    "searxng",
];

use bs_core::{
    BeastError, FetchRequest, FetchResponse, Fetcher, HttpMethod, ImpersonateProfile,
    fallback::detect_bot_check,
    traits::{SearchHit, SearchInfobox},
};
use tokio::time::Instant;

use crate::health::EngineHealth;

/// Output produced by a single search engine adapter invocation.
#[derive(Debug, Clone, Default)]
pub struct EngineOutput {
    /// Ranked hits returned by the engine (index 0 = rank 1).
    pub hits: Vec<SearchHit>,
    /// Direct instant answers returned by the engine.
    pub answers: Vec<String>,
    /// Knowledge panel / infobox entries returned by the engine.
    pub infoboxes: Vec<SearchInfobox>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EngineKind {
    Web,
    Knowledge,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum EngineMode {
    Ddg,
    Html {
        url_fn: fn(&str) -> String,
        parse_fn: fn(&str, &str) -> Vec<SearchHit>,
        profile: ImpersonateProfile,
    },
    Json {
        url_fn: fn(&str) -> String,
        parse_fn: fn(&[u8]) -> EngineOutput,
    },
}

#[derive(Debug, Clone, Copy)]
pub(super) struct EngineSpec {
    pub(super) name: &'static str,
    pub(super) kind: EngineKind,
    pub(super) weight: f64,
    pub(super) mode: EngineMode,
}

pub(super) const ENGINE_SPECS: &[EngineSpec] = &[
    EngineSpec {
        name: "duckduckgo",
        kind: EngineKind::Web,
        weight: 1.2,
        mode: EngineMode::Ddg,
    },
    EngineSpec {
        name: "bing",
        kind: EngineKind::Web,
        weight: 1.1,
        mode: EngineMode::Html {
            url_fn: bing::bing_search_url,
            parse_fn: bing::parse_bing_html,
            profile: ImpersonateProfile::Firefox,
        },
    },
    EngineSpec {
        name: "yahoo",
        kind: EngineKind::Web,
        weight: 0.95,
        mode: EngineMode::Html {
            url_fn: yahoo::yahoo_search_url,
            parse_fn: yahoo::parse_yahoo_html,
            profile: ImpersonateProfile::Firefox,
        },
    },
    EngineSpec {
        name: "startpage",
        kind: EngineKind::Web,
        weight: 1.0,
        mode: EngineMode::Html {
            url_fn: mojeek_startpage::startpage_search_url,
            parse_fn: mojeek_startpage::parse_startpage_html,
            profile: ImpersonateProfile::Chrome,
        },
    },
    EngineSpec {
        name: "mojeek",
        kind: EngineKind::Web,
        weight: 0.9,
        mode: EngineMode::Html {
            url_fn: mojeek_startpage::mojeek_search_url,
            parse_fn: mojeek_startpage::parse_mojeek_html,
            profile: ImpersonateProfile::Firefox,
        },
    },
    EngineSpec {
        name: "ddg_instant",
        kind: EngineKind::Knowledge,
        weight: 0.8,
        mode: EngineMode::Json {
            url_fn: ddg::ddg_instant_url,
            parse_fn: ddg::parse_ddg_instant,
        },
    },
    EngineSpec {
        name: "wiby",
        kind: EngineKind::Web,
        weight: 0.55,
        mode: EngineMode::Json {
            url_fn: wiby::wiby_search_url,
            parse_fn: wiby::parse_wiby_json,
        },
    },
    EngineSpec {
        name: "wikipedia",
        kind: EngineKind::Knowledge,
        weight: 0.85,
        mode: EngineMode::Json {
            url_fn: wikipedia::wikipedia_search_url,
            parse_fn: wikipedia::parse_wikipedia_json,
        },
    },
    EngineSpec {
        name: "marginalia",
        kind: EngineKind::Web,
        weight: 0.75,
        mode: EngineMode::Json {
            url_fn: marginalia::marginalia_search_url,
            parse_fn: marginalia::parse_marginalia_json,
        },
    },
    EngineSpec {
        name: "archive_org",
        kind: EngineKind::Knowledge,
        weight: 0.65,
        mode: EngineMode::Json {
            url_fn: archive_org::archive_org_search_url,
            parse_fn: archive_org::parse_archive_org_json,
        },
    },
    EngineSpec {
        name: "stackexchange",
        kind: EngineKind::Knowledge,
        weight: 0.8,
        mode: EngineMode::Json {
            url_fn: stackexchange::stackexchange_search_url,
            parse_fn: stackexchange::parse_stackexchange_json,
        },
    },
    EngineSpec {
        name: "wikidata",
        kind: EngineKind::Knowledge,
        weight: 0.7,
        mode: EngineMode::Json {
            url_fn: wikidata::wikidata_search_url,
            parse_fn: wikidata::parse_wikidata_json,
        },
    },
    EngineSpec {
        name: "openlibrary",
        kind: EngineKind::Knowledge,
        weight: 0.65,
        mode: EngineMode::Json {
            url_fn: openlibrary::openlibrary_search_url,
            parse_fn: openlibrary::parse_openlibrary_json,
        },
    },
];

/// Detects CAPTCHA, HTTP 429/403/202, or bot-interstitial markers in a SERP response.
#[must_use]
pub fn detect_engine_block(resp: &FetchResponse) -> Option<&'static str> {
    if resp.status == 429 {
        return Some("HTTP 429");
    }
    if resp.status == 202 {
        return Some("HTTP 202");
    }
    if resp.status == 503 {
        return Some("HTTP 503");
    }
    if resp.status == 401 {
        return Some("HTTP 401");
    }
    if resp.status == 403 {
        return Some("HTTP 403");
    }
    if let Some(marker) = detect_bot_check(&resp.body) {
        return Some(marker);
    }
    let text = String::from_utf8_lossy(&resp.body);
    let lower = text.to_ascii_lowercase();
    if lower.contains("<title>captcha</title>")
        || lower.contains("captcha-wrap")
        || lower.contains("startpage blocked")
        || lower.contains("anomaly.js")
        || lower.contains("unfortunately, bots use duckduckgo")
        || lower.contains("g-recaptcha")
        || lower.contains("hcaptcha")
    {
        return Some("CAPTCHA");
    }
    None
}

async fn execute_serp_request(
    fetcher: &dyn Fetcher,
    health: &EngineHealth,
    engine: &'static str,
    mut req: FetchRequest,
    impersonate: ImpersonateProfile,
    deadline: Instant,
) -> std::result::Result<FetchResponse, String> {
    if let Some(reason) = health.check_breaker(engine).await {
        return Err(format!("cooldown ({reason})"));
    }
    if health.acquire_token(engine, deadline).await.is_err() {
        return Err("rate limited".to_string());
    }

    let remaining_ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis()
        .max(1) as u64;

    req.impersonate = impersonate;
    req.stealthy_headers = false;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.max_bytes = 512 * 1024;
    req.timeout_ms = remaining_ms;
    req.headers
        .push(("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()));
    if matches!(
        engine,
        "wikipedia" | "wikidata" | "archive_org" | "stackexchange" | "marginalia" | "openlibrary"
    ) {
        req.headers
            .push(("User-Agent".to_string(), bs_core::USER_AGENT.to_string()));
    }
    if engine == "marginalia" {
        req.headers
            .push(("API-Key".to_string(), marginalia::marginalia_api_key()));
    }

    match fetcher.fetch(req).await {
        Ok(resp) => {
            if let Some(reason) = detect_engine_block(&resp) {
                let retry_after = resp
                    .headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                    .map(|(_, v)| v.as_str());
                health
                    .trip_breaker_with_retry_after(engine, reason, retry_after)
                    .await;
                return Err(reason.to_string());
            }
            if resp.status >= 400 {
                return Err(format!("HTTP {}", resp.status));
            }
            Ok(resp)
        }
        Err(BeastError::Blocked { reason, .. }) => {
            health.trip_breaker(engine, &reason).await;
            Err(reason)
        }
        Err(BeastError::Timeout) => Err("timeout".to_string()),
        Err(err) => Err(err.to_string()),
    }
}

pub(super) async fn fetch_serp(
    fetcher: &dyn Fetcher,
    health: &EngineHealth,
    engine: &'static str,
    url: String,
    impersonate: ImpersonateProfile,
    deadline: Instant,
) -> std::result::Result<FetchResponse, String> {
    let req = FetchRequest::get(url);
    execute_serp_request(fetcher, health, engine, req, impersonate, deadline).await
}

pub(super) async fn fetch_serp_post(
    fetcher: &dyn Fetcher,
    health: &EngineHealth,
    engine: &'static str,
    url: String,
    form_body: Vec<u8>,
    impersonate: ImpersonateProfile,
    deadline: Instant,
) -> std::result::Result<FetchResponse, String> {
    let mut req = FetchRequest::get(url);
    req.method = HttpMethod::Post;
    req.content_type = Some("application/x-www-form-urlencoded".to_string());
    req.body = Some(form_body);
    req.headers.push((
        "Referer".to_string(),
        "https://lite.duckduckgo.com/".to_string(),
    ));
    req.headers.push((
        "Origin".to_string(),
        "https://lite.duckduckgo.com".to_string(),
    ));
    execute_serp_request(fetcher, health, engine, req, impersonate, deadline).await
}

pub(super) async fn run_html_engine(
    fetcher: &dyn Fetcher,
    health: &EngineHealth,
    engine: &'static str,
    url: String,
    impersonate: ImpersonateProfile,
    deadline: Instant,
    parser: fn(&str, &str) -> Vec<SearchHit>,
) -> std::result::Result<EngineOutput, String> {
    let resp = fetch_serp(fetcher, health, engine, url, impersonate, deadline).await?;
    let html = String::from_utf8_lossy(&resp.body);
    let hits = parser(&html, &resp.url);
    if hits.is_empty() {
        let diag = match engine {
            "mojeek" | "startpage" => mojeek_startpage::diagnose_empty_html(engine, &html),
            "yahoo" => yahoo::diagnose_empty_yahoo_html(&html),
            _ => "no results".to_string(),
        };
        Err(diag)
    } else {
        Ok(EngineOutput {
            hits,
            ..EngineOutput::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use async_trait::async_trait;
    use bs_core::Result;

    use super::*;

    struct RetryAfterFetcher;

    #[async_trait]
    impl Fetcher for RetryAfterFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            Ok(FetchResponse {
                url: req.url,
                status: 429,
                content_type: "text/html".to_string(),
                charset: Some("utf-8".to_string()),
                headers: vec![("Retry-After".to_string(), "180".to_string())],
                body: bytes::Bytes::new(),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn execute_serp_request_passes_retry_after_header_to_breaker() {
        let health = EngineHealth::new(Duration::from_secs(60));
        let deadline = Instant::now() + Duration::from_secs(2);
        let err = execute_serp_request(
            &RetryAfterFetcher,
            &health,
            "bing",
            FetchRequest::get("https://www.bing.com/search?q=rust"),
            ImpersonateProfile::Firefox,
            deadline,
        )
        .await
        .expect_err("429 should return Err");
        assert_eq!(err, "HTTP 429");
        let snap = health.snapshot().await;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        // 180s Retry-After must extend beyond the default 60s cooldown.
        assert!(snap["bing"].until_epoch_ms > now_ms + 120_000);
    }
}
