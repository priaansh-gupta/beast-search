//! Single-pass `RobotsRules::parse_multi` for 12+ AI bots and GEO endpoint checks.

use std::collections::BTreeMap;

use bs_core::{
    Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};

/// Canonical list of 12+ AI crawlers evaluated in single-pass `robots.txt` analysis.
pub const AI_BOTS: &[&str] = &[
    "GPTBot",
    "ChatGPT-User",
    "OAI-SearchBot",
    "ClaudeBot",
    "anthropic-ai",
    "PerplexityBot",
    "GoogleOther",
    "Google-Extended",
    "Amazonbot",
    "Applebot-Extended",
    "Bytespider",
    "CCBot",
];

/// Crawl permission status for a specific bot on `/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotAccessStatus {
    /// Bot is allowed to crawl `/`.
    Allowed,
    /// Bot is blocked from crawling `/`.
    Blocked,
}

/// Presence status of a GEO discovery file (`/llms.txt`, `/llms-full.txt`, `/.well-known/ai.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeoEndpointStatus {
    /// Endpoint returned HTTP 200 with non-empty content.
    Present,
    /// Endpoint returned HTTP 404/410 or was absent.
    Missing,
    /// Endpoint failed with another HTTP error or transport failure.
    Error,
}

/// Functional classification for an AI crawler token in `robots.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiBotRole {
    /// Retrieval / search indexing bot powering cited live answers.
    SearchRetrieval,
    /// Model training / corpus harvesting crawler.
    Training,
    /// User-triggered live fetch on behalf of an interactive prompt.
    UserTriggered,
}

/// Metadata entry for a tracked AI crawler token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiBotToken {
    /// Exact `User-agent` token matched case-insensitively in `robots.txt`.
    pub token: &'static str,
    /// Operator / vendor publishing the crawler.
    pub vendor: &'static str,
    /// Primary operational role.
    pub role: AiBotRole,
}

/// 22-token AI Search vs AI Training crawler matrix.
pub const AI_BOT_MATRIX: &[AiBotToken] = &[
    AiBotToken {
        token: "OAI-SearchBot",
        vendor: "OpenAI",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "GPTBot",
        vendor: "OpenAI",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "ChatGPT-User",
        vendor: "OpenAI",
        role: AiBotRole::UserTriggered,
    },
    AiBotToken {
        token: "Claude-SearchBot",
        vendor: "Anthropic",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "ClaudeBot",
        vendor: "Anthropic",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Claude-User",
        vendor: "Anthropic",
        role: AiBotRole::UserTriggered,
    },
    AiBotToken {
        token: "anthropic-ai",
        vendor: "Anthropic",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "PerplexityBot",
        vendor: "Perplexity",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "Perplexity-User",
        vendor: "Perplexity",
        role: AiBotRole::UserTriggered,
    },
    AiBotToken {
        token: "Google-Extended",
        vendor: "Google",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "GoogleOther",
        vendor: "Google",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Googlebot",
        vendor: "Google",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "Bingbot",
        vendor: "Microsoft",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "Applebot",
        vendor: "Apple",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "Applebot-Extended",
        vendor: "Apple",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Amazonbot",
        vendor: "Amazon",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "CCBot",
        vendor: "Common Crawl",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Bytespider",
        vendor: "ByteDance",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Meta-ExternalAgent",
        vendor: "Meta",
        role: AiBotRole::Training,
    },
    AiBotToken {
        token: "Meta-ExternalFetcher",
        vendor: "Meta",
        role: AiBotRole::UserTriggered,
    },
    AiBotToken {
        token: "DuckAssistBot",
        vendor: "DuckDuckGo",
        role: AiBotRole::SearchRetrieval,
    },
    AiBotToken {
        token: "cohere-ai",
        vendor: "Cohere",
        role: AiBotRole::Training,
    },
];

/// Single crawler evaluation result in the 22-token AI bot matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiBotMatrixEntry {
    /// Crawler `User-agent` token.
    pub token: String,
    /// Crawler vendor.
    pub vendor: String,
    /// Operational role (`SearchRetrieval`, `Training`, or `UserTriggered`).
    pub role: AiBotRole,
    /// Resolved root access status.
    pub status: BotAccessStatus,
}

/// Summary report distinguishing AI Search/Retrieval bots from AI Training bots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiBotMatrixReport {
    /// Whether `robots.txt` was parsed.
    pub found: bool,
    /// Whether `User-agent: *` disallows `/`.
    pub wildcard_disallow_all: bool,
    /// Per-token evaluation rows (22 entries for [`AI_BOT_MATRIX`]).
    pub entries: Vec<AiBotMatrixEntry>,
    /// Allowed search/retrieval crawlers.
    pub search_allowed: usize,
    /// Blocked search/retrieval crawlers.
    pub search_blocked: usize,
    /// Allowed training crawlers.
    pub training_allowed: usize,
    /// Blocked training crawlers.
    pub training_blocked: usize,
    /// Allowed user-triggered fetchers.
    pub user_triggered_allowed: usize,
    /// Blocked user-triggered fetchers.
    pub user_triggered_blocked: usize,
    /// Sitemap URLs declared in `robots.txt`.
    pub sitemaps: Vec<String>,
}

