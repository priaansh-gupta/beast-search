#![forbid(unsafe_code)]
//! Zero-key multi-platform community and social discovery.
//!
//! Discovers public communities across Discord, Meta Threads, WhatsApp Channels,
//! Reddit, Facebook Groups, X Communities/Lists, Lemmy, Matrix, Slack, and forums
//! without mandatory API keys, cookie scrapers, login-wall scraping, or Turnstile/
//! CAPTCHA bypasses.
//!
//! ## Overlay Support
//! Optional user-supplied overlay files named **`communities`** (`communities.toml`
//! or `communities.json` with a `[[communities]]` array) are loaded fail-safely via
//! [`bs_core::overlay`]. Missing or malformed overlays never fail discovery; embedded
//! defaults remain active.
//!
//! ## Explicitly Excluded / Gated Hosts
//! This module never queries Disboard, Top.gg, `discord.com/servers` (Turnstile-gated),
//! or enumerates `chat.whatsapp.com` private group invite links.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::Fetcher;
use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::reddit_fallback::unwrap_ddg_redirect;
use crate::types::{SocialError, SocialResult};
use crate::util::{
    api_get, canonicalize_url, elapsed_ms, encode_param, fetch_json, fetch_text, public_html_get,
    truncate_chars, url_matches_domain,
};

/// Overlay name passed to [`bs_core::overlay::load_overlay_dir`].
pub const COMMUNITIES_OVERLAY_NAME: &str = "communities";

/// TOML/JSON collection key inside the `"communities"` overlay.
pub const COMMUNITIES_OVERLAY_COLLECTION: &str = "communities";

/// Maximum bytes read from a single WhatsApp Channel SSR HTML response (300 KB).
pub const MAX_WHATSAPP_OG_BYTES: usize = 300 * 1024;

/// Default maximum Discord invite API hydrations per discovery run.
pub const DEFAULT_MAX_DISCORD_HYDRATIONS: usize = 8;

/// Hard upper bound on Discord invite API hydrations per discovery run.
pub const MAX_DISCORD_HYDRATIONS_CAP: usize = 20;

/// Polite delay between consecutive Discord invite API hydration calls.
const DISCORD_HYDRATION_DELAY: Duration = Duration::from_millis(120);

/// Hard timeout applied to each individual upstream fetch in `discover_communities`.
const PER_FETCH_TIMEOUT: Duration = Duration::from_millis(2_500);

/// Overall wall-clock deadline for a single `discover_communities` call.
const OVERALL_DEADLINE: Duration = Duration::from_millis(7_500);

/// Curated raw GitHub awesome-lists for zero-key Discord/community discovery.
pub const CURATED_AWESOME_LIST_URLS: &[(&str, &str)] = &[(
    "awesome-discord-communities",
    "https://raw.githubusercontent.com/mhxion/awesome-discord-communities/master/README.md",
)];

/// Hosts/paths explicitly refused because they are Turnstile-gated or private invite pools.
const BLOCKED_HOST_SUBSTRINGS: &[&str] = &[
    "disboard.org",
    "top.gg",
    "discordservers.com",
    "chat.whatsapp.com",
];

/// Supported community and social platforms for zero-key discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommunityPlatform {
    /// Discord servers discovered via awesome-lists, search dorks, and invite API hydration.
    Discord,
    /// Meta Threads profiles and topics via search dorks, WebFinger, and oEmbed.
    Threads,
    /// Public WhatsApp Channels via search dorks and single-URL SSR Open Graph extraction.
    WhatsApp,
    /// Public Reddit communities (`r/*`) via search dorks.
    Reddit,
    /// Public Facebook Groups via search dorks.
    Facebook,
    /// Public X Communities and Lists via search dorks.
    X,
    /// Independent discussion forums.
    Forum,
    /// Federated Lemmy communities.
    Lemmy,
    /// Matrix public rooms/spaces.
    Matrix,
    /// Public Slack communities.
    Slack,
}

impl CommunityPlatform {
    /// Canonical lowercase snake_case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Threads => "threads",
            Self::WhatsApp => "whatsapp",
            Self::Reddit => "reddit",
            Self::Facebook => "facebook",
            Self::X => "x",
            Self::Forum => "forum",
            Self::Lemmy => "lemmy",
            Self::Matrix => "matrix",
            Self::Slack => "slack",
        }
    }

    /// All supported [`CommunityPlatform`] variants.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Discord,
            Self::Threads,
            Self::WhatsApp,
            Self::Reddit,
            Self::Facebook,
            Self::X,
            Self::Forum,
            Self::Lemmy,
            Self::Matrix,
            Self::Slack,
        ]
    }

    /// Default zero-key discovery platform subset when query specifies none.
    #[must_use]
    pub const fn defaults() -> &'static [Self] {
        &[
            Self::Discord,
            Self::Reddit,
            Self::Threads,
            Self::WhatsApp,
            Self::Facebook,
            Self::X,
        ]
    }

    /// Allowed domains used to strictly filter `site:` search+extract hits.
    ///
    /// Empty slice means any non-blocked public domain is permitted (e.g. generic `Forum`).
    #[must_use]
    pub const fn allowed_domains(self) -> &'static [&'static str] {
        match self {
            Self::Discord => &["discord.gg", "discord.com", "discordapp.com"],
            Self::Threads => &["threads.net", "threads.com"],
            Self::WhatsApp => &["whatsapp.com"],
            Self::Reddit => &["reddit.com", "old.reddit.com"],
            Self::Facebook => &["facebook.com", "fb.com"],
            Self::X => &["x.com", "twitter.com"],
            Self::Forum => &[],
            Self::Lemmy => &["lemmy.world", "lemmy.ml", "programming.dev", "beehaw.org"],
            Self::Matrix => &["matrix.to"],
            Self::Slack => &["slack.com"],
        }
    }
}

impl fmt::Display for CommunityPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CommunityPlatform {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "discord" => Ok(Self::Discord),
            "threads" => Ok(Self::Threads),
            "whatsapp" | "wa" => Ok(Self::WhatsApp),
            "reddit" => Ok(Self::Reddit),
            "facebook" | "fb" => Ok(Self::Facebook),
            "x" | "twitter" => Ok(Self::X),
            "forum" | "forums" => Ok(Self::Forum),
            "lemmy" => Ok(Self::Lemmy),
            "matrix" => Ok(Self::Matrix),
            "slack" => Ok(Self::Slack),
            other => Err(SocialError::InvalidInput(format!(
                "unknown community platform '{other}'"
            ))),
        }
    }
}

/// Normalized community discovery result returned across all platforms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunityHit {
    /// Human-readable community, server, channel, or group name.
    pub community: String,
    /// Originating platform.
    pub platform: CommunityPlatform,
    /// Canonical public community or invite URL.
    pub url: String,
    /// Short topic, description, or snippet.
    pub topic: String,
    /// Live or reported member/subscriber count when available.
    pub member_count: Option<u64>,
    /// Live approximate online/active presence count when available (e.g. Discord).
    pub online_count: Option<u64>,
    /// Deterministic activity and audience fit hint.
    pub activity_hint: String,
    /// Target persona label used for scoring, if provided.
    pub persona: Option<String>,
    /// Normalized confidence score in `[0.0, 1.0]`.
    pub confidence: f32,
    /// Originating discovery adapter (`"discord_invite_api"`, `"awesome_discord_list"`, etc.).
    pub source: String,
    /// UTC ISO-8601 timestamp when this hit was discovered or hydrated.
    pub last_checked: String,
}

/// Query parameters for zero-key community discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunitiesQuery {
    /// Free-text niche, product, technology, or audience keyword query.
    pub query: String,
    /// Optional persona lens (e.g. `"founder"`, `"developer"`, `"student"`, `"marketer"`, `"designer"`, `"researcher"`, `"creator"`).
    #[serde(default)]
    pub persona: Option<String>,
    /// Platforms to query. When empty, [`CommunityPlatform::defaults`] is used.
    #[serde(default)]
    pub platforms: Vec<CommunityPlatform>,
    /// Maximum hits returned in the final report (clamped to `1..=100`).
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Whether to hydrate discovered Discord invite codes via the public v9 invite endpoint.
    #[serde(default = "default_true")]
    pub hydrate_discord: bool,
    /// Maximum Discord invite API requests per call (capped at [`MAX_DISCORD_HYDRATIONS_CAP`]).
    #[serde(default = "default_max_discord_hydrations")]
    pub max_discord_hydrations: usize,
    /// Whether to scan curated raw GitHub awesome-lists when `Discord` is checked.
    #[serde(default = "default_true")]
    pub include_awesome_lists: bool,
}

const fn default_limit() -> usize {
    25
}

const fn default_true() -> bool {
    true
}

const fn default_max_discord_hydrations() -> usize {
    DEFAULT_MAX_DISCORD_HYDRATIONS
}

impl CommunitiesQuery {
    /// Constructs a new [`CommunitiesQuery`] with safe zero-key defaults.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            persona: None,
            platforms: Vec::new(),
            limit: default_limit(),
            hydrate_discord: true,
            max_discord_hydrations: DEFAULT_MAX_DISCORD_HYDRATIONS,
            include_awesome_lists: true,
        }
    }

    /// Sets the target persona lens for deterministic scoring.
    #[must_use]
    pub fn with_persona(mut self, persona: impl Into<String>) -> Self {
        let p = persona.into();
        self.persona = (!p.trim().is_empty()).then_some(p);
        self
    }

    /// Restricts discovery to the specified platforms.
    #[must_use]
    pub fn with_platforms(mut self, platforms: Vec<CommunityPlatform>) -> Self {
        self.platforms = platforms;
        self
    }

    /// Sets the maximum number of returned hits.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
}

