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
        llms_txt: llms,
        llms_full_txt: llms_full,
        ai_json,
    })
}

async fn probe_single(fetcher: &dyn Fetcher, url: &str) -> GeoEndpointStatus {
    let req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        ..Default::default()
    };

    match fetcher.fetch(req).await {
        Ok(resp) if (200..300).contains(&resp.status) && !resp.body.is_empty() => {
            GeoEndpointStatus::Present
        }
        Ok(resp) if resp.status == 404 || resp.status == 410 => GeoEndpointStatus::Missing,
        Ok(_) | Err(_) => GeoEndpointStatus::Error,
    }
}