/// Offline validation result for `/llms.txt` and `/.well-known/ai.json` content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiDiscoveryCheck {
    /// Whether `/llms.txt` is present and contains non-empty text.
    pub llms_txt_present: bool,
    /// Whether `/llms.txt` starts with or includes a Markdown H1 (`# ...`).
    pub llms_txt_has_heading: bool,
    /// Whether `/.well-known/ai.json` is present and parses as a JSON object.
    pub ai_json_valid: bool,
    /// Readiness score in `[0, 100]`.
    pub score: u8,
}

/// Analyzes `robots.txt` against the 22-token AI Search vs AI Training matrix.
#[must_use]
pub fn analyze_ai_bot_matrix(content: &str) -> AiBotMatrixReport {
    let tokens: Vec<&str> = AI_BOT_MATRIX.iter().map(|b| b.token).collect();
    let parsed = RobotsRules::parse_multi(content, &tokens);

    let mut entries = Vec::with_capacity(AI_BOT_MATRIX.len());
    let mut search_allowed = 0;
    let mut search_blocked = 0;
    let mut training_allowed = 0;
    let mut training_blocked = 0;
    let mut user_triggered_allowed = 0;
    let mut user_triggered_blocked = 0;

    for bot in AI_BOT_MATRIX {
        let status = parsed
            .ai_bot_status
            .get(bot.token)
            .copied()
            .unwrap_or(BotAccessStatus::Allowed);
        match (bot.role, status) {
            (AiBotRole::SearchRetrieval, BotAccessStatus::Allowed) => search_allowed += 1,
            (AiBotRole::SearchRetrieval, BotAccessStatus::Blocked) => search_blocked += 1,
            (AiBotRole::Training, BotAccessStatus::Allowed) => training_allowed += 1,
            (AiBotRole::Training, BotAccessStatus::Blocked) => training_blocked += 1,
            (AiBotRole::UserTriggered, BotAccessStatus::Allowed) => user_triggered_allowed += 1,
            (AiBotRole::UserTriggered, BotAccessStatus::Blocked) => user_triggered_blocked += 1,
        }
        entries.push(AiBotMatrixEntry {
            token: bot.token.to_string(),
            vendor: bot.vendor.to_string(),
            role: bot.role,
            status,
        });
    }

    AiBotMatrixReport {
        found: parsed.found,
        wildcard_disallow_all: parsed.wildcard_disallow_all,
        entries,
        search_allowed,
        search_blocked,
        training_allowed,
        training_blocked,
        user_triggered_allowed,
        user_triggered_blocked,
        sitemaps: parsed.sitemaps,
    }
}

/// Validates optional `/llms.txt` and `/.well-known/ai.json` payloads.
#[must_use]
pub fn check_ai_discovery_content(
    llms_txt: Option<&str>,
    ai_json: Option<&str>,
) -> AiDiscoveryCheck {
    let llms_trimmed = llms_txt.map(str::trim).filter(|s| !s.is_empty());
    let llms_txt_present = llms_trimmed.is_some();
    let llms_txt_has_heading =
        llms_trimmed.is_some_and(|s| s.lines().any(|l| l.trim_start().starts_with("# ")));

    let ai_json_valid = ai_json
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some_and(|raw| {
            serde_json::from_str::<serde_json::Value>(raw).is_ok_and(|v| v.is_object())
        });

    let mut score = 0u8;
    if llms_txt_present {
        score = score.saturating_add(35);
    }
    if llms_txt_has_heading {
        score = score.saturating_add(25);
    }
    if ai_json_valid {
        score = score.saturating_add(40);
    }

    AiDiscoveryCheck {
        llms_txt_present,
        llms_txt_has_heading,
        ai_json_valid,
        score,
    }
}

/// Returns `true` when at least one GEO discovery endpoint is present.
#[must_use]
pub fn has_any_geo_endpoint(report: &GeoEndpointsReport) -> bool {
    report.llms_txt == GeoEndpointStatus::Present
        || report.llms_full_txt == GeoEndpointStatus::Present
        || report.ai_json == GeoEndpointStatus::Present
}