/// Aggregated report returned by [`discover_communities`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunitiesReport {
    /// Original query string passed by the caller.
    pub query: String,
    /// Lowercased, whitespace-normalized query string.
    pub normalized_query: String,
    /// Deduplicated, persona-scored, and ranked community hits.
    pub hits: Vec<CommunityHit>,
    /// Canonical slugs of platforms inspected during this run.
    pub platforms_checked: Vec<String>,
    /// Non-fatal warnings from partial source failures, rate limits, or skipped overlays.
    pub warnings: Vec<String>,
    /// Total elapsed wall-clock milliseconds.
    #[serde(default)]
    pub elapsed_ms: u64,
}

/// Overlay entry schema for optional user `communities.toml` / `communities.json` (`[[communities]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Community display name.
    pub name: String,
    /// Platform classification.
    pub platform: CommunityPlatform,
    /// Public community or invite URL.
    pub url: String,
    /// Short description or topic.
    #[serde(default)]
    pub topic: String,
    /// Optional primary persona hint.
    #[serde(default)]
    pub persona: Option<String>,
    /// Optional keyword tags used for query matching.
    #[serde(default)]
    pub tags: Vec<String>,
}

impl OverlayEntry for CommunityOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        if self.url.trim().is_empty() {
            Vec::new()
        } else {
            vec![self.url.as_str()]
        }
    }
}

/// Embedded default seed communities used when no user `"communities"` overlay overrides them.
#[must_use]
pub fn default_community_overlay_entries() -> Vec<CommunityOverlayEntry> {
    vec![
        CommunityOverlayEntry {
            id: "discord-rust-lang".to_string(),
            name: "Rust Programming Language".to_string(),
            platform: CommunityPlatform::Discord,
            url: "https://discord.gg/rust-lang".to_string(),
            topic: "Official community Discord for Rust developers and contributors".to_string(),
            persona: Some("developer".to_string()),
            tags: vec![
                "rust".to_string(),
                "systems".to_string(),
                "programming".to_string(),
            ],
        },
        CommunityOverlayEntry {
            id: "reddit-startups".to_string(),
            name: "r/startups".to_string(),
            platform: CommunityPlatform::Reddit,
            url: "https://www.reddit.com/r/startups/".to_string(),
            topic: "Founders discussing validation, fundraising, growth, and operations"
                .to_string(),
            persona: Some("founder".to_string()),
            tags: vec![
                "startup".to_string(),
                "founder".to_string(),
                "saas".to_string(),
            ],
        },
        CommunityOverlayEntry {
            id: "reddit-programming".to_string(),
            name: "r/programming".to_string(),
            platform: CommunityPlatform::Reddit,
            url: "https://www.reddit.com/r/programming/".to_string(),
            topic: "Software engineering articles, architecture, and language discussions"
                .to_string(),
            persona: Some("developer".to_string()),
            tags: vec![
                "code".to_string(),
                "software".to_string(),
                "engineering".to_string(),
            ],
        },
        CommunityOverlayEntry {
            id: "reddit-design".to_string(),
            name: "r/design".to_string(),
            platform: CommunityPlatform::Reddit,
            url: "https://www.reddit.com/r/design/".to_string(),
            topic: "UI/UX, visual craft, typography, and product design critique".to_string(),
            persona: Some("designer".to_string()),
            tags: vec!["design".to_string(), "ux".to_string(), "ui".to_string()],
        },
        CommunityOverlayEntry {
            id: "reddit-marketing".to_string(),
            name: "r/marketing".to_string(),
            platform: CommunityPlatform::Reddit,
            url: "https://www.reddit.com/r/marketing/".to_string(),
            topic: "Growth strategy, positioning, SEO, paid acquisition, and analytics".to_string(),
            persona: Some("marketer".to_string()),
            tags: vec![
                "marketing".to_string(),
                "growth".to_string(),
                "seo".to_string(),
            ],
        },
        CommunityOverlayEntry {
            id: "reddit-machinelearning".to_string(),
            name: "r/MachineLearning".to_string(),
            platform: CommunityPlatform::Reddit,
            url: "https://www.reddit.com/r/MachineLearning/".to_string(),
            topic: "ML research papers, benchmarks, reproducibility, and discussions".to_string(),
            persona: Some("researcher".to_string()),
            tags: vec!["ml".to_string(), "ai".to_string(), "research".to_string()],
        },
    ]
}

/// Loads optional `"communities"` overlay (`communities.toml` / `communities.json`) from the
/// active sources directory. Never fails; falls back to [`default_community_overlay_entries`].
#[must_use]
pub fn load_communities_overlay() -> LoadedOverlay<CommunityOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_communities_overlay_from(&dir),
        None => LoadedOverlay {
            items: default_community_overlay_entries(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads optional `"communities"` overlay from an explicit directory (fail-safe).
#[must_use]
pub fn load_communities_overlay_from(dir: &Path) -> LoadedOverlay<CommunityOverlayEntry> {
    load_overlay_dir(
        dir,
        COMMUNITIES_OVERLAY_NAME,
        COMMUNITIES_OVERLAY_COLLECTION,
        default_community_overlay_entries(),
    )
}

/// Returns `true` if `raw_url` points to a Turnstile-gated or private invite host that must
/// never be scraped or queried.
#[must_use]
pub fn is_blocked_community_host(raw_url: &str) -> bool {
    let lower = raw_url.trim().to_ascii_lowercase();
    if BLOCKED_HOST_SUBSTRINGS.iter().any(|b| lower.contains(b)) {
        return true;
    }
    if let Ok(parsed) = Url::parse(&lower) {
        let host = parsed.host_str().unwrap_or_default();
        let path = parsed.path();
        if (host == "discord.com" || host == "www.discord.com") && path.starts_with("/servers") {
            return true;
        }
    }
    false
}

/// Normalizes a user query string by trimming, lowercasing, and collapsing whitespace.
#[must_use]
pub fn normalize_query(query: &str) -> String {
    query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// Formats the current UTC wall-clock time as RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`).
#[must_use]
pub fn current_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_utc(secs)
}

/// Formats Unix seconds as UTC ISO-8601 (`YYYY-MM-DDTHH:MM:SSZ`) without external date crates.
#[must_use]
pub fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

// ---------------------------------------------------------------------------
// Search+Extract Query Builders
// ---------------------------------------------------------------------------

/// Builds public zero-key `site:` search queries for the specified platform.
#[must_use]
pub fn build_platform_search_queries(platform: CommunityPlatform, query: &str) -> Vec<String> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    match platform {
        CommunityPlatform::Discord => build_discord_search_queries(q),
        CommunityPlatform::Threads => build_threads_search_queries(q),
        CommunityPlatform::WhatsApp => build_whatsapp_search_queries(q),
        CommunityPlatform::Reddit => vec![format!("site:reddit.com/r/ {q}")],
        CommunityPlatform::Facebook => vec![format!("site:facebook.com/groups/ {q}")],
        CommunityPlatform::X => vec![
            format!("site:x.com/i/communities {q}"),
            format!("site:x.com/i/lists {q}"),
        ],
        CommunityPlatform::Lemmy => vec![format!("site:lemmy.world/c/ {q}")],
        CommunityPlatform::Matrix => vec![format!("site:matrix.to {q}")],
        CommunityPlatform::Slack => vec![format!("site:slack.com/community {q}")],
        CommunityPlatform::Forum => vec![format!("{q} community forum")],
    }
}

/// Builds Discord invite discovery queries (never targeting Disboard/Top.gg/`discord.com/servers`).
#[must_use]
pub fn build_discord_search_queries(query: &str) -> Vec<String> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    vec![
        format!("site:discord.gg {q}"),
        format!("site:discord.com/invite {q}"),
    ]
}

/// Builds Meta Threads public search queries.
#[must_use]
pub fn build_threads_search_queries(query: &str) -> Vec<String> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    vec![
        format!("site:threads.net/@ {q}"),
        format!("site:threads.com {q}"),
    ]
}

/// Builds public WhatsApp Channel search queries (never `chat.whatsapp.com`).
#[must_use]
pub fn build_whatsapp_search_queries(query: &str) -> Vec<String> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    vec![format!("site:whatsapp.com/channel {q}")]
}

// ---------------------------------------------------------------------------
// Discord Invite Parsing & Live Hydration
// ---------------------------------------------------------------------------