/// Parsed `robots.txt` summary across `*` and all tracked AI bots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobotsAudit {
    /// Whether `robots.txt` was found (HTTP 200 or provided).
    pub found: bool,
    /// Whether `User-agent: *` disallows `/`.
    pub wildcard_disallow_all: bool,
    /// Per-AI-bot access status (`Allowed` or `Blocked`).
    pub ai_bot_status: BTreeMap<String, BotAccessStatus>,
    /// Sitemap URLs declared in `robots.txt`.
    pub sitemaps: Vec<String>,
}

/// GEO discovery endpoints status bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoEndpointsReport {
    /// `/llms.txt` status.
    pub llms_txt: GeoEndpointStatus,
    /// `/llms-full.txt` status.
    pub llms_full_txt: GeoEndpointStatus,
    /// `/.well-known/ai.json` status.
    pub ai_json: GeoEndpointStatus,
}

#[derive(Debug, Default, Clone)]
struct RuleSet {
    allow_root: Option<bool>,
    has_disallow_all: bool,
}

/// Single-pass `robots.txt` parser evaluating `*` and multiple user-agents simultaneously.
pub struct RobotsRules;

impl RobotsRules {
    /// Parses `robots.txt` in a single pass and resolves root access for `*` and `agents`.
    #[must_use]
    pub fn parse_multi(content: &str, agents: &[&str]) -> RobotsAudit {
        let stripped = content.strip_prefix('\u{feff}').unwrap_or(content);
        let mut group_rules: BTreeMap<String, RuleSet> = BTreeMap::new();
        let mut current_agents: Vec<String> = Vec::new();
        let mut seen_directive = false;
        let mut sitemaps = Vec::new();

        for raw_line in stripped.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((field_raw, val_raw)) = line.split_once(':') else {
                continue;
            };
            let field = field_raw.trim().to_ascii_lowercase();
            let val = val_raw.trim();

            if field == "sitemap" {
                if !val.is_empty() && !sitemaps.iter().any(|s| s == val) {
                    sitemaps.push(val.to_string());
                }
                continue;
            }

            if field == "user-agent" {
                if seen_directive && !current_agents.is_empty() {
                    current_agents.clear();
                    seen_directive = false;
                }
                if !val.is_empty() {
                    current_agents.push(val.to_ascii_lowercase());
                }
                continue;
            }

            if current_agents.is_empty() {
                continue;
            }
            seen_directive = true;

            if field == "disallow" {
                for ua in &current_agents {
                    let entry = group_rules.entry(ua.clone()).or_default();
                    if val == "/" {
                        entry.has_disallow_all = true;
                        entry.allow_root = Some(false);
                    } else if val.is_empty() && entry.allow_root.is_none() {
                        entry.allow_root = Some(true);
                    }
                }
            } else if field == "allow" {
                for ua in &current_agents {
                    let entry = group_rules.entry(ua.clone()).or_default();
                    if val == "/" || val.is_empty() {
                        entry.allow_root = Some(true);
                    }
                }
            }
        }

        let wildcard_disallow_all = group_rules
            .get("*")
            .is_some_and(|r| r.has_disallow_all && r.allow_root != Some(true));

        let mut ai_bot_status = BTreeMap::new();
        for &bot in agents {
            let key = bot.to_ascii_lowercase();
            let allowed = if let Some(rule) = group_rules.get(&key) {
                rule.allow_root.unwrap_or(!rule.has_disallow_all)
            } else {
                !wildcard_disallow_all
            };
            ai_bot_status.insert(
                bot.to_string(),
                if allowed {
                    BotAccessStatus::Allowed
                } else {
                    BotAccessStatus::Blocked
                },
            );
        }

        RobotsAudit {
            found: true,
            wildcard_disallow_all,
            ai_bot_status,
            sitemaps,
        }
    }
}

/// Probes `/llms.txt`, `/llms-full.txt`, and `/.well-known/ai.json` for a base URL.
pub async fn probe_geo_endpoints(
    fetcher: &dyn Fetcher,
    base_url: &str,
) -> Result<GeoEndpointsReport> {
    let base = base_url.trim_end_matches('/');
    let llms_url = format!("{base}/llms.txt");
    let llms_full_url = format!("{base}/llms-full.txt");
    let ai_json_url = format!("{base}/.well-known/ai.json");
    let (llms, llms_full, ai_json) = tokio::join!(
        probe_single(fetcher, &llms_url),
        probe_single(fetcher, &llms_full_url),
        probe_single(fetcher, &ai_json_url),
    );

    Ok(GeoEndpointsReport {
        llms_txt: llms?,
        llms_full_txt: llms_full?,
        ai_json: ai_json?,
    })
}

async fn probe_single(fetcher: &dyn Fetcher, url: &str) -> Result<GeoEndpointStatus> {
    let req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 512 * 1024,
        ..Default::default()
    };

    match fetcher.fetch(req).await {
        Ok(resp) if (200..300).contains(&resp.status) && !resp.body.is_empty() => {
            Ok(GeoEndpointStatus::Present)
        }
        Ok(resp) if resp.status == 404 || resp.status == 410 => Ok(GeoEndpointStatus::Missing),
        Err(bs_core::BeastError::HttpStatus(404 | 410)) => Ok(GeoEndpointStatus::Missing),
        Err(
            err @ (bs_core::BeastError::NonPublicAddress(_) | bs_core::BeastError::InvalidUrl(_)),
        ) => Err(err),
        Ok(_) | Err(_) => Ok(GeoEndpointStatus::Error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_bot_matrix_has_22_unique_tokens() {
        assert_eq!(AI_BOT_MATRIX.len(), 22);
        let mut seen = std::collections::BTreeSet::new();
        for bot in AI_BOT_MATRIX {
            assert!(
                seen.insert(bot.token.to_ascii_lowercase()),
                "duplicate bot token: {}",
                bot.token
            );
        }
    }

    #[test]
    fn ai_bot_matrix_distinguishes_search_from_training() {
        let robots = "\
User-agent: GPTBot
Disallow: /

User-agent: ClaudeBot
Disallow: /

User-agent: CCBot
Disallow: /

User-agent: Google-Extended
Disallow: /

User-agent: OAI-SearchBot
Allow: /

User-agent: Claude-SearchBot
Allow: /

User-agent: PerplexityBot
Allow: /

Sitemap: https://example.com/sitemap.xml
";
        let report = analyze_ai_bot_matrix(robots);
        assert!(report.found);
        assert!(!report.wildcard_disallow_all);
        assert_eq!(report.entries.len(), 22);
        assert_eq!(report.training_blocked, 4);
        assert_eq!(report.search_blocked, 0);
        assert_eq!(report.search_allowed, 7);
        assert_eq!(report.sitemaps, vec!["https://example.com/sitemap.xml"]);

        let status_of = |tok: &str| {
            report
                .entries
                .iter()
                .find(|e| e.token == tok)
                .map(|e| e.status)
        };
        assert_eq!(status_of("OAI-SearchBot"), Some(BotAccessStatus::Allowed));
        assert_eq!(
            status_of("Claude-SearchBot"),
            Some(BotAccessStatus::Allowed)
        );
        assert_eq!(status_of("PerplexityBot"), Some(BotAccessStatus::Allowed));
        assert_eq!(status_of("GPTBot"), Some(BotAccessStatus::Blocked));
        assert_eq!(status_of("ClaudeBot"), Some(BotAccessStatus::Blocked));
        assert_eq!(status_of("CCBot"), Some(BotAccessStatus::Blocked));
        assert_eq!(status_of("Google-Extended"), Some(BotAccessStatus::Blocked));
    }

    #[test]
    fn ai_discovery_content_scores_valid_and_missing() {
        let ok = check_ai_discovery_content(
            Some("# Example Docs\n\n> Summary\n"),
            Some(r#"{"name":"Example","version":"1.0"}"#),
        );
        assert!(ok.llms_txt_present);
        assert!(ok.llms_txt_has_heading);
        assert!(ok.ai_json_valid);
        assert_eq!(ok.score, 100);

        let partial = check_ai_discovery_content(Some("Plain text without heading"), Some("[]"));
        assert!(partial.llms_txt_present);
        assert!(!partial.llms_txt_has_heading);
        assert!(!partial.ai_json_valid);
        assert_eq!(partial.score, 35);

        let empty = check_ai_discovery_content(None, None);
        assert_eq!(empty.score, 0);
    }

    #[test]
    fn geo_endpoint_helper_detects_presence() {
        let missing = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Missing,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Error,
        };
        assert!(!has_any_geo_endpoint(&missing));

        let present = GeoEndpointsReport {
            llms_txt: GeoEndpointStatus::Present,
            llms_full_txt: GeoEndpointStatus::Missing,
            ai_json: GeoEndpointStatus::Missing,
        };
        assert!(has_any_geo_endpoint(&present));
    }

    #[tokio::test]
    async fn probe_geo_endpoints_propagates_ssrf_errors() {
        use async_trait::async_trait;
        use bs_core::{BeastError, traits::FetchResponse};

        struct SsrfFetcher;
        #[async_trait]
        impl Fetcher for SsrfFetcher {
            async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
                Err(BeastError::NonPublicAddress(req.url))
            }
        }

        let err = probe_geo_endpoints(&SsrfFetcher, "http://127.0.0.1")
            .await
            .expect_err("SSRF error must propagate from geo endpoint probes");
        assert!(matches!(err, BeastError::NonPublicAddress(_)));
    }
}