/// Extracts and deduplicates Discord invite codes from arbitrary text, markdown, or URLs.
///
/// Recognizes `discord.gg/{code}`, `discord.com/invite/{code}`, and
/// `discordapp.com/invite/{code}`. Rejects blocked hosts and invalid code tokens.
#[must_use]
pub fn extract_discord_invite_codes(text: &str) -> Vec<String> {
    let mut codes = Vec::new();
    let mut seen = HashSet::new();
    let lower = text.to_ascii_lowercase();

    for needle in [
        "discord.gg/",
        "discord.com/invite/",
        "discordapp.com/invite/",
    ] {
        let mut offset = 0;
        while let Some(rel) = lower[offset..].find(needle) {
            let start = offset + rel + needle.len();
            if start >= text.len() {
                break;
            }
            let code: String = text[start..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            offset = start + code.len().max(1);
            if is_valid_discord_invite_code(&code) {
                let key = code.to_ascii_lowercase();
                if seen.insert(key) {
                    codes.push(code);
                }
            }
        }
    }
    codes
}

fn is_valid_discord_invite_code(code: &str) -> bool {
    let len = code.len();
    (2..=64).contains(&len)
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !matches!(
            code.to_ascii_lowercase().as_str(),
            "invite" | "servers" | "channels" | "login" | "register" | "api"
        )
}

/// Builds the official public Discord v9 invite metadata URL with live member/online counts.
#[must_use]
pub fn build_discord_invite_api_url(code: &str) -> Option<String> {
    let clean = code.trim();
    if !is_valid_discord_invite_code(clean) {
        return None;
    }
    Some(format!(
        "https://discord.com/api/v9/invites/{clean}?with_counts=true"
    ))
}

/// Parses a Discord v9 `/invites/{code}?with_counts=true` JSON payload into a [`CommunityHit`].
#[must_use]
pub fn parse_discord_invite_json(
    v: &Value,
    fallback_code: &str,
    persona: Option<&str>,
    last_checked: &str,
) -> Option<CommunityHit> {
    let guild = v.get("guild");
    let code = v
        .get("code")
        .and_then(Value::as_str)
        .filter(|s| is_valid_discord_invite_code(s))
        .unwrap_or(fallback_code);
    if !is_valid_discord_invite_code(code) {
        return None;
    }

    let name = guild
        .and_then(|g| g.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)?;

    let topic = guild
        .and_then(|g| g.get("description"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| truncate_chars(s, 280))
        .unwrap_or_default();

    let member_count = v.get("approximate_member_count").and_then(Value::as_u64);
    let online_count = v.get("approximate_presence_count").and_then(Value::as_u64);

    let (confidence, activity_hint) = score_persona_lens(
        persona,
        CommunityPlatform::Discord,
        &name,
        &topic,
        member_count,
        online_count,
    );

    // Hydrated live invites get a slight confidence boost for verified liveness.
    let boosted = (confidence + 0.15).clamp(0.0, 1.0);

    Some(CommunityHit {
        community: name,
        platform: CommunityPlatform::Discord,
        url: format!("https://discord.gg/{code}"),
        topic,
        member_count,
        online_count,
        activity_hint,
        persona: persona.map(str::to_string),
        confidence: boosted,
        source: "discord_invite_api".to_string(),
        last_checked: last_checked.to_string(),
    })
}

/// Fetches and parses live Discord invite metadata for a single invite code.
pub async fn hydrate_discord_invite(
    fetcher: &dyn Fetcher,
    code: &str,
    persona: Option<&str>,
) -> SocialResult<Option<CommunityHit>> {
    let Some(url) = build_discord_invite_api_url(code) else {
        return Ok(None);
    };
    let req = api_get(url);
    let val: Value = fetch_json(fetcher, req, "discord_invite").await?;
    let now = current_utc_timestamp();
    Ok(parse_discord_invite_json(&val, code, persona, &now))
}

/// Extracts matching community entries from a curated Markdown awesome-list.
#[must_use]
pub fn parse_awesome_list_entries(
    markdown: &str,
    query: &str,
    source: &str,
    persona: Option<&str>,
    last_checked: &str,
) -> Vec<CommunityHit> {
    let tokens = query_tokens(query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut seen_urls = HashSet::new();

    for line in markdown.lines() {
        let trimmed = line.trim();
        if !trimmed.contains("](") {
            continue;
        }
        let Some((name, raw_url, desc)) = parse_markdown_link_line(trimmed) else {
            continue;
        };
        if is_blocked_community_host(&raw_url) {
            continue;
        }
        let name = strip_markdown_and_html(&name);
        let desc = strip_markdown_and_html(&desc);
        if name.is_empty() {
            continue;
        }
        let haystack = format!("{name} {desc} {raw_url}").to_ascii_lowercase();
        if !tokens.iter().any(|t| haystack.contains(t)) {
            continue;
        }
        let Some(platform) = infer_platform_from_url(&raw_url) else {
            continue;
        };
        let canonical = canonicalize_url(&raw_url).unwrap_or(raw_url);
        if !seen_urls.insert(canonical.clone()) {
            continue;
        }
        let topic = truncate_chars(&desc, 260);
        let (confidence, activity_hint) =
            score_persona_lens(persona, platform, &name, &topic, None, None);
        hits.push(CommunityHit {
            community: name,
            platform,
            url: canonical,
            topic,
            member_count: None,
            online_count: None,
            activity_hint,
            persona: persona.map(str::to_string),
            confidence,
            source: source.to_string(),
            last_checked: last_checked.to_string(),
        });
    }
    hits
}

fn strip_markdown_and_html(input: &str) -> String {
    // Strip Markdown images: ![alt](url)
    let mut no_md = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(img_start) = rest.find("![") {
        no_md.push_str(&rest[..img_start]);
        let after_bang = &rest[img_start + 2..];
        if let Some(mid) = after_bang.find("](") {
            let after_paren = &after_bang[mid + 2..];
            if let Some(end) = after_paren.find(')') {
                rest = &after_paren[end + 1..];
                continue;
            }
        }
        no_md.push_str("![");
        rest = after_bang;
    }
    no_md.push_str(rest);

    // Strip HTML tags: <...>
    let mut no_html = String::with_capacity(no_md.len());
    let mut in_tag = false;
    for ch in no_md.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => no_html.push(ch),
            _ => {}
        }
    }

    // Strip empty markdown link wrappers (including those left behind by stripped <img> tags): [](url)
    let mut out = String::with_capacity(no_html.len());
    let mut rest_links = no_html.as_str();
    while let Some(start) = rest_links.find("[](") {
        out.push_str(&rest_links[..start]);
        let after = &rest_links[start + 3..];
        if let Some(end) = after.find(')') {
            rest_links = &after[end + 1..];
            continue;
        }
        out.push_str("[](");
        rest_links = after;
    }
    out.push_str(rest_links);
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches('\\')
        .trim()
        .to_string()
}

fn parse_markdown_link_line(line: &str) -> Option<(String, String, String)> {
    let start_bracket = line.find('[')?;
    let rest = &line[start_bracket + 1..];
    let end_bracket = rest.find("](")?;
    let name = rest[..end_bracket].trim();
    if name.is_empty() {
        return None;
    }
    let after_open_paren = &rest[end_bracket + 2..];
    let end_paren = after_open_paren.find(')')?;
    let url = after_open_paren[..end_paren].trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    let tail = after_open_paren[end_paren + 1..]
        .trim()
        .trim_start_matches(['-', ':', '—', '–', '|'])
        .trim();
    Some((name.to_string(), url.to_string(), tail.to_string()))
}

fn infer_platform_from_url(url: &str) -> Option<CommunityPlatform> {
    if url_matches_domain(url, &["discord.gg", "discord.com", "discordapp.com"]) {
        Some(CommunityPlatform::Discord)
    } else if url_matches_domain(url, &["reddit.com"]) {
        Some(CommunityPlatform::Reddit)
    } else if url_matches_domain(url, &["threads.net", "threads.com"]) {
        Some(CommunityPlatform::Threads)
    } else if url_matches_domain(url, &["whatsapp.com"]) && is_valid_whatsapp_channel_url(url) {
        Some(CommunityPlatform::WhatsApp)
    } else if url_matches_domain(url, &["facebook.com"]) {
        Some(CommunityPlatform::Facebook)
    } else if url_matches_domain(url, &["x.com", "twitter.com"]) {
        Some(CommunityPlatform::X)
    } else if url_matches_domain(url, &["lemmy.world", "lemmy.ml"]) {
        Some(CommunityPlatform::Lemmy)
    } else if url_matches_domain(url, &["matrix.to"]) {
        Some(CommunityPlatform::Matrix)
    } else if url_matches_domain(url, &["slack.com"]) {
        Some(CommunityPlatform::Slack)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Meta Threads (WebFinger + oEmbed)
// ---------------------------------------------------------------------------

/// Builds the official WebFinger discovery URL for a Meta Threads handle.
#[must_use]
pub fn build_threads_webfinger_url(handle: &str) -> Option<String> {
    let clean = handle
        .trim()
        .trim_start_matches('@')
        .split('@')
        .next()
        .unwrap_or_default()
        .trim();
    if clean.is_empty()
        || clean.len() > 64
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return None;
    }
    let resource = format!("acct:{clean}@threads.net");
    Some(format!(
        "https://threads.net/.well-known/webfinger?resource={}",
        encode_param(&resource)
    ))
}

/// Parses a Meta Threads WebFinger JRD JSON document into a [`CommunityHit`].
#[must_use]
pub fn parse_threads_webfinger_json(
    v: &Value,
    handle: &str,
    persona: Option<&str>,
    last_checked: &str,
) -> Option<CommunityHit> {
    let subject = v
        .get("subject")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();

    let mut profile_url: Option<String> = None;
    if let Some(links) = v.get("links").and_then(Value::as_array) {
        for link in links {
            let rel = link.get("rel").and_then(Value::as_str).unwrap_or_default();
            let href = link.get("href").and_then(Value::as_str).unwrap_or_default();
            if (rel == "http://webfinger.net/rel/profile-page" || rel == "self")
                && url_matches_domain(href, &["threads.net", "threads.com"])
            {
                profile_url = Some(href.to_string());
                if rel == "http://webfinger.net/rel/profile-page" {
                    break;
                }
            }
        }
    }

    if profile_url.is_none()
        && let Some(aliases) = v.get("aliases").and_then(Value::as_array)
    {
        for alias in aliases {
            if let Some(href) = alias.as_str()
                && url_matches_domain(href, &["threads.net", "threads.com"])
            {
                profile_url = Some(href.to_string());
                break;
            }
        }
    }

    let clean_handle = handle.trim().trim_start_matches('@');
    let url = profile_url?;
    let name = if !clean_handle.is_empty() {
        format!("@{clean_handle}")
    } else if !subject.is_empty() {
        subject.to_string()
    } else {
        url.clone()
    };
    let topic = if subject.is_empty() {
        "Verified public Threads profile via WebFinger".to_string()
    } else {
        format!("WebFinger subject: {subject}")
    };
    let (confidence, activity_hint) = score_persona_lens(
        persona,
        CommunityPlatform::Threads,
        &name,
        &topic,
        None,
        None,
    );

    Some(CommunityHit {
        community: name,
        platform: CommunityPlatform::Threads,
        url,
        topic,
        member_count: None,
        online_count: None,
        activity_hint,
        persona: persona.map(str::to_string),
        confidence: (confidence + 0.1).clamp(0.0, 1.0),
        source: "threads_webfinger".to_string(),
        last_checked: last_checked.to_string(),
    })
}

/// Builds a single-URL Meta Threads oEmbed endpoint URL.
#[must_use]
pub fn build_threads_oembed_url(target_url: &str) -> Option<String> {
    let trimmed = target_url.trim();
    if !url_matches_domain(trimmed, &["threads.net", "threads.com"]) {
        return None;
    }
    Some(format!(
        "https://www.threads.net/oembed?url={}",
        encode_param(trimmed)
    ))
}

/// Parses a Meta Threads oEmbed JSON response into a [`CommunityHit`].
#[must_use]
pub fn parse_threads_oembed_json(
    v: &Value,
    fallback_url: &str,
    persona: Option<&str>,
    last_checked: &str,
) -> Option<CommunityHit> {
    let author_name = v
        .get("author_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let title = v
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let author_url = v
        .get("author_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| url_matches_domain(s, &["threads.net", "threads.com"]));

    let community = author_name.or(title).map(str::to_string)?;
    let url = author_url.map(str::to_string).or_else(|| {
        url_matches_domain(fallback_url, &["threads.net", "threads.com"])
            .then(|| fallback_url.to_string())
    })?;
    let topic = title
        .map(|t| truncate_chars(t, 260))
        .unwrap_or_else(|| "Public Threads embed metadata".to_string());
    let (confidence, activity_hint) = score_persona_lens(
        persona,
        CommunityPlatform::Threads,
        &community,
        &topic,
        None,
        None,
    );

    Some(CommunityHit {
        community,
        platform: CommunityPlatform::Threads,
        url,
        topic,
        member_count: None,
        online_count: None,
        activity_hint,
        persona: persona.map(str::to_string),
        confidence: (confidence + 0.08).clamp(0.0, 1.0),
        source: "threads_oembed".to_string(),
        last_checked: last_checked.to_string(),
    })
}

/// Fetches Meta Threads WebFinger metadata for a handle.
pub async fn fetch_threads_webfinger(
    fetcher: &dyn Fetcher,
    handle: &str,
    persona: Option<&str>,
) -> SocialResult<Option<CommunityHit>> {
    let Some(url) = build_threads_webfinger_url(handle) else {
        return Ok(None);
    };
    let val: Value = fetch_json(fetcher, api_get(url), "threads_webfinger").await?;
    let now = current_utc_timestamp();
    Ok(parse_threads_webfinger_json(&val, handle, persona, &now))
}

/// Fetches Meta Threads oEmbed metadata for a single public Threads URL.
pub async fn fetch_threads_oembed(
    fetcher: &dyn Fetcher,
    target_url: &str,
    persona: Option<&str>,
) -> SocialResult<Option<CommunityHit>> {
    let Some(url) = build_threads_oembed_url(target_url) else {
        return Ok(None);
    };
    let val: Value = fetch_json(fetcher, api_get(url), "threads_oembed").await?;
    let now = current_utc_timestamp();
    Ok(parse_threads_oembed_json(&val, target_url, persona, &now))
}

// ---------------------------------------------------------------------------
// WhatsApp Channels (Single-URL SSR Open Graph, <= 300 KB)
// ---------------------------------------------------------------------------

/// Extracted Open Graph metadata from a public WhatsApp Channel page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhatsAppChannelOg {
    /// `og:title` value.
    pub title: Option<String>,
    /// `og:description` value.
    pub description: Option<String>,
    /// `og:image` URL value.
    pub image: Option<String>,
}

/// Returns `true` only for public `whatsapp.com/channel/...` URLs.
///
/// Explicitly rejects `chat.whatsapp.com` private group invite URLs.
#[must_use]
pub fn is_valid_whatsapp_channel_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    if host != "whatsapp.com" && host != "www.whatsapp.com" {
        return false;
    }
    parsed
        .path()
        .strip_prefix("/channel/")
        .is_some_and(|rest| !rest.trim_matches('/').is_empty())
}

/// Extracts `og:title`, `og:description`, and `og:image` from the first
/// [`MAX_WHATSAPP_OG_BYTES`] (300 KB) of a WhatsApp Channel SSR HTML page.
#[must_use]
pub fn extract_whatsapp_og_meta(html_bytes: &[u8], channel_url: &str) -> WhatsAppChannelOg {
    let capped = &html_bytes[..html_bytes.len().min(MAX_WHATSAPP_OG_BYTES)];
    let sel = Selector::parse_bytes(capped, channel_url, Some("utf-8"));
    WhatsAppChannelOg {
        title: select_meta_property(&sel, "og:title"),
        description: select_meta_property(&sel, "og:description"),
        image: select_meta_property(&sel, "og:image"),
    }
}

/// Extracts a [`CommunityHit`] from a WhatsApp Channel SSR HTML response (capped to 300 KB).
#[must_use]
pub fn extract_whatsapp_channel_og(
    html_bytes: &[u8],
    channel_url: &str,
    persona: Option<&str>,
    last_checked: &str,
) -> Option<CommunityHit> {
    if !is_valid_whatsapp_channel_url(channel_url) {
        return None;
    }
    let og = extract_whatsapp_og_meta(html_bytes, channel_url);
    let title = og.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let topic = og
        .description
        .map(|d| truncate_chars(&d, 280))
        .unwrap_or_default();
    let (confidence, activity_hint) = score_persona_lens(
        persona,
        CommunityPlatform::WhatsApp,
        &title,
        &topic,
        None,
        None,
    );
    Some(CommunityHit {
        community: title,
        platform: CommunityPlatform::WhatsApp,
        url: canonicalize_url(channel_url).unwrap_or_else(|| channel_url.to_string()),
        topic,
        member_count: None,
        online_count: None,
        activity_hint,
        persona: persona.map(str::to_string),
        confidence: (confidence + 0.08).clamp(0.0, 1.0),
        source: "whatsapp_og".to_string(),
        last_checked: last_checked.to_string(),
    })
}

/// Fetches a single public WhatsApp Channel page (capped at 300 KB) and extracts OG metadata.
pub async fn fetch_whatsapp_channel_og(
    fetcher: &dyn Fetcher,
    channel_url: &str,
    persona: Option<&str>,
) -> SocialResult<Option<CommunityHit>> {
    if !is_valid_whatsapp_channel_url(channel_url) {
        return Err(SocialError::InvalidInput(
            "expected a public whatsapp.com/channel/<id> URL (chat.whatsapp.com invites are refused)"
                .to_string(),
        ));
    }
    let mut req = public_html_get(channel_url);
    req.max_bytes = MAX_WHATSAPP_OG_BYTES;
    let resp = fetcher.fetch(req).await?;
    crate::util::check_status(&resp, "whatsapp_channel")?;
    let now = current_utc_timestamp();
    Ok(extract_whatsapp_channel_og(
        &resp.body,
        channel_url,
        persona,
        &now,
    ))
}

fn select_meta_property(sel: &Selector, property: &str) -> Option<String> {
    let css = format!("meta[property='{property}']");
    let els = sel.css(&css).ok()?;
    for el in els {
        if let Some(val) = el.attr("content").map(str::trim).filter(|s| !s.is_empty()) {
            return Some(val.to_string());
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Persona-to-Community Lens
// ---------------------------------------------------------------------------

/// Deterministic persona lens mapping persona hints to confidence and `activity_hint`.
#[must_use]
pub fn score_persona_lens(
    persona: Option<&str>,
    platform: CommunityPlatform,
    community: &str,
    topic: &str,
    member_count: Option<u64>,
    online_count: Option<u64>,
) -> (f32, String) {
    let mut confidence: f32 = 0.45;
    let base_activity = activity_hint_from_counts(member_count, online_count);

    let Some(raw_persona) = persona.map(str::trim).filter(|s| !s.is_empty()) else {
        return (confidence, base_activity);
    };
    let key = raw_persona.to_ascii_lowercase();
    let haystack = format!("{community} {topic}").to_ascii_lowercase();

    let (preferred_platforms, keywords): (&[CommunityPlatform], &[&str]) = match key.as_str() {
        "founder" | "founders" | "entrepreneur" => (
            &[
                CommunityPlatform::Reddit,
                CommunityPlatform::Slack,
                CommunityPlatform::Discord,
                CommunityPlatform::X,
            ],
            &[
                "founder",
                "startup",
                "saas",
                "indie",
                "fundraising",
                "bootstrapped",
                "growth",
                "business",
                "launch",
            ],
        ),
        "developer" | "dev" | "engineer" | "coder" => (
            &[
                CommunityPlatform::Discord,
                CommunityPlatform::Reddit,
                CommunityPlatform::Lemmy,
                CommunityPlatform::Matrix,
            ],
            &[
                "dev",
                "developer",
                "code",
                "programming",
                "engineering",
                "rust",
                "python",
                "javascript",
                "open source",
                "api",
                "systems",
            ],
        ),
        "student" | "students" | "learner" => (
            &[
                CommunityPlatform::Discord,
                CommunityPlatform::Reddit,
                CommunityPlatform::WhatsApp,
                CommunityPlatform::Forum,
            ],
            &[
                "student",
                "study",
                "learn",
                "learning",
                "bootcamp",
                "university",
                "beginner",
                "course",
                "homework",
            ],
        ),
        "marketer" | "marketing" | "growth" => (
            &[
                CommunityPlatform::Reddit,
                CommunityPlatform::Facebook,
                CommunityPlatform::Slack,
                CommunityPlatform::X,
            ],
            &[
                "marketing",
                "growth",
                "seo",
                "ads",
                "copywriting",
                "brand",
                "audience",
                "conversion",
                "newsletter",
            ],
        ),
        "designer" | "design" | "ux" | "ui" => (
            &[
                CommunityPlatform::Discord,
                CommunityPlatform::Reddit,
                CommunityPlatform::Threads,
                CommunityPlatform::Slack,
            ],
            &[
                "design",
                "designer",
                "ux",
                "ui",
                "figma",
                "typography",
                "product design",
                "creative",
                "brand",
            ],
        ),
        "researcher" | "research" | "academic" | "scientist" => (
            &[
                CommunityPlatform::Reddit,
                CommunityPlatform::Matrix,
                CommunityPlatform::Forum,
                CommunityPlatform::Lemmy,
            ],
            &[
                "research",
                "paper",
                "science",
                "ml",
                "ai",
                "academic",
                "phd",
                "benchmark",
                "study",
            ],
        ),
        "creator" | "creators" | "influencer" => (
            &[
                CommunityPlatform::Threads,
                CommunityPlatform::Discord,
                CommunityPlatform::WhatsApp,
                CommunityPlatform::X,
            ],
            &[
                "creator",
                "video",
                "podcast",
                "youtube",
                "newsletter",
                "audience",
                "content",
                "community",
                "streaming",
            ],
        ),
        _ => (&[], &[]),
    };

    if preferred_platforms.contains(&platform) {
        confidence += 0.12;
    }

    let matched_keywords = keywords.iter().filter(|kw| haystack.contains(**kw)).count();
    let custom_match = keywords.is_empty() && haystack.contains(&key);
    if matched_keywords > 0 {
        let boost = (matched_keywords as f32 * 0.08).min(0.24);
        confidence += boost;
    } else if custom_match {
        confidence += 0.12;
    }

    // Member presence adds modest confidence signal.
    if let Some(members) = member_count {
        if members >= 5_000 {
            confidence += 0.06;
        } else if members >= 500 {
            confidence += 0.03;
        }
    }

    let fit = if matched_keywords >= 2
        || (preferred_platforms.contains(&platform) && matched_keywords >= 1)
    {
        format!("strong {key} fit")
    } else if preferred_platforms.contains(&platform) || matched_keywords == 1 || custom_match {
        format!("moderate {key} fit")
    } else {
        format!("general {key} adjacency")
    };

    (
        confidence.clamp(0.0, 1.0),
        format!("{base_activity}; {fit}"),
    )
}

/// Computes a concise human-readable activity tier from live member/online counts.
#[must_use]
pub fn activity_hint_from_counts(member_count: Option<u64>, online_count: Option<u64>) -> String {
    match (member_count, online_count) {
        (Some(members), Some(online)) if members > 0 => {
            let ratio = online as f64 / members as f64;
            if ratio >= 0.12 || online >= 1_000 {
                format!("high live activity ({online}/{members} online)")
            } else if ratio >= 0.04 || online >= 100 {
                format!("moderate live activity ({online}/{members} online)")
            } else {
                format!("steady community ({online}/{members} online)")
            }
        }
        (Some(_), Some(online)) => format!("{online} online now"),
        (Some(members), None) => {
            if members >= 10_000 {
                format!("large community ({members} members)")
            } else if members >= 1_000 {
                format!("established community ({members} members)")
            } else {
                format!("niche community ({members} members)")
            }
        }
        (None, Some(online)) => format!("{online} online now"),
        (None, None) => "public discovery (counts unavailable)".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Public Search+Extract Dork Parsing & Main Discovery Orchestrator
// ---------------------------------------------------------------------------

fn parse_dork_community_hits(
    body: &[u8],
    base_url: &str,
    charset: Option<&str>,
    platform: CommunityPlatform,
    persona: Option<&str>,
    last_checked: &str,
) -> Vec<CommunityHit> {
    let sel = Selector::parse_bytes(body, base_url, charset);
    let Ok(links) = sel.css("a.result__a") else {
        return Vec::new();
    };
    let snippets: Vec<String> = sel
        .css(".result__snippet")
        .map(|els| els.into_iter().map(|e| e.text()).collect())
        .unwrap_or_default();

    let allowed = platform.allowed_domains();
    links
        .into_iter()
        .enumerate()
        .filter_map(|(idx, el)| {
            let href = unwrap_ddg_redirect(el.attr("href")?);
            if href.is_empty() || is_blocked_community_host(&href) {
                return None;
            }
            if platform == CommunityPlatform::WhatsApp && !is_valid_whatsapp_channel_url(&href) {
                return None;
            }
            if !allowed.is_empty() && !url_matches_domain(&href, allowed) {
                return None;
            }
            let title = el.text();
            if title.is_empty() {
                return None;
            }
            let topic = snippets
                .get(idx)
                .map(|s| truncate_chars(s, 260))
                .unwrap_or_default();
            let canonical = canonicalize_url(&href).unwrap_or(href);
            let (confidence, activity_hint) =
                score_persona_lens(persona, platform, &title, &topic, None, None);
            Some(CommunityHit {
                community: title,
                platform,
                url: canonical,
                topic,
                member_count: None,
                online_count: None,
                activity_hint,
                persona: persona.map(str::to_string),
                confidence,
                source: "search_extract".to_string(),
                last_checked: last_checked.to_string(),
            })
        })
        .collect()
}

fn query_tokens(query: &str) -> Vec<String> {
    normalize_query(query)
        .split_whitespace()
        .filter(|t| t.len() >= 2)
        .map(str::to_string)
        .collect()
}

/// Returns remaining time capped to `cap`, or `None` if `deadline` has already passed.
fn remaining_budget(deadline: Instant, cap: Duration) -> Option<Duration> {
    let rem = deadline.checked_duration_since(Instant::now())?;
    if rem.is_zero() {
        return None;
    }
    Some(rem.min(cap))
}

/// Executes zero-key multi-platform community discovery across overlay entries, curated
/// raw GitHub awesome-lists, public `site:` search+extract dorks, and live Discord v9
/// invite hydration.
pub async fn discover_communities(
    fetcher: Arc<dyn Fetcher>,
    query: CommunitiesQuery,
) -> SocialResult<CommunitiesReport> {
    let started = Instant::now();
    let deadline = started + OVERALL_DEADLINE;
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let normalized = normalize_query(trimmed);
    let platforms: Vec<CommunityPlatform> = if query.platforms.is_empty() {
        CommunityPlatform::defaults().to_vec()
    } else {
        let mut dedup = Vec::new();
        for p in &query.platforms {
            if !dedup.contains(p) {
                dedup.push(*p);
            }
        }
        dedup
    };
    let platforms_checked: Vec<String> = platforms.iter().map(|p| p.as_str().to_string()).collect();

    if query.limit == 0 {
        return Ok(CommunitiesReport {
            query: trimmed.to_string(),
            normalized_query: normalized,
            hits: Vec::new(),
            platforms_checked,
            warnings: Vec::new(),
            elapsed_ms: elapsed_ms(started),
        });
    }

    let tokens = query_tokens(&normalized);
    let persona_ref = query
        .persona
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let limit = query.limit.min(100);
    let now = current_utc_timestamp();

    let mut warnings = Vec::new();
    let mut all_hits: Vec<CommunityHit> = Vec::new();
    let mut discord_codes: Vec<String> = Vec::new();
    let mut seen_codes: HashSet<String> = HashSet::new();

    // 1. Load optional "communities" overlay (fail-safe; keeps defaults on missing/malformed).
    let overlay = load_communities_overlay();
    for diag in overlay.diagnostics {
        warnings.push(format!(
            "overlay:{}: {}",
            COMMUNITIES_OVERLAY_NAME, diag.message
        ));
    }
    for entry in overlay.items {
        if !platforms.contains(&entry.platform) || is_blocked_community_host(&entry.url) {
            continue;
        }
        let haystack =
            format!("{} {} {}", entry.name, entry.topic, entry.tags.join(" ")).to_ascii_lowercase();
        let persona_match = persona_ref
            .zip(entry.persona.as_deref())
            .is_some_and(|(want, got)| want.eq_ignore_ascii_case(got));
        let token_match = tokens.is_empty() || tokens.iter().any(|t| haystack.contains(t));
        if !token_match && !persona_match {
            continue;
        }
        if entry.platform == CommunityPlatform::Discord {
            for code in extract_discord_invite_codes(&entry.url) {
                if seen_codes.insert(code.to_ascii_lowercase()) {
                    discord_codes.push(code);
                }
            }
        }
        let (confidence, activity_hint) = score_persona_lens(
            persona_ref,
            entry.platform,
            &entry.name,
            &entry.topic,
            None,
            None,
        );
        let canonical = canonicalize_url(&entry.url).unwrap_or(entry.url);
        all_hits.push(CommunityHit {
            community: entry.name,
            platform: entry.platform,
            url: canonical,
            topic: entry.topic,
            member_count: None,
            online_count: None,
            activity_hint,
            persona: persona_ref.map(str::to_string),
            confidence,
            source: format!("overlay:{COMMUNITIES_OVERLAY_NAME}"),
            last_checked: now.clone(),
        });
    }

    // 2. Curated raw GitHub awesome-lists (only when Discord is requested).
    if query.include_awesome_lists && platforms.contains(&CommunityPlatform::Discord) {
        for (source_name, list_url) in CURATED_AWESOME_LIST_URLS {
            let Some(budget) = remaining_budget(deadline, PER_FETCH_TIMEOUT) else {
                warnings.push("deadline exceeded before awesome-list fetch".to_string());
                break;
            };
            let mut req = api_get(*list_url);
            req.timeout_ms = budget.as_millis() as u64;
            match tokio::time::timeout(budget, fetch_text(&*fetcher, req, source_name)).await {
                Ok(Ok(markdown)) => {
                    let entries = parse_awesome_list_entries(
                        &markdown,
                        trimmed,
                        source_name,
                        persona_ref,
                        &now,
                    );
                    for hit in entries {
                        if hit.platform == CommunityPlatform::Discord {
                            for code in extract_discord_invite_codes(&hit.url) {
                                if seen_codes.insert(code.to_ascii_lowercase()) {
                                    discord_codes.push(code);
                                }
                            }
                        }
                        all_hits.push(hit);
                    }
                }
                Ok(Err(err)) => {
                    warnings.push(format!("{source_name}: {err}"));
                }
                Err(_) => {
                    warnings.push(format!("{source_name}: timed out"));
                }
            }
        }
    }

    // 3. Zero-key public Search+Extract queries per requested platform.
    'platforms: for &platform in &platforms {
        for dork in build_platform_search_queries(platform, trimmed) {
            let Some(budget) = remaining_budget(deadline, PER_FETCH_TIMEOUT) else {
                warnings.push(format!(
                    "search_extract({platform}): overall deadline exceeded; returning partial results"
                ));
                break 'platforms;
            };
            let dork_url = format!(
                "https://html.duckduckgo.com/html/?q={}",
                encode_param(&dork)
            );
            let mut req = public_html_get(&dork_url);
            req.timeout_ms = budget.as_millis() as u64;
            match tokio::time::timeout(budget, fetcher.fetch(req)).await {
                Ok(Ok(resp)) if resp.status < 400 => {
                    let hits = parse_dork_community_hits(
                        &resp.body,
                        &dork_url,
                        resp.charset.as_deref(),
                        platform,
                        persona_ref,
                        &now,
                    );
                    for hit in hits {
                        if platform == CommunityPlatform::Discord {
                            for code in
                                extract_discord_invite_codes(&format!("{} {}", hit.url, hit.topic))
                            {
                                if seen_codes.insert(code.to_ascii_lowercase()) {
                                    discord_codes.push(code);
                                }
                            }
                        }
                        all_hits.push(hit);
                    }
                }
                Ok(Ok(resp)) => {
                    warnings.push(format!("search_extract({platform}): HTTP {}", resp.status));
                }
                Ok(Err(err)) => {
                    warnings.push(format!("search_extract({platform}): {err}"));
                }
                Err(_) => {
                    warnings.push(format!("search_extract({platform}): timed out"));
                    break;
                }
            }
        }
        // Zero-key Reddit subreddit directory fallback when DDG HTML returns empty/202/timeout.
        if platform == CommunityPlatform::Reddit
            && !all_hits
                .iter()
                .any(|h| h.platform == CommunityPlatform::Reddit)
            && let Some(budget) = remaining_budget(deadline, PER_FETCH_TIMEOUT)
        {
            let reddit_url = format!(
                "https://www.reddit.com/subreddits/search.json?q={}&limit=10",
                encode_param(trimmed)
            );
            let mut req = api_get(&reddit_url);
            req.timeout_ms = budget.as_millis() as u64;
            match tokio::time::timeout(
                budget,
                fetch_json::<Value>(&*fetcher, req, "reddit_subreddits"),
            )
            .await
            {
                Ok(Ok(val)) => {
                    if let Some(children) = val
                        .get("data")
                        .and_then(|d| d.get("children"))
                        .and_then(Value::as_array)
                    {
                        for child in children {
                            let Some(data) = child.get("data") else {
                                continue;
                            };
                            let Some(display_name) =
                                data.get("display_name").and_then(Value::as_str)
                            else {
                                continue;
                            };
                            let url = format!("https://www.reddit.com/r/{display_name}/");
                            let topic = data
                                .get("public_description")
                                .or_else(|| data.get("title"))
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let member_count = data.get("subscribers").and_then(Value::as_u64);
                            let (confidence, activity_hint) = score_persona_lens(
                                persona_ref,
                                CommunityPlatform::Reddit,
                                display_name,
                                &topic,
                                member_count,
                                None,
                            );
                            all_hits.push(CommunityHit {
                                community: format!("r/{display_name}"),
                                platform: CommunityPlatform::Reddit,
                                url,
                                topic: truncate_chars(&topic, 260),
                                member_count,
                                online_count: None,
                                activity_hint,
                                persona: persona_ref.map(str::to_string),
                                confidence,
                                source: "reddit_subreddits".to_string(),
                                last_checked: now.clone(),
                            });
                        }
                    }
                }
                Ok(Err(err)) => {
                    warnings.push(format!("reddit_subreddits: {err}"));
                }
                Err(_) => {
                    warnings.push("reddit_subreddits: timed out".to_string());
                }
            }
        }
    }

    // 4. Hydrate Discord invite codes via public v9 API (polite rate limit cap).
    if query.hydrate_discord && platforms.contains(&CommunityPlatform::Discord) {
        let cap = query.max_discord_hydrations.min(MAX_DISCORD_HYDRATIONS_CAP);
        for (idx, code) in discord_codes.into_iter().take(cap).enumerate() {
            let Some(budget) = remaining_budget(deadline, PER_FETCH_TIMEOUT) else {
                warnings.push(
                    "discord_invite: overall deadline exceeded; stopping further hydrations"
                        .to_string(),
                );
                break;
            };
            if idx > 0 {
                tokio::time::sleep(DISCORD_HYDRATION_DELAY.min(budget)).await;
            }
            let Some(budget) = remaining_budget(deadline, PER_FETCH_TIMEOUT) else {
                warnings.push(
                    "discord_invite: overall deadline exceeded; stopping further hydrations"
                        .to_string(),
                );
                break;
            };
            match tokio::time::timeout(
                budget,
                hydrate_discord_invite(&*fetcher, &code, persona_ref),
            )
            .await
            {
                Ok(Ok(Some(hit))) => all_hits.push(hit),
                Ok(Ok(None)) => {}
                Ok(Err(SocialError::Fetch(bs_core::BeastError::Blocked {
                    status: Some(429),
                    ..
                }))) => {
                    warnings.push(
                        "discord_invite: HTTP 429 rate limit reached; stopping further hydrations"
                            .to_string(),
                    );
                    break;
                }
                Ok(Err(err)) => {
                    warnings.push(format!("discord_invite({code}): {err}"));
                }
                Err(_) => {
                    warnings.push(format!("discord_invite({code}): timed out"));
                }
            }
        }
    }

    // 5. Deduplicate by canonical URL, preferring hydrated/higher-confidence hits.
    let mut by_url: HashMap<String, CommunityHit> = HashMap::new();
    for hit in all_hits {
        let key = canonicalize_url(&hit.url).unwrap_or_else(|| hit.url.to_ascii_lowercase());
        match by_url.get(&key) {
            Some(existing) if existing.member_count.is_some() && hit.member_count.is_none() => {}
            Some(existing)
                if existing.member_count.is_some() == hit.member_count.is_some()
                    && existing.confidence >= hit.confidence => {}
            _ => {
                by_url.insert(key, hit);
            }
        }
    }

    let mut hits: Vec<CommunityHit> = by_url.into_values().collect();
    hits.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| {
                b.member_count
                    .unwrap_or(0)
                    .cmp(&a.member_count.unwrap_or(0))
            })
            .then_with(|| a.community.cmp(&b.community))
    });
    hits.truncate(limit);

    let warnings = dedup_warnings_with_counts(warnings);

    Ok(CommunitiesReport {
        query: trimmed.to_string(),
        normalized_query: normalized,
        hits,
        platforms_checked,
        warnings,
        elapsed_ms: elapsed_ms(started),
    })
}

fn dedup_warnings_with_counts(warnings: Vec<String>) -> Vec<String> {
    let mut order: Vec<(String, usize)> = Vec::new();
    let mut index_by_msg: HashMap<String, usize> = HashMap::new();
    for w in warnings {
        if let Some(&idx) = index_by_msg.get(&w) {
            order[idx].1 += 1;
        } else {
            let idx = order.len();
            index_by_msg.insert(w.clone(), idx);
            order.push((w, 1));
        }
    }
    order
        .into_iter()
        .map(|(w, count)| {
            if count > 1 {
                format!("{w} (x{count})")
            } else {
                w
            }
        })
        .collect()
}

/// Supported federated community platforms for zero-key search URL building and JSON parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FediverseKind {
    /// Lemmy (`/api/v3/search`).
    Lemmy,
    /// PieFed (`/api/alpha/search`).
    PieFed,
    /// Mbin (`/api/magazines`).
    Mbin,
    /// Misskey (`/api/channels/search`).
    Misskey,
}

fn normalize_fediverse_host(raw: &str) -> Option<String> {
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

/// Builds a public zero-key community search URL for Lemmy, PieFed, Mbin, or Misskey.
#[must_use]
pub fn build_fediverse_community_search_url(
    kind: FediverseKind,
    instance: &str,
    query: &str,
    limit: usize,
) -> Option<String> {
    let host = normalize_fediverse_host(instance)?;
    let trimmed = query.trim();
    if trimmed.is_empty() || limit == 0 {
        return None;
    }
    let q = encode_param(trimmed);
    let capped = limit.clamp(1, 50);
    Some(match kind {
        FediverseKind::Lemmy => {
            format!("https://{host}/api/v3/search?q={q}&type_=Communities&limit={capped}")
        }
        FediverseKind::PieFed => {
            format!("https://{host}/api/alpha/search?q={q}&type_=Communities&limit={capped}")
        }
        FediverseKind::Mbin => format!("https://{host}/api/magazines?q={q}&perPage={capped}"),
        FediverseKind::Misskey => {
            format!("https://{host}/api/channels/search?query={q}&limit={capped}")
        }
    })
}

/// Parses Lemmy, PieFed, Mbin, or Misskey community search JSON into [`CommunityHit`] entries.
#[must_use]
pub fn parse_fediverse_communities_json(
    kind: FediverseKind,
    val: &Value,
    instance: &str,
    limit: usize,
) -> Vec<CommunityHit> {
    let host = normalize_fediverse_host(instance).unwrap_or_else(|| instance.trim().to_string());
    let now = current_utc_timestamp();
    let source = match kind {
        FediverseKind::Lemmy => "lemmy_api",
        FediverseKind::PieFed => "piefed_api",
        FediverseKind::Mbin => "mbin_api",
        FediverseKind::Misskey => "misskey_api",
    };

    match kind {
        FediverseKind::Lemmy | FediverseKind::PieFed => val
            .get("communities")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .take(limit)
                    .filter_map(|entry| {
                        let c = entry.get("community").unwrap_or(entry);
                        let name = c
                            .get("title")
                            .or_else(|| c.get("name"))
                            .and_then(Value::as_str)?
                            .trim()
                            .to_string();
                        let url = c
                            .get("actor_id")
                            .or_else(|| c.get("url"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| {
                                let slug = c.get("name").and_then(Value::as_str).unwrap_or(&name);
                                format!("https://{host}/c/{slug}")
                            });
                        let topic = c
                            .get("description")
                            .and_then(Value::as_str)
                            .map(|d| truncate_chars(d, 260))
                            .unwrap_or_default();
                        let member_count = entry
                            .pointer("/counts/subscribers")
                            .or_else(|| c.get("subscribers"))
                            .and_then(Value::as_u64);
                        let activity_hint = activity_hint_from_counts(member_count, None);
                        Some(CommunityHit {
                            community: name,
                            platform: CommunityPlatform::Lemmy,
                            url,
                            topic,
                            member_count,
                            online_count: None,
                            activity_hint,
                            persona: None,
                            confidence: 0.65,
                            source: source.to_string(),
                            last_checked: now.clone(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        FediverseKind::Mbin => val
            .get("items")
            .and_then(Value::as_array)
            .or_else(|| val.as_array())
            .map(|arr| {
                arr.iter()
                    .take(limit)
                    .filter_map(|m| {
                        let slug = m.get("name").and_then(Value::as_str)?;
                        let title = m
                            .get("title")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or(slug)
                            .to_string();
                        let url = m
                            .get("apId")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("https://{host}/m/{slug}"));
                        let topic = m
                            .get("description")
                            .and_then(Value::as_str)
                            .map(|d| truncate_chars(d, 260))
                            .unwrap_or_default();
                        let member_count = m.get("subscriptionsCount").and_then(Value::as_u64);
                        let activity_hint = activity_hint_from_counts(member_count, None);
                        Some(CommunityHit {
                            community: title,
                            platform: CommunityPlatform::Forum,
                            url,
                            topic,
                            member_count,
                            online_count: None,
                            activity_hint,
                            persona: None,
                            confidence: 0.6,
                            source: source.to_string(),
                            last_checked: now.clone(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        FediverseKind::Misskey => val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .take(limit)
                    .filter_map(|ch| {
                        let id = ch.get("id").and_then(Value::as_str)?;
                        let name = ch.get("name").and_then(Value::as_str)?.to_string();
                        let topic = ch
                            .get("description")
                            .and_then(Value::as_str)
                            .map(|d| truncate_chars(d, 260))
                            .unwrap_or_default();
                        let member_count = ch.get("usersCount").and_then(Value::as_u64);
                        let activity_hint = activity_hint_from_counts(member_count, None);
                        Some(CommunityHit {
                            community: name,
                            platform: CommunityPlatform::Forum,
                            url: format!("https://{host}/channels/{id}"),
                            topic,
                            member_count,
                            online_count: None,
                            activity_hint,
                            persona: None,
                            confidence: 0.6,
                            source: source.to_string(),
                            last_checked: now.clone(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn extracts_and_deduplicates_discord_invite_codes() {
        let sample = r#"
            Join https://discord.gg/rust-lang today!
            Mirror: https://discord.com/invite/AbCd123?event=99
            Dup: https://discordapp.com/invite/abcd123)
            Skip: https://discord.com/servers/gaming
            Skip2: https://discord.com/invite/login
        "#;
        let codes = extract_discord_invite_codes(sample);
        assert_eq!(codes, vec!["rust-lang", "AbCd123"]);
        assert_eq!(
            build_discord_invite_api_url("rust-lang").as_deref(),
            Some("https://discord.com/api/v9/invites/rust-lang?with_counts=true")
        );
        assert!(build_discord_invite_api_url("login").is_none());
    }

    #[test]
    fn parses_discord_invite_json_with_live_counts() {
        let json: Value = serde_json::from_str(
            r#"{
                "code": "rust-lang",
                "guild": {
                    "id": "273534239310479360",
                    "name": "Rust Programming Language",
                    "description": "Systems programming developer community"
                },
                "approximate_member_count": 120000,
                "approximate_presence_count": 18000
            }"#,
        )
        .expect("json");
        let hit =
            parse_discord_invite_json(&json, "fallback", Some("developer"), "2026-01-01T00:00:00Z")
                .expect("hit");
        assert_eq!(hit.platform, CommunityPlatform::Discord);
        assert_eq!(hit.url, "https://discord.gg/rust-lang");
        assert_eq!(hit.member_count, Some(120_000));
        assert_eq!(hit.online_count, Some(18_000));
        assert_eq!(hit.source, "discord_invite_api");
        assert!(hit.confidence > 0.7);
        assert!(hit.activity_hint.contains("high live activity"));
        assert!(hit.activity_hint.contains("strong developer fit"));
    }

    #[test]
    fn builds_and_parses_threads_webfinger_and_oembed() {
        let wf_url = build_threads_webfinger_url("@rustlang").expect("webfinger url");
        assert_eq!(
            wf_url,
            "https://threads.net/.well-known/webfinger?resource=acct%3Arustlang%40threads%2Enet"
        );
        let wf_json: Value = serde_json::from_str(
            r#"{
                "subject": "acct:rustlang@threads.net",
                "links": [
                    {"rel": "http://webfinger.net/rel/profile-page", "href": "https://www.threads.net/@rustlang"}
                ]
            }"#,
        )
        .expect("wf json");
        let wf_hit = parse_threads_webfinger_json(
            &wf_json,
            "rustlang",
            Some("developer"),
            "2026-01-01T00:00:00Z",
        )
        .expect("wf hit");
        assert_eq!(wf_hit.platform, CommunityPlatform::Threads);
        assert_eq!(wf_hit.url, "https://www.threads.net/@rustlang");
        assert_eq!(wf_hit.source, "threads_webfinger");

        let oe_url = build_threads_oembed_url("https://www.threads.net/@rustlang/post/abc123")
            .expect("oembed url");
        assert!(oe_url.starts_with("https://www.threads.net/oembed?url="));
        assert!(build_threads_oembed_url("https://example.com/not-threads").is_none());

        let oe_json: Value = serde_json::from_str(
            r#"{
                "author_name": "rustlang",
                "author_url": "https://www.threads.net/@rustlang",
                "title": "Rust release notes thread"
            }"#,
        )
        .expect("oe json");
        let oe_hit = parse_threads_oembed_json(
            &oe_json,
            "https://www.threads.net/@rustlang/post/abc123",
            None,
            "2026-01-01T00:00:00Z",
        )
        .expect("oe hit");
        assert_eq!(oe_hit.source, "threads_oembed");
        assert_eq!(oe_hit.community, "rustlang");
    }

    #[test]
    fn validates_whatsapp_channel_and_caps_og_extraction() {
        assert!(is_valid_whatsapp_channel_url(
            "https://whatsapp.com/channel/0029VaExample123"
        ));
        assert!(!is_valid_whatsapp_channel_url(
            "https://chat.whatsapp.com/PrivateGroupInvite"
        ));
        assert!(is_blocked_community_host(
            "https://disboard.org/servers/tag/rust"
        ));
        assert!(is_blocked_community_host("https://top.gg/servers"));
        assert!(is_blocked_community_host("https://discord.com/servers"));
        assert!(is_blocked_community_host("https://chat.whatsapp.com/abc"));

        let html = r#"<html><head>
            <meta property="og:title" content="Rust News Channel" />
            <meta property="og:description" content="Daily Rust releases and crates" />
            <meta property="og:image" content="https://pps.whatsapp.net/img.jpg" />
        </head><body>ok</body></html>"#;
        let og = extract_whatsapp_og_meta(
            html.as_bytes(),
            "https://whatsapp.com/channel/0029VaExample123",
        );
        assert_eq!(og.title.as_deref(), Some("Rust News Channel"));
        assert_eq!(
            og.description.as_deref(),
            Some("Daily Rust releases and crates")
        );
        assert_eq!(
            og.image.as_deref(),
            Some("https://pps.whatsapp.net/img.jpg")
        );

        // Verify bytes past 300 KB cap are ignored.
        let mut big = vec![b' '; MAX_WHATSAPP_OG_BYTES + 128];
        big.extend_from_slice(html.as_bytes());
        let capped_og =
            extract_whatsapp_og_meta(&big, "https://whatsapp.com/channel/0029VaExample123");
        assert!(capped_og.title.is_none());
    }

    #[test]
    fn builds_expected_search_queries_for_all_platforms() {
        assert!(
            build_platform_search_queries(CommunityPlatform::Discord, "rust")
                .iter()
                .any(|q| q.starts_with("site:discord.gg "))
        );
        assert!(
            build_platform_search_queries(CommunityPlatform::Threads, "design")
                .iter()
                .any(|q| q.starts_with("site:threads.net/@ "))
        );
        assert_eq!(
            build_platform_search_queries(CommunityPlatform::WhatsApp, "ai"),
            vec!["site:whatsapp.com/channel ai"]
        );
        assert_eq!(
            build_platform_search_queries(CommunityPlatform::Reddit, "saas"),
            vec!["site:reddit.com/r/ saas"]
        );
        assert_eq!(
            build_platform_search_queries(CommunityPlatform::Facebook, "founders"),
            vec!["site:facebook.com/groups/ founders"]
        );
        let x_queries = build_platform_search_queries(CommunityPlatform::X, "rust");
        assert!(
            x_queries
                .iter()
                .any(|q| q.starts_with("site:x.com/i/communities "))
        );
        assert!(
            x_queries
                .iter()
                .any(|q| q.starts_with("site:x.com/i/lists "))
        );
    }

    #[test]
    fn overlay_loader_is_fail_safe_on_missing_and_malformed_files() {
        let missing = std::env::temp_dir().join("bs_communities_overlay_does_not_exist_12345");
        let loaded = load_communities_overlay_from(&missing);
        assert!(!loaded.items.is_empty());

        let tmp = std::env::temp_dir().join(format!(
            "bs_communities_overlay_test_{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp);
        std::fs::write(tmp.join("communities.toml"), "[[communities]\nbroken = [")
            .expect("write malformed");
        let bad = load_communities_overlay_from(&tmp);
        assert!(!bad.items.is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parses_awesome_list_and_filters_blocked_hosts() {
        let md = r#"
- [Rust Devs](https://discord.gg/rust-lang) - Friendly systems programming server
- [Blocked](https://disboard.org/server/123) - Rust server on gated site
- [r/rust](https://www.reddit.com/r/rust/) - Rust community discussions
"#;
        let hits = parse_awesome_list_entries(
            md,
            "rust",
            "awesome-discord-communities",
            Some("developer"),
            "2026-01-01T00:00:00Z",
        );
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| !h.url.contains("disboard.org")));
    }

    #[test]
    fn format_unix_utc_formats_known_epoch() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[tokio::test]
    async fn discover_communities_hydrates_discord_and_deduplicates() {
        let ddg_html = r#"<html><body>
            <div class="result"><a class="result__a" href="https://discord.gg/rust-lang">Rust Server</a><div class="result__snippet">Systems programming devs</div></div>
            <div class="result"><a class="result__a" href="https://disboard.org/servers/tag/rust">Gated</a><div class="result__snippet">Must be dropped</div></div>
            <div class="result"><a class="result__a" href="https://www.reddit.com/r/rust/">r/rust</a><div class="result__snippet">Rust discussions</div></div>
        </body></html>"#;
        let invite_json = r#"{
            "code": "rust-lang",
            "guild": {
                "name": "Rust Programming Language",
                "description": "Official Rust developer community"
            },
            "approximate_member_count": 120000,
            "approximate_presence_count": 15000
        }"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_html("html.duckduckgo.com", ddg_html)
                .with_json("discord.com/api/v9/invites/rust-lang", invite_json)
                .with_status("raw.githubusercontent.com", 404, "text/plain", "not found"),
        );

        let report = discover_communities(
            mock.clone(),
            CommunitiesQuery::new("rust")
                .with_persona("developer")
                .with_platforms(vec![CommunityPlatform::Discord, CommunityPlatform::Reddit]),
        )
        .await
        .expect("report");

        mock.assert_no_fallbacks();
        assert_eq!(report.normalized_query, "rust");
        assert_eq!(report.platforms_checked, vec!["discord", "reddit"]);
        assert!(report.hits.iter().all(|h| !h.url.contains("disboard.org")));
        let discord_hit = report
            .hits
            .iter()
            .find(|h| h.platform == CommunityPlatform::Discord)
            .expect("discord hit");
        assert_eq!(discord_hit.source, "discord_invite_api");
        assert_eq!(discord_hit.member_count, Some(120_000));
        assert_eq!(discord_hit.online_count, Some(15_000));
    }

    #[tokio::test]
    async fn discover_communities_rejects_empty_query() {
        let mock = Arc::new(MockFetcher::new());
        let err = discover_communities(mock, CommunitiesQuery::new("   "))
            .await
            .expect_err("empty query should fail");
        assert!(matches!(err, SocialError::EmptyQuery));
    }

    #[tokio::test]
    async fn discover_communities_stops_hydrating_on_429() {
        let md =
            "- [One](https://discord.gg/alpha1) - rust\n- [Two](https://discord.gg/beta2) - rust\n";
        let mock = Arc::new(
            MockFetcher::new()
                .with_status("raw.githubusercontent.com", 200, "text/plain", md)
                .with_status("discord.com/api/v9/invites/", 429, "application/json", "{}")
                .with_html("html.duckduckgo.com", "<html><body></body></html>"),
        );
        let report = discover_communities(
            mock,
            CommunitiesQuery::new("rust").with_platforms(vec![CommunityPlatform::Discord]),
        )
        .await
        .expect("report should succeed gracefully on 429");
        assert!(report.warnings.iter().any(|w| w.contains("429")));
    }

    #[tokio::test]
    async fn fetch_whatsapp_channel_og_refuses_chat_invites() {
        let mock = Arc::new(MockFetcher::new());
        let err = fetch_whatsapp_channel_og(&*mock, "https://chat.whatsapp.com/ABC123", None)
            .await
            .expect_err("chat invite must be refused");
        assert!(matches!(err, SocialError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn discover_communities_limit_zero_returns_empty_without_fetching() {
        let mock = Arc::new(MockFetcher::new());
        let report = discover_communities(
            mock.clone(),
            CommunitiesQuery::new("zzzzqqqq9999").with_limit(0),
        )
        .await
        .expect("limit 0 should return empty report");
        assert!(report.hits.is_empty());
        assert!(report.warnings.is_empty());
        assert!(mock.recorded_requests().is_empty());
        assert!(
            CURATED_AWESOME_LIST_URLS
                .iter()
                .all(|(name, _)| *name != "awesome-communities")
        );
    }

    #[tokio::test]
    async fn discover_communities_deduplicates_identical_warnings_with_count() {
        let mock =
            Arc::new(MockFetcher::new().with_status("html.duckduckgo.com", 403, "text/html", ""));
        let mut q = CommunitiesQuery::new("rust").with_platforms(vec![CommunityPlatform::Discord]);
        q.include_awesome_lists = false;
        q.hydrate_discord = false;
        let report = discover_communities(mock, q)
            .await
            .expect("report should succeed");
        assert_eq!(report.warnings.len(), 1);
        assert!(
            report.warnings[0].contains("search_extract(discord):")
                && report.warnings[0].ends_with("(x2)"),
            "expected deduplicated (x2) warning, got: {:?}",
            report.warnings
        );
    }

    #[test]
    fn fediverse_community_search_urls_and_parsers_work() {
        assert_eq!(
            build_fediverse_community_search_url(FediverseKind::Lemmy, "lemmy.world", "rust", 10)
                .as_deref(),
            Some("https://lemmy.world/api/v3/search?q=rust&type_=Communities&limit=10")
        );
        assert_eq!(
            build_fediverse_community_search_url(FediverseKind::PieFed, "piefed.social", "rust", 5)
                .as_deref(),
            Some("https://piefed.social/api/alpha/search?q=rust&type_=Communities&limit=5")
        );
        assert_eq!(
            build_fediverse_community_search_url(FediverseKind::Mbin, "kbin.social", "rust", 8)
                .as_deref(),
            Some("https://kbin.social/api/magazines?q=rust&perPage=8")
        );
        assert_eq!(
            build_fediverse_community_search_url(FediverseKind::Misskey, "misskey.io", "rust", 6)
                .as_deref(),
            Some("https://misskey.io/api/channels/search?query=rust&limit=6")
        );
        assert!(
            build_fediverse_community_search_url(FediverseKind::Lemmy, "bad/host", "rust", 5)
                .is_none()
        );

        let lemmy_json: Value = serde_json::from_str(
            r#"{"communities":[{"community":{"name":"rust","title":"Rust","actor_id":"https://lemmy.world/c/rust","description":"Rust lang"},"counts":{"subscribers":4200}}]}"#,
        )
        .expect("lemmy json");
        let lemmy_hits =
            parse_fediverse_communities_json(FediverseKind::Lemmy, &lemmy_json, "lemmy.world", 5);
        assert_eq!(lemmy_hits.len(), 1);
        assert_eq!(lemmy_hits[0].member_count, Some(4200));

        let mbin_json: Value = serde_json::from_str(
            r#"{"items":[{"name":"rust","title":"Rust Mag","subscriptionsCount":300}]}"#,
        )
        .expect("mbin json");
        let mbin_hits =
            parse_fediverse_communities_json(FediverseKind::Mbin, &mbin_json, "kbin.social", 5);
        assert_eq!(mbin_hits.len(), 1);
        assert_eq!(mbin_hits[0].url, "https://kbin.social/m/rust");

        let mk_json: Value =
            serde_json::from_str(r#"[{"id":"ch1","name":"Rustaceans","usersCount":150}]"#)
                .expect("mk json");
        let mk_hits =
            parse_fediverse_communities_json(FediverseKind::Misskey, &mk_json, "misskey.io", 5);
        assert_eq!(mk_hits.len(), 1);
        assert_eq!(mk_hits[0].url, "https://misskey.io/channels/ch1");
    }
}
