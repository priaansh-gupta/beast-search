#![forbid(unsafe_code)]
//! Tech news aggregator: Hacker News Algolia, Lobsters, Product Hunt, Dev.to, Hashnode, and RSS/Atom feeds.

use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use bs_core::traits::{Fetcher, ImpersonateProfile};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    RrfItem, api_get, api_post_json, elapsed_ms, encode_param, error_to_diagnostic, fetch_json,
    fetch_text, fuse_rrf, strip_html_tags, truncate_chars,
};

/// Supported tech news sources for `bs news`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewsSource {
    /// Hacker News Algolia search API.
    HackerNews,
    /// Lobste.rs JSON feed/search.
    Lobsters,
    /// Product Hunt public feed.
    ProductHunt,
    /// Dev.to Forem REST API.
    DevTo,
    /// Hashnode GraphQL API.
    Hashnode,
    /// Google News zero-key RSS (global, country, and topic editions).
    GoogleNews,
    /// Forex Factory weekly economic calendar JSON feed (`nfs.faireconomy.media`).
    ForexFactory,
    /// Custom RSS or Atom feed URL.
    Rss,
}

impl NewsSource {
    /// Default built-in sources queried when none are specified.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::HackerNews,
            Self::Lobsters,
            Self::ProductHunt,
            Self::DevTo,
        ]
    }
}

/// Parameters for a `bs news` search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsQuery {
    /// Search topic or keywords.
    pub query: String,
    /// Sources to fan out to (defaults to all 5 built-in sources if empty).
    #[serde(default)]
    pub sources: Vec<NewsSource>,
    /// Additional custom RSS/Atom feed URLs.
    #[serde(default)]
    pub feed_urls: Vec<String>,
    /// Maximum fused items to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Optional ISO-2 country code for Google News local edition (e.g., `"US"`, `"IN"`, `"GB"`).
    #[serde(default)]
    pub country: Option<String>,
    /// Optional Google News topic (`"world"`, `"nation"`, `"business"`, `"technology"`,
    /// `"entertainment"`, `"sports"`, `"science"`, `"health"`, `"finance"`).
    #[serde(default)]
    pub topic: Option<String>,
    /// Optional currency filter for Forex Factory economic calendar events (e.g., `"USD"`, `"EUR"`).
    #[serde(default)]
    pub currency: Option<String>,
    /// Optional impact filter for Forex Factory economic calendar events (`"High"`, `"Medium"`, `"Low"`, `"Holiday"`).
    #[serde(default)]
    pub impact: Option<String>,
    /// Optional recency window preset (`"latest"`, `"1d"`, `"3d"`, `"7d"`, `"1w"`, `"30d"`, `"1m"`).
    #[serde(default)]
    pub window: Option<String>,
    /// Optional recency lookback in days (e.g. `7` -> last 7 days).
    #[serde(default)]
    pub days: Option<u32>,
    /// Optional inclusive lower publication date bound (`YYYY-MM-DD`).
    #[serde(default)]
    pub since: Option<String>,
    /// Optional inclusive upper publication date bound (`YYYY-MM-DD`).
    #[serde(default)]
    pub until: Option<String>,
}

const fn default_limit() -> usize {
    20
}

impl NewsQuery {
    /// Creates a new news query with default sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: NewsSource::defaults(),
            feed_urls: Vec::new(),
            limit: 20,
            country: None,
            topic: None,
            currency: None,
            impact: None,
            window: None,
            days: None,
            since: None,
            until: None,
        }
    }

    /// Resolves `window`, `days`, `since`, and `until` into a recency specification string.
    #[must_use]
    pub fn effective_recency_spec(&self) -> Option<String> {
        let since = self
            .since
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let until = self
            .until
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if since.is_some() || until.is_some() {
            return Some(format!(
                "{}..{}",
                since.unwrap_or_default(),
                until.unwrap_or_default()
            ));
        }
        if let Some(d) = self.days.filter(|&d| d > 0) {
            return Some(format!("{d}d"));
        }
        self.window
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }
}

/// Normalized news item returned by `bs news`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewsItem {
    /// Article or post title.
    pub title: String,
    /// Canonical destination URL.
    pub url: String,
    /// Originating platform or feed label.
    pub source: String,
    /// Author or handle if available.
    pub author: Option<String>,
    /// Upvotes, points, or reactions if available.
    pub points: Option<i64>,
    /// Comment count if available.
    pub comments: Option<i64>,
    /// Short summary or snippet.
    pub snippet: String,
    /// ISO-8601 or RFC-2822 publication timestamp if available.
    pub published_at: Option<String>,
    /// Fused Reciprocal Rank Fusion score.
    pub score: f64,
}

impl RrfItem for NewsItem {
    fn item_url(&self) -> &str {
        &self.url
    }
    fn set_score(&mut self, score: f64) {
        self.score = score;
    }
    fn score(&self) -> f64 {
        self.score
    }
}

/// Parses a recency specification into an optional `(from_unix, to_unix)` timestamp range.
///
/// Supported presets: `"latest"`, `"1d"`, `"3d"`, `"7d"`, `"1w"`, `"30d"`, `"1m"`,
/// or ISO date ranges `"YYYY-MM-DD..YYYY-MM-DD"` (either endpoint may be omitted).
#[must_use]
pub fn parse_recency_cutoff(spec: &str) -> Option<(Option<i64>, Option<i64>)> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())?;
    parse_recency_cutoff_at(spec, now)
}

/// Deterministic variant of [`parse_recency_cutoff`] relative to `now_secs` (Unix epoch).
#[must_use]
pub fn parse_recency_cutoff_at(spec: &str, now_secs: i64) -> Option<(Option<i64>, Option<i64>)> {
    let trimmed = spec.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    const DAY: i64 = 86_400;
    match trimmed.as_str() {
        "latest" | "1d" => return Some((Some(now_secs.saturating_sub(DAY)), None)),
        "3d" => return Some((Some(now_secs.saturating_sub(3 * DAY)), None)),
        "7d" | "1w" => return Some((Some(now_secs.saturating_sub(7 * DAY)), None)),
        "30d" | "1m" => return Some((Some(now_secs.saturating_sub(30 * DAY)), None)),
        _ => {}
    }
    if let Some(days_s) = trimmed.strip_suffix('d')
        && let Ok(days) = days_s.parse::<i64>()
        && days > 0
        && days <= 3650
    {
        return Some((Some(now_secs.saturating_sub(days * DAY)), None));
    }
    if let Some((from_s, to_s)) = trimmed.split_once("..") {
        let from_s = from_s.trim();
        let to_s = to_s.trim();
        let from = if from_s.is_empty() {
            None
        } else {
            Some(parse_iso_date_start_unix(from_s)?)
        };
        let to = if to_s.is_empty() {
            None
        } else {
            Some(parse_iso_date_start_unix(to_s)?.saturating_add(DAY - 1))
        };
        if from.is_none() && to.is_none() {
            return None;
        }
        return Some((from, to));
    }
    None
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn format_unix_date_utc(unix_secs: i64) -> String {
    let (y, m, d) = civil_from_days(unix_secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

fn parse_iso_date_start_unix(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400)
}

/// Parses an ISO-8601 or RFC-2822 timestamp string into Unix epoch seconds.
fn parse_item_timestamp_unix(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        let base = parse_iso_date_start_unix(s)?;
        if s.len() >= 19 && matches!(s.as_bytes()[10], b'T' | b't' | b' ') {
            let hh: i64 = s.get(11..13)?.parse().ok()?;
            let mm: i64 = s.get(14..16)?.parse().ok()?;
            let ss: i64 = s.get(17..19)?.parse().ok()?;
            if hh < 24 && mm < 60 && ss < 60 {
                return Some(base + hh * 3600 + mm * 60 + ss);
            }
        }
        return Some(base);
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    let offset = usize::from(parts.first().is_some_and(|p| p.ends_with(',')));
    if parts.len() >= offset + 4 {
        let day: i64 = parts[offset].parse().ok()?;
        let month: i64 = match parts[offset + 1].to_ascii_lowercase().as_str() {
            "jan" => 1,
            "feb" => 2,
            "mar" => 3,
            "apr" => 4,
            "may" => 5,
            "jun" => 6,
            "jul" => 7,
            "aug" => 8,
            "sep" => 9,
            "oct" => 10,
            "nov" => 11,
            "dec" => 12,
            _ => return None,
        };
        let year: i64 = parts[offset + 2].parse().ok()?;
        let base = days_from_civil(year, month, day) * 86_400;
        let mut hms = parts[offset + 3].split(':');
        let hh: i64 = hms.next()?.parse().ok()?;
        let mm: i64 = hms.next()?.parse().ok()?;
        let ss: i64 = hms.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        if hh < 24 && mm < 60 && ss < 60 {
            return Some(base + hh * 3600 + mm * 60 + ss);
        }
        return Some(base);
    }
    None
}

fn google_news_recency_clause(
    recency: Option<&str>,
    cutoff: Option<(Option<i64>, Option<i64>)>,
) -> Option<String> {
    if let Some(spec) = recency.map(|s| s.trim().to_ascii_lowercase()) {
        match spec.as_str() {
            "latest" | "1d" => return Some("when:1d".to_string()),
            "3d" | "7d" | "1w" => return Some("when:7d".to_string()),
            "30d" | "1m" => return Some("when:30d".to_string()),
            _ => {}
        }
    }
    let (from, to) = cutoff?;
    let mut parts = Vec::new();
    if let Some(f) = from {
        parts.push(format!("after:{}", format_unix_date_utc(f)));
    }
    if let Some(t) = to {
        parts.push(format!("before:{}", format_unix_date_utc(t)));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn devto_top_days(recency: Option<&str>) -> Option<u16> {
    match recency.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("latest" | "1d") => Some(1),
        Some("3d" | "7d" | "1w") => Some(7),
        Some("30d" | "1m") => Some(30),
        _ => None,
    }
}

fn item_within_cutoff(item: &NewsItem, cutoff: Option<(Option<i64>, Option<i64>)>) -> bool {
    let Some((from, to)) = cutoff else {
        return true;
    };
    let Some(raw) = item.published_at.as_deref() else {
        return true;
    };
    let Some(ts) = parse_item_timestamp_unix(raw) else {
        return true;
    };
    if let Some(min_ts) = from
        && ts < min_ts
    {
        return false;
    }
    if let Some(max_ts) = to
        && ts > max_ts
    {
        return false;
    }
    true
}

/// Executes a concurrent `bs news` search with URL deduplication and RRF fusion.
pub async fn search_news(
    fetcher: Arc<dyn Fetcher>,
    query: NewsQuery,
) -> SocialResult<SocialSearchResponse<NewsItem>> {
    search_news_with_recency(fetcher, query, None).await
}

/// Executes a concurrent `bs news` search with optional recency pushdown and post-filtering.
///
/// Kept as a separate entry point so [`NewsQuery`] remains struct-literal compatible
/// with sibling crates.
pub async fn search_news_with_recency(
    fetcher: Arc<dyn Fetcher>,
    query: NewsQuery,
    recency: Option<&str>,
) -> SocialResult<SocialSearchResponse<NewsItem>> {
    let query_recency = query.effective_recency_spec();
    let recency_clean = recency
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(query_recency.as_deref());
    let recency_cutoff = recency_clean.and_then(parse_recency_cutoff);
    if recency_clean.is_some() && recency_cutoff.is_none() {
        return Err(SocialError::InvalidInput(format!(
            "unknown recency filter '{}'; expected one of: latest, 1d, 3d, 7d, 1w, 30d, 1m, <N>d, or YYYY-MM-DD..YYYY-MM-DD",
            recency_clean.unwrap_or_default()
        )));
    }
    let recency_owned = recency_clean.map(str::to_string);
    let trimmed = query.query.trim();
    let country = normalize_country_code(query.country.as_deref());
    let topic = match query
        .topic
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match normalize_topic(Some(raw)) {
            Some(normalized) => Some(normalized),
            None => {
                return Err(SocialError::InvalidInput(format!(
                    "unknown news topic '{raw}'; expected one of: world, nation, business, technology, entertainment, sports, science, health, finance"
                )));
            }
        },
        None => None,
    };
    let mut validated_feeds = Vec::with_capacity(query.feed_urls.len());
    for raw_feed in &query.feed_urls {
        let trimmed_feed = raw_feed.trim();
        let validated = bs_core::ssrf::validate_public_http_url(trimmed_feed).map_err(|err| {
            SocialError::InvalidInput(format!(
                "invalid or non-public feed URL '{trimmed_feed}': {err}"
            ))
        })?;
        validated_feeds.push(validated.as_str().to_string());
    }
    let is_finance_topic = matches!(topic.as_deref(), Some("FINANCE"));
    let ff_requested = query.sources.contains(&NewsSource::ForexFactory)
        || is_finance_topic
        || query
            .currency
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        || query
            .impact
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
    let has_feed_urls = !validated_feeds.is_empty();
    let is_headline_mode = (trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("top")
        || trimmed.eq_ignore_ascii_case("headlines"))
        && (country.is_some() || topic.is_some() || ff_requested || has_feed_urls);

    if trimmed.is_empty() && !is_headline_mode {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse {
            query: trimmed.to_string(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        });
    }
    let started = Instant::now();
    let per_source = query.limit.clamp(5, 30);
    let mut set: JoinSet<(&'static str, f64, SocialResult<Vec<NewsItem>>)> = JoinSet::new();

    if is_headline_mode {
        if country.is_some() || topic.as_deref().is_some_and(|t| t != "FINANCE") {
            let f = Arc::clone(&fetcher);
            let cc = country.clone();
            let tp = topic.clone().filter(|t| t != "FINANCE");
            let tp_task = tp.clone();
            let gnews_q = match google_news_recency_clause(recency_owned.as_deref(), recency_cutoff)
            {
                Some(clause)
                    if !trimmed.is_empty()
                        && !trimmed.eq_ignore_ascii_case("top")
                        && !trimmed.eq_ignore_ascii_case("headlines") =>
                {
                    format!("{trimmed} {clause}")
                }
                Some(clause) => clause,
                None => trimmed.to_string(),
            };
            set.spawn(async move {
                (
                    "google_news",
                    1.2,
                    fetch_google_news(&*f, &gnews_q, cc.as_deref(), tp_task.as_deref(), per_source)
                        .await,
                )
            });
            // Also fan out to curated direct country/global RSS channels.
            for feed in crate::news_feeds::select_news_feeds(country.as_deref(), tp.as_deref(), 6) {
                let f = Arc::clone(&fetcher);
                let url = feed.url.clone();
                let q = String::new();
                set.spawn(
                    async move { ("rss", 1.05, fetch_rss_feed(&*f, &url, &q, per_source).await) },
                );
            }
        }
        if ff_requested {
            let f = Arc::clone(&fetcher);
            let cur = query.currency.clone();
            let imp = query.impact.clone();
            let q = if trimmed.eq_ignore_ascii_case("top")
                || trimmed.eq_ignore_ascii_case("headlines")
            {
                String::new()
            } else {
                trimmed.to_string()
            };
            set.spawn(async move {
                (
                    "forex_factory",
                    1.25,
                    fetch_forex_factory_calendar(
                        &*f,
                        cur.as_deref(),
                        imp.as_deref(),
                        &q,
                        per_source,
                    )
                    .await,
                )
            });
        }
    } else {
        let sources = if query.sources.is_empty() {
            NewsSource::defaults()
        } else {
            query.sources.clone()
        };
        let mut included_gnews = false;
        let mut included_ff = false;

        for src in sources {
            let f = Arc::clone(&fetcher);
            let q = trimmed.to_string();
            match src {
                NewsSource::HackerNews => {
                    let cutoff = recency_cutoff;
                    set.spawn(async move {
                        (
                            "hackernews",
                            1.2,
                            fetch_hn_with_cutoff(&*f, &q, per_source, cutoff).await,
                        )
                    });
                }
                NewsSource::Lobsters => {
                    set.spawn(async move {
                        ("lobsters", 1.0, fetch_lobsters(&*f, &q, per_source).await)
                    });
                }
                NewsSource::ProductHunt => {
                    set.spawn(async move {
                        (
                            "producthunt",
                            0.9,
                            fetch_product_hunt(&*f, &q, per_source).await,
                        )
                    });
                }
                NewsSource::DevTo => {
                    let top_days = devto_top_days(recency_owned.as_deref());
                    set.spawn(async move {
                        (
                            "devto",
                            0.95,
                            fetch_devto_with_top(&*f, &q, per_source, top_days).await,
                        )
                    });
                }
                NewsSource::Hashnode => {
                    let prefer_new = recency_owned.is_some();
                    set.spawn(async move {
                        (
                            "hashnode",
                            0.9,
                            fetch_hashnode_with_recency(&*f, &q, per_source, prefer_new).await,
                        )
                    });
                }
                NewsSource::GoogleNews => {
                    included_gnews = true;
                    let cc = country.clone();
                    let tp = topic.clone().filter(|t| t != "FINANCE");
                    let gnews_q = match google_news_recency_clause(
                        recency_owned.as_deref(),
                        recency_cutoff,
                    ) {
                        Some(clause) => format!("{q} {clause}"),
                        None => q,
                    };
                    set.spawn(async move {
                        (
                            "google_news",
                            1.1,
                            fetch_google_news(
                                &*f,
                                &gnews_q,
                                cc.as_deref(),
                                tp.as_deref(),
                                per_source,
                            )
                            .await,
                        )
                    });
                }
                NewsSource::ForexFactory => {
                    included_ff = true;
                    let cur = query.currency.clone();
                    let imp = query.impact.clone();
                    set.spawn(async move {
                        (
                            "forex_factory",
                            1.2,
                            fetch_forex_factory_calendar(
                                &*f,
                                cur.as_deref(),
                                imp.as_deref(),
                                &q,
                                per_source,
                            )
                            .await,
                        )
                    });
                }
                NewsSource::Rss => {}
            }
        }

        if !included_ff && ff_requested {
            let f = Arc::clone(&fetcher);
            let cur = query.currency.clone();
            let imp = query.impact.clone();
            let q = trimmed.to_string();
            set.spawn(async move {
                (
                    "forex_factory",
                    1.2,
                    fetch_forex_factory_calendar(
                        &*f,
                        cur.as_deref(),
                        imp.as_deref(),
                        &q,
                        per_source,
                    )
                    .await,
                )
            });
        }

        if !included_gnews
            && (country.is_some() || topic.as_deref().is_some_and(|t| t != "FINANCE"))
        {
            let f = Arc::clone(&fetcher);
            let q = trimmed.to_string();
            let cc = country.clone();
            let tp = topic.clone().filter(|t| t != "FINANCE");
            let tp_task = tp.clone();
            let gnews_q = match google_news_recency_clause(recency_owned.as_deref(), recency_cutoff)
            {
                Some(clause) => format!("{q} {clause}"),
                None => q,
            };
            set.spawn(async move {
                (
                    "google_news",
                    1.1,
                    fetch_google_news(&*f, &gnews_q, cc.as_deref(), tp_task.as_deref(), per_source)
                        .await,
                )
            });
            for feed in crate::news_feeds::select_news_feeds(country.as_deref(), tp.as_deref(), 4) {
                let f = Arc::clone(&fetcher);
                let url = feed.url.clone();
                let q = trimmed.to_string();
                set.spawn(
                    async move { ("rss", 1.0, fetch_rss_feed(&*f, &url, &q, per_source).await) },
                );
            }
        }
    }

    for feed_url in &validated_feeds {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        let url = feed_url.clone();
        set.spawn(async move { ("rss", 1.0, fetch_rss_feed(&*f, &url, &q, per_source).await) });
    }

    let mut batches = Vec::new();
    let mut warnings: Vec<PlatformDiagnostic> = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_name, weight, Ok(mut items))) => {
                if recency_cutoff.is_some() {
                    items.retain(|item| item_within_cutoff(item, recency_cutoff));
                }
                batches.push((weight, items));
            }
            Ok((name, _weight, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "news".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let items = fuse_rrf(batches, 60.0, query.limit);
    if items.is_empty() && !trimmed.is_empty() && warnings.is_empty() {
        warnings.push(PlatformDiagnostic::SourceError {
            platform: "news".to_string(),
            detail: format!("no matching stories found for '{trimmed}' in the queried feed(s)"),
        });
    }
    let response_query = if trimmed.is_empty() {
        topic
            .as_deref()
            .or(country.as_deref())
            .unwrap_or("top")
            .to_string()
    } else {
        trimmed.to_string()
    };
    Ok(SocialSearchResponse {
        query: response_query,
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Normalizes an optional ISO-2 country code (e.g., `"in"` -> `Some("IN")`).
#[must_use]
pub fn normalize_country_code(raw: Option<&str>) -> Option<String> {
    let code = raw?.trim().to_ascii_uppercase();
    if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
        Some(code)
    } else {
        None
    }
}

/// Normalizes an optional Google News topic name to uppercase section identifier.
#[must_use]
pub fn normalize_topic(raw: Option<&str>) -> Option<String> {
    let upper = raw?.trim().to_ascii_uppercase();
    match upper.as_str() {
        "WORLD" | "NATION" | "BUSINESS" | "TECHNOLOGY" | "ENTERTAINMENT" | "SPORTS" | "SCIENCE"
        | "HEALTH" | "FINANCE" => Some(upper),
        "TECH" => Some("TECHNOLOGY".to_string()),
        "ECONOMY" | "MACRO" | "FOREX" | "FX" => Some("FINANCE".to_string()),
        _ => None,
    }
}

/// Returns the default Google News `hl` language code for an ISO-2 country code.
///
/// Maps common non-English editions and defaults all other ISO-2 codes to `"en"`.
#[must_use]
pub fn country_language(cc: &str) -> &'static str {
    match cc.to_ascii_uppercase().as_str() {
        "DE" | "AT" | "CH" => "de",
        "FR" | "BE" => "fr",
        "ES" => "es",
        "MX" | "AR" | "CO" | "CL" | "PE" | "VE" | "EC" => "es-419",
        "IT" => "it",
        "BR" => "pt-BR",
        "PT" => "pt-PT",
        "JP" => "ja",
        "KR" => "ko",
        "CN" => "zh-CN",
        "TW" | "HK" => "zh-TW",
        "RU" => "ru",
        "NL" => "nl",
        "PL" => "pl",
        "TR" => "tr",
        "SA" | "AE" | "EG" | "QA" | "KW" => "ar",
        "IL" => "he",
        "SE" => "sv",
        "NO" => "no",
        "DK" => "da",
        "FI" => "fi",
        "GR" => "el",
        "CZ" => "cs",
        "RO" => "ro",
        "HU" => "hu",
        "UA" => "uk",
        "TH" => "th",
        "VN" => "vi",
        "ID" => "id",
        "MY" => "ms",
        _ => "en",
    }
}

/// Builds a zero-key Google News RSS URL for global, country, or topic news.
#[must_use]
pub fn build_google_news_url(q: &str, country: Option<&str>, topic: Option<&str>) -> String {
    let cc = normalize_country_code(country).unwrap_or_else(|| "US".to_string());
    let lang = country_language(&cc);
    let trimmed = q.trim();
    let is_headline = trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("top")
        || trimmed.eq_ignore_ascii_case("headlines");
    if is_headline {
        if let Some(tp) = normalize_topic(topic) {
            return format!(
                "https://news.google.com/rss/headlines/section/topic/{tp}?hl={lang}&gl={cc}&ceid={cc}:{lang}"
            );
        }
        return format!("https://news.google.com/rss?hl={lang}&gl={cc}&ceid={cc}:{lang}");
    }
    format!(
        "https://news.google.com/rss/search?q={}&hl={lang}&gl={cc}&ceid={cc}:{lang}",
        encode_param(trimmed)
    )
}

/// Detects the user's ISO-2 country code via zero-key `https://ipwho.is/`, falling
/// back to `LANG`/`LC_ALL`/`LC_MESSAGES` locale env vars and finally `"US"`.
pub async fn detect_country_code(fetcher: &dyn Fetcher) -> String {
    if let Ok(val) =
        fetch_json::<serde_json::Value>(fetcher, api_get("https://ipwho.is/"), "geoip").await
        && let Some(cc) = val
            .get("country_code")
            .and_then(serde_json::Value::as_str)
            .and_then(|s| normalize_country_code(Some(s)))
    {
        return cc;
    }
    detect_country_from_env().unwrap_or_else(|| "US".to_string())
}

fn detect_country_from_env() -> Option<String> {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let core = val.split('.').next().unwrap_or(&val);
            if let Some((_, region)) = core.split_once('_')
                && let Some(cc) = normalize_country_code(Some(region))
            {
                return Some(cc);
            }
        }
    }
    None
}

/// Public endpoint for the weekly Forex Factory economic calendar JSON feed.
pub const FOREX_FACTORY_CALENDAR_URL: &str =
    "https://nfs.faireconomy.media/ff_calendar_thisweek.json";

/// Structured economic calendar event returned by Forex Factory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForexFactoryEvent {
    /// Event title (e.g., `"CPI m/m"`, `"Non-Farm Employment Change"`).
    pub title: String,
    /// ISO currency code (e.g., `"USD"`, `"EUR"`, `"JPY"`).
    pub country: String,
    /// ISO-8601 timestamp with timezone offset.
    pub date: String,
    /// Impact severity (`"High"`, `"Medium"`, `"Low"`, `"Holiday"`).
    pub impact: String,
    /// Consensus forecast string if present.
    #[serde(default)]
    pub forecast: String,
    /// Prior release string if present.
    #[serde(default)]
    pub previous: String,
    /// Actual released figure if present.
    #[serde(default)]
    pub actual: Option<String>,
}

/// Parses raw Forex Factory JSON calendar output into typed events.
pub fn parse_forex_factory_events(raw_json: &str) -> SocialResult<Vec<ForexFactoryEvent>> {
    serde_json::from_str(raw_json).map_err(|e| SocialError::Parse {
        source_name: "forex_factory".to_string(),
        detail: e.to_string(),
    })
}

/// Fetches and filters weekly Forex Factory economic calendar events as [`NewsItem`] entries.
pub async fn fetch_forex_factory_calendar(
    fetcher: &dyn Fetcher,
    currency: Option<&str>,
    impact: Option<&str>,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let raw = fetch_text(
        fetcher,
        api_get(FOREX_FACTORY_CALENDAR_URL),
        "forex_factory",
    )
    .await?;
    let events = parse_forex_factory_events(&raw)?;
    Ok(filter_forex_factory_events(
        events, currency, impact, query, limit,
    ))
}

/// Filters parsed Forex Factory events by currency, impact, and keyword query.
#[must_use]
pub fn filter_forex_factory_events(
    events: Vec<ForexFactoryEvent>,
    currency: Option<&str>,
    impact: Option<&str>,
    query: &str,
    limit: usize,
) -> Vec<NewsItem> {
    let cur_filter = currency
        .map(|c| c.trim().to_ascii_uppercase())
        .filter(|c| !c.is_empty());
    let imp_filter = impact
        .map(|i| i.trim().to_ascii_lowercase())
        .filter(|i| !i.is_empty());
    let terms: Vec<String> = query
        .split_whitespace()
        .map(str::to_lowercase)
        .filter(|t| !t.is_empty())
        .collect();

    events
        .into_iter()
        .filter(|e| {
            cur_filter
                .as_deref()
                .is_none_or(|c| e.country.eq_ignore_ascii_case(c))
        })
        .filter(|e| {
            imp_filter
                .as_deref()
                .is_none_or(|i| e.impact.eq_ignore_ascii_case(i))
        })
        .filter(|e| {
            if terms.is_empty() {
                return true;
            }
            let hay = format!("{} {} {}", e.title, e.country, e.impact).to_lowercase();
            terms.iter().any(|t| hay.contains(t))
        })
        .take(limit)
        .map(|e| {
            let mut details = vec![format!("Impact: {}", e.impact)];
            if !e.forecast.is_empty() {
                details.push(format!("Forecast: {}", e.forecast));
            }
            if !e.previous.is_empty() {
                details.push(format!("Previous: {}", e.previous));
            }
            if let Some(ref actual) = e.actual
                && !actual.is_empty()
            {
                details.push(format!("Actual: {actual}"));
            }
            let url_anchor = format!(
                "{}-{}-{}",
                e.country.to_ascii_lowercase(),
                e.date,
                e.title
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect::<String>()
                    .to_ascii_lowercase()
            );
            NewsItem {
                title: format!("[{}] {}", e.country, e.title),
                url: format!("https://www.forexfactory.com/calendar#{url_anchor}"),
                source: format!("forex_factory:{}", e.country.to_ascii_uppercase()),
                author: Some("Forex Factory".to_string()),
                points: None,
                comments: None,
                snippet: details.join(" | "),
                published_at: Some(e.date),
                score: 0.0,
            }
        })
        .collect()
}

async fn fetch_google_news(
    fetcher: &dyn Fetcher,
    q: &str,
    country: Option<&str>,
    topic: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let url = build_google_news_url(q, country, topic);
    let xml = fetch_text(fetcher, api_get(url), "google_news").await?;
    let source_label = match normalize_country_code(country) {
        Some(cc) => format!("google_news:{cc}"),
        None => "google_news".to_string(),
    };
    Ok(
        crate::news_feeds::parse_feed_entries_rs(&xml, &source_label)?
            .into_iter()
            .take(limit)
            .map(|e| NewsItem {
                title: e.title,
                url: e.url,
                source: e.source,
                author: e.author,
                points: None,
                comments: None,
                snippet: e.summary,
                published_at: e.published,
                score: 0.0,
            })
            .collect(),
    )
}

#[derive(Deserialize)]
struct HnResponse {
    hits: Vec<HnHit>,
}

#[derive(Deserialize)]
struct HnHit {
    #[serde(rename = "objectID")]
    object_id: String,
    title: Option<String>,
    url: Option<String>,
    author: Option<String>,
    points: Option<i64>,
    num_comments: Option<i64>,
    created_at: Option<String>,
    story_text: Option<String>,
}

#[cfg(test)]
fn hn_search_url(q: &str, limit: usize) -> String {
    hn_search_url_with_cutoff(q, limit, None)
}

fn hn_search_url_with_cutoff(
    q: &str,
    limit: usize,
    cutoff: Option<(Option<i64>, Option<i64>)>,
) -> String {
    let mut url = format!(
        "https://hn.algolia.com/api/v1/search_by_date?query={}&tags=story&hitsPerPage={limit}",
        encode_param(q)
    );
    if let Some((from, to)) = cutoff {
        let mut filters = Vec::new();
        if let Some(f) = from {
            filters.push(format!("created_at_i>={f}"));
        }
        if let Some(t) = to {
            filters.push(format!("created_at_i<={t}"));
        }
        if !filters.is_empty() {
            url.push_str(&format!(
                "&numericFilters={}",
                encode_param(&filters.join(","))
            ));
        }
    }
    url
}

async fn fetch_hn_with_cutoff(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
    cutoff: Option<(Option<i64>, Option<i64>)>,
) -> SocialResult<Vec<NewsItem>> {
    let url = hn_search_url_with_cutoff(q, limit, cutoff);
    let data: HnResponse = fetch_json(fetcher, api_get(url), "hackernews").await?;
    Ok(data
        .hits
        .into_iter()
        .filter_map(|h| {
            let title = h.title?;
            let link = h
                .url
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| format!("https://news.ycombinator.com/item?id={}", h.object_id));
            let snippet =
                truncate_chars(&strip_html_tags(h.story_text.as_deref().unwrap_or("")), 240);
            Some(NewsItem {
                title,
                url: link,
                source: "hackernews".to_string(),
                author: h.author,
                points: h.points,
                comments: h.num_comments,
                snippet,
                published_at: h.created_at,
                score: 0.0,
            })
        })
        .collect())
}

#[derive(Deserialize)]
struct LobstersStory {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    short_id_url: Option<String>,
    score: Option<i64>,
    comment_count: Option<i64>,
    submitter_user: Option<String>,
    created_at: Option<String>,
    description: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

async fn fetch_lobsters(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let stories: Vec<LobstersStory> = fetch_json(
        fetcher,
        api_get("https://lobste.rs/newest.json"),
        "lobsters",
    )
    .await?;
    let needle = q.trim().to_lowercase();
    let terms: Vec<&str> = needle
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .collect();
    Ok(stories
        .into_iter()
        .filter(|s| {
            if terms.is_empty() {
                return true;
            }
            let title = s.title.as_deref().unwrap_or("");
            let hay = format!(
                "{} {} {}",
                title,
                s.description.as_deref().unwrap_or(""),
                s.tags.join(" ")
            )
            .to_lowercase();
            terms.iter().any(|t| hay.contains(t))
        })
        .take(limit)
        .map(|s| NewsItem {
            title: s.title.unwrap_or_default(),
            url: s
                .url
                .filter(|u| !u.is_empty())
                .or(s.short_id_url)
                .unwrap_or_default(),
            source: "lobsters".to_string(),
            author: s.submitter_user,
            points: s.score,
            comments: s.comment_count,
            snippet: truncate_chars(
                &strip_html_tags(s.description.as_deref().unwrap_or("")),
                240,
            ),
            published_at: s.created_at,
            score: 0.0,
        })
        .collect())
}

async fn fetch_product_hunt(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let xml = fetch_text(
        fetcher,
        api_get("https://www.producthunt.com/feed"),
        "producthunt",
    )
    .await?;
    Ok(filter_feed_entries(
        crate::news_feeds::parse_feed_entries_rs(&xml, "producthunt")?,
        q,
        limit,
    ))
}

#[derive(Deserialize)]
struct DevToArticle {
    title: String,
    url: String,
    description: Option<String>,
    positive_reactions_count: Option<i64>,
    comments_count: Option<i64>,
    published_at: Option<String>,
    user: Option<DevToUser>,
}

#[derive(Deserialize)]
struct DevToUser {
    username: Option<String>,
}

async fn fetch_devto_with_top(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
    top_days: Option<u16>,
) -> SocialResult<Vec<NewsItem>> {
    let tag = q
        .split_whitespace()
        .next()
        .unwrap_or(q)
        .to_ascii_lowercase();
    let mut url = format!(
        "https://dev.to/api/articles?tag={}&per_page={limit}",
        encode_param(&tag)
    );
    if let Some(days) = top_days {
        url.push_str(&format!("&top={days}"));
    }
    let articles: Vec<DevToArticle> = fetch_json(fetcher, api_get(url), "devto").await?;
    Ok(articles
        .into_iter()
        .map(|a| NewsItem {
            title: a.title,
            url: a.url,
            source: "devto".to_string(),
            author: a.user.and_then(|u| u.username),
            points: a.positive_reactions_count,
            comments: a.comments_count,
            snippet: truncate_chars(a.description.as_deref().unwrap_or(""), 240),
            published_at: a.published_at,
            score: 0.0,
        })
        .collect())
}

#[derive(Deserialize)]
struct HashnodeGql {
    data: Option<HashnodeData>,
}

#[derive(Deserialize)]
struct HashnodeData {
    #[serde(rename = "searchPostsOfPublication")]
    search: Option<HashnodeConn>,
    feed: Option<HashnodeConn>,
}

#[derive(Deserialize)]
struct HashnodeConn {
    edges: Vec<HashnodeEdge>,
}

#[derive(Deserialize)]
struct HashnodeEdge {
    node: HashnodePost,
}

#[derive(Deserialize)]
struct HashnodePost {
    title: String,
    url: String,
    brief: Option<String>,
    #[serde(rename = "reactionCount")]
    reaction_count: Option<i64>,
    #[serde(rename = "responseCount")]
    response_count: Option<i64>,
    #[serde(rename = "publishedAt")]
    published_at: Option<String>,
    author: Option<HashnodeAuthor>,
}

#[derive(Deserialize)]
struct HashnodeAuthor {
    username: Option<String>,
}

async fn fetch_hashnode_with_recency(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
    prefer_new: bool,
) -> SocialResult<Vec<NewsItem>> {
    let feed_type = if prefer_new { "NEW" } else { "RELEVANT" };
    let gql = json!({
        "query": format!("query($first:Int!){{ feed(first:$first, filter:{{type:{feed_type}}}){{ edges{{ node{{ title url brief reactionCount responseCount publishedAt author{{ username }} }} }} }} }}"),
        "variables": { "first": limit.min(20) }
    });
    let body = serde_json::to_vec(&gql).unwrap_or_default();
    let mut req = api_post_json("https://gql.hashnode.com", body);
    req.impersonate = ImpersonateProfile::Chrome;
    req.stealthy_headers = true;
    req.headers.push((
        "Accept".to_string(),
        "application/json, */*;q=0.8".to_string(),
    ));
    req.headers
        .push(("Origin".to_string(), "https://hashnode.com".to_string()));
    req.headers
        .push(("Referer".to_string(), "https://hashnode.com/".to_string()));
    let raw = fetch_text(fetcher, req, "hashnode").await?;
    let trimmed_raw = raw.trim_start();
    if trimmed_raw.is_empty() || trimmed_raw.starts_with('<') {
        let lower = trimmed_raw.to_ascii_lowercase();
        let detail = if lower.contains("cf-chl")
            || lower.contains("just a moment")
            || lower.contains("attention required")
        {
            "hashnode returned empty or HTML Cloudflare challenge response instead of JSON"
        } else if lower.contains("<!doctype html") || lower.contains("data-dpl-id=") {
            "hashnode returned empty or HTML web-app response (gql.hashnode.com served HTML instead of GraphQL JSON)"
        } else {
            "hashnode returned empty or HTML response instead of JSON"
        };
        return Err(SocialError::Parse {
            source_name: "hashnode".to_string(),
            detail: detail.to_string(),
        });
    }
    let resp: HashnodeGql = serde_json::from_str(trimmed_raw).map_err(|e| SocialError::Parse {
        source_name: "hashnode".to_string(),
        detail: e.to_string(),
    })?;
    let edges = resp
        .data
        .and_then(|d| d.search.or(d.feed))
        .map(|c| c.edges)
        .unwrap_or_default();
    let needle = q.to_lowercase();
    Ok(edges
        .into_iter()
        .map(|e| e.node)
        .filter(|p| {
            p.title.to_lowercase().contains(&needle)
                || p.brief
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&needle)
        })
        .take(limit)
        .map(|p| NewsItem {
            title: p.title,
            url: p.url,
            source: "hashnode".to_string(),
            author: p.author.and_then(|a| a.username),
            points: p.reaction_count,
            comments: p.response_count,
            snippet: truncate_chars(p.brief.as_deref().unwrap_or(""), 240),
            published_at: p.published_at,
            score: 0.0,
        })
        .collect())
}

async fn fetch_rss_feed(
    fetcher: &dyn Fetcher,
    feed_url: &str,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let xml = fetch_text(fetcher, api_get(feed_url), "rss").await?;
    Ok(filter_feed_entries(
        crate::news_feeds::parse_feed_entries_rs(&xml, feed_url)?,
        q,
        limit,
    ))
}

fn filter_feed_entries(
    entries: Vec<crate::util::FeedEntry>,
    q: &str,
    limit: usize,
) -> Vec<NewsItem> {
    let terms: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    let matched: Vec<NewsItem> = entries
        .into_iter()
        .filter(|e| {
            let hay = format!("{} {}", e.title, e.summary).to_lowercase();
            terms.is_empty() || terms.iter().any(|t| hay.contains(t))
        })
        .take(limit)
        .map(|e| NewsItem {
            title: e.title,
            url: e.url,
            source: e.source,
            author: e.author,
            points: None,
            comments: None,
            snippet: e.summary,
            published_at: e.published,
            score: 0.0,
        })
        .collect();
    matched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn news_fuses_and_dedups_across_sources() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"1","title":"Rust 2026","url":"https://rust-lang.org/news/?utm_source=hn","author":"alice","points":200,"num_comments":40}]}"#,
                )
                .with_json(
                    "lobste.rs",
                    r#"[{"title":"Rust 2026","url":"https://rust-lang.org/news","short_id_url":"https://lobste.rs/s/abc","score":55,"comment_count":12,"submitter_user":"bob"}]"#,
                )
                .with_xml(
                    "producthunt.com",
                    r#"<rss><channel><item><title>Rust Tool</title><link>https://ph.example/rust</link><description>Fast CLI</description></item></channel></rss>"#,
                )
                .with_json(
                    "dev.to",
                    r#"[{"title":"Rust Tips","url":"https://dev.to/rust-tips","description":"Tips","positive_reactions_count":10,"comments_count":2,"user":{"username":"carol"}}]"#,
                )
                .with_json(
                    "gql.hashnode.com",
                    r#"{"data":{"feed":{"edges":[{"node":{"title":"Rust Async","url":"https://hn.dev/rust","brief":"Async guide","reactionCount":5,"responseCount":1,"author":{"username":"dave"}}}]}}}"#,
                ),
        );

        let mut query = NewsQuery::new("rust");
        query
            .feed_urls
            .push("https://example.com/feed.xml".to_string());
        let mock_with_rss = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[{"objectID":"1","title":"Rust 2026","url":"https://rust-lang.org/news/?utm_source=hn","author":"alice","points":200,"num_comments":40}]}"#,
                )
                .with_json(
                    "lobste.rs",
                    r#"[{"title":"Rust 2026","url":"https://rust-lang.org/news","short_id_url":"https://lobste.rs/s/abc","score":55,"comment_count":12,"submitter_user":"bob"}]"#,
                )
                .with_xml("example.com/feed.xml", r#"<feed><entry><title>Rust Atom</title><link href="https://example.com/post"/><summary>Atom rust</summary></entry></feed>"#)
                .with_status("producthunt.com", 503, "text/plain", "down")
                .with_json("dev.to", "[]")
                .with_json("gql.hashnode.com", r#"{"data":{"feed":{"edges":[]}}}"#),
        );
        let _ = mock;

        let res = search_news(mock_with_rss.clone(), query)
            .await
            .expect("news");
        mock_with_rss.assert_no_fallbacks();
        // ProductHunt failed with 503 -> graceful partial result + warning
        assert_eq!(res.warnings.len(), 1);
        // Rust 2026 appeared in both HN & Lobsters -> deduplicated and ranked #1
        assert_eq!(res.items[0].title, "Rust 2026");
        assert!(res.items.iter().any(|i| i.title == "Rust Atom"));
    }

    #[test]
    fn hn_search_url_uses_search_by_date() {
        let url = hn_search_url("rust async", 15);
        assert!(url.starts_with("https://hn.algolia.com/api/v1/search_by_date?"));
        assert!(url.contains("query=rust%20async"));
        assert!(url.contains("tags=story"));
        assert!(url.contains("hitsPerPage=15"));
    }

    #[test]
    fn parse_recency_cutoff_handles_presets_and_date_ranges() {
        let now = 1_767_225_600_i64; // 2026-01-01T00:00:00Z
        assert_eq!(
            parse_recency_cutoff_at("latest", now),
            Some((Some(now - 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("1d", now),
            Some((Some(now - 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("3d", now),
            Some((Some(now - 3 * 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("7d", now),
            Some((Some(now - 7 * 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("1w", now),
            Some((Some(now - 7 * 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("30d", now),
            Some((Some(now - 30 * 86_400), None))
        );
        assert_eq!(
            parse_recency_cutoff_at("1m", now),
            Some((Some(now - 30 * 86_400), None))
        );
        assert_eq!(parse_recency_cutoff_at("bogus", now), None);

        let range = parse_recency_cutoff_at("2026-01-01..2026-01-02", now).expect("date range");
        assert_eq!(range.0, Some(1_767_225_600));
        assert_eq!(range.1, Some(1_767_225_600 + 2 * 86_400 - 1));

        let hn_url = hn_search_url_with_cutoff("rust", 10, Some(range));
        assert!(hn_url.contains("numericFilters="));
        assert!(hn_url.contains("1767225600"));

        assert_eq!(
            google_news_recency_clause(Some("7d"), Some((Some(now - 7 * 86_400), None))).as_deref(),
            Some("when:7d")
        );
        assert_eq!(
            google_news_recency_clause(Some("2026-01-01..2026-01-02"), Some(range)).as_deref(),
            Some("after:2026-01-01 before:2026-01-02")
        );
        assert_eq!(devto_top_days(Some("1d")), Some(1));
        assert_eq!(devto_top_days(Some("1w")), Some(7));
        assert_eq!(devto_top_days(Some("30d")), Some(30));
        assert_eq!(devto_top_days(Some("2026-01-01..2026-01-02")), None);
    }

    #[tokio::test]
    async fn search_news_with_recency_filters_old_items_and_pushes_hashnode_new() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "hn.algolia.com",
                    r#"{"hits":[
                        {"objectID":"1","title":"Fresh Rust","url":"https://example.org/fresh","created_at":"2026-01-02T10:00:00Z"},
                        {"objectID":"2","title":"Old Rust","url":"https://example.org/old","created_at":"2025-12-01T10:00:00Z"}
                    ]}"#,
                )
                .with_json(
                    "gql.hashnode.com",
                    r#"{"data":{"feed":{"edges":[{"node":{"title":"Rust New","url":"https://example.org/hn","publishedAt":"2026-01-02T12:00:00Z"}}]}}}"#,
                ),
        );
        let mut q = NewsQuery::new("rust");
        q.sources = vec![NewsSource::HackerNews, NewsSource::Hashnode];
        let res = search_news_with_recency(mock, q, Some("2026-01-01..2026-01-03"))
            .await
            .expect("recency search");
        assert!(res.items.iter().any(|i| i.title == "Fresh Rust"));
        assert!(!res.items.iter().any(|i| i.title == "Old Rust"));
        assert!(res.items.iter().any(|i| i.title == "Rust New"));
    }

    #[tokio::test]
    async fn news_query_date_filter_fields_serde_compat_and_filtering() {
        // Legacy JSON without window/days/since/until still deserializes cleanly.
        let legacy: NewsQuery = serde_json::from_str(r#"{"query":"rust"}"#).expect("legacy json");
        assert!(legacy.window.is_none());
        assert!(legacy.days.is_none());
        assert!(legacy.since.is_none());
        assert!(legacy.until.is_none());
        assert_eq!(legacy.effective_recency_spec(), None);

        let mut q = NewsQuery::new("rust");
        q.window = Some("7d".to_string());
        assert_eq!(q.effective_recency_spec().as_deref(), Some("7d"));
        q.days = Some(14);
        assert_eq!(q.effective_recency_spec().as_deref(), Some("14d"));
        q.since = Some("2026-01-01".to_string());
        q.until = Some("2026-01-03".to_string());
        assert_eq!(
            q.effective_recency_spec().as_deref(),
            Some("2026-01-01..2026-01-03")
        );

        let now = 1_767_400_000i64;
        assert!(parse_recency_cutoff_at("14d", now).is_some());

        let mock = Arc::new(MockFetcher::new().with_json(
            "hn.algolia.com",
            r#"{"hits":[
                {"objectID":"1","title":"In Range","url":"https://example.org/in","created_at":"2026-01-02T10:00:00Z"},
                {"objectID":"2","title":"Too Old","url":"https://example.org/old","created_at":"2025-12-01T10:00:00Z"}
            ]}"#,
        ));
        q.sources = vec![NewsSource::HackerNews];
        let res = search_news(mock, q)
            .await
            .expect("search_news with since/until");
        assert!(res.items.iter().any(|i| i.title == "In Range"));
        assert!(!res.items.iter().any(|i| i.title == "Too Old"));
    }

    #[tokio::test]
    async fn empty_query_rejected() {
        let mock = Arc::new(MockFetcher::new());
        let err = search_news(mock, NewsQuery::new("   ")).await.unwrap_err();
        assert!(matches!(err, SocialError::EmptyQuery));
    }

    #[tokio::test]
    async fn google_news_supports_country_topic_and_detect_country() {
        let rss = r#"<rss><channel><item>
            <title>India Tech Launch</title>
            <link>https://news.google.com/rss/articles/abc</link>
            <description>Local tech headline</description>
            <pubDate>Thu, 19 Dec 2026 10:00:00 GMT</pubDate>
        </item></channel></rss>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_xml(
                    "news.google.com/rss/headlines/section/topic/TECHNOLOGY",
                    rss,
                )
                .with_json("ipwho.is", r#"{"country_code":"IN"}"#),
        );

        let cc = detect_country_code(&*mock).await;
        assert_eq!(cc, "IN");

        let mut q = NewsQuery::new("");
        q.country = Some(cc);
        q.topic = Some("technology".to_string());
        let res = search_news(mock.clone(), q).await.expect("google news");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].source, "google_news:IN");
        assert_eq!(country_language("JP"), "ja");
        assert_eq!(country_language("BR"), "pt-BR");
        assert_eq!(country_language("ZZ"), "en");
    }

    #[tokio::test]
    async fn forex_factory_filters_by_currency_impact_and_finance_topic() {
        let sample = r#"[
            {"title":"CPI m/m","country":"USD","date":"2026-12-15T08:30:00-05:00","impact":"High","forecast":"0.3%","previous":"0.2%"},
            {"title":"Retail Sales m/m","country":"USD","date":"2026-12-16T08:30:00-05:00","impact":"Medium","forecast":"0.4%","previous":"0.1%"},
            {"title":"Tankan Manufacturing Index","country":"JPY","date":"2026-12-13T18:50:00-05:00","impact":"Low","forecast":"26","previous":"24"}
        ]"#;
        let mock = Arc::new(MockFetcher::new().with_json("nfs.faireconomy.media", sample));

        let mut q = NewsQuery::new("top");
        q.topic = Some("finance".to_string());
        q.currency = Some("usd".to_string());
        q.impact = Some("high".to_string());

        let res = search_news(mock.clone(), q).await.expect("forex factory");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].title, "[USD] CPI m/m");
        assert_eq!(res.items[0].source, "forex_factory:USD");
        assert!(res.items[0].snippet.contains("Impact: High"));
        assert!(res.items[0].snippet.contains("Forecast: 0.3%"));
    }

    #[tokio::test]
    async fn lobsters_handles_null_url_title_and_short_id_url() {
        let payload = r#"[
            {"title":null,"url":null,"short_id_url":null,"description":"rust async note","score":3,"comment_count":1},
            {"title":"Rust Fallback","url":null,"short_id_url":"https://lobste.rs/s/xyz","score":10,"comment_count":2}
        ]"#;
        let mock = Arc::new(MockFetcher::new().with_json("lobste.rs/newest.json", payload));
        let items = fetch_lobsters(mock.as_ref(), "rust", 10)
            .await
            .expect("lobsters null fields");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "");
        assert_eq!(items[0].url, "");
        assert_eq!(items[1].title, "Rust Fallback");
        assert_eq!(items[1].url, "https://lobste.rs/s/xyz");
    }

    #[tokio::test]
    async fn hashnode_guards_empty_or_html_and_lobsters_matches_tags() {
        let html_mock = Arc::new(MockFetcher::new().with_html(
            "gql.hashnode.com",
            "<html><body>Just a moment...</body></html>",
        ));
        let mut hq = NewsQuery::new("rust");
        hq.sources = vec![NewsSource::Hashnode];
        let hres = search_news(html_mock, hq).await.expect("graceful warning");
        assert!(hres.items.is_empty());
        assert!(hres.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "hashnode" && detail.contains("empty or HTML")
        )));

        let lob_mock = Arc::new(MockFetcher::new().with_json(
            "lobste.rs/newest.json",
            r#"[{"title":"Borrow Checker Notes","url":"https://example.org/bc","description":"memory safety","tags":["Rust","compilers"]}]"#,
        ));
        let items = fetch_lobsters(lob_mock.as_ref(), "rust", 10)
            .await
            .expect("lobsters tag match");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Borrow Checker Notes");
    }

    #[tokio::test]
    async fn hashnode_classifies_nextjs_html_response() {
        let mock = Arc::new(MockFetcher::new().with_html(
            "gql.hashnode.com",
            r#"<!DOCTYPE html><html data-dpl-id="dpl_test" lang="en"><body>Hashnode</body></html>"#,
        ));
        let mut q = NewsQuery::new("rust");
        q.sources = vec![NewsSource::Hashnode];
        let res = search_news(mock, q).await.expect("graceful warning");
        assert!(res.items.is_empty());
        assert!(res.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "hashnode"
                    && detail.contains("empty or HTML")
                    && detail.contains("gql.hashnode.com")
        )));
    }

    #[tokio::test]
    async fn news_allows_empty_query_with_feed_urls_and_validates_topic_and_feeds() {
        let mock = Arc::new(MockFetcher::new().with_html(
            "example.com/feed.xml",
            r#"<?xml version="1.0"?><rss version="2.0"><channel><item><title>Feed Story</title><link>https://example.com/1</link><description>hello</description></item></channel></rss>"#,
        ));
        let mut q = NewsQuery::new("");
        q.feed_urls = vec!["https://example.com/feed.xml".to_string()];
        let res = search_news(mock.clone(), q)
            .await
            .expect("empty query with feed_urls succeeds");
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].title, "Feed Story");

        let mut bad_topic = NewsQuery::new("");
        bad_topic.topic = Some("not-a-topic".to_string());
        let err = search_news(mock.clone(), bad_topic)
            .await
            .expect_err("invalid topic rejected");
        assert!(matches!(err, SocialError::InvalidInput(_)));

        let mut bad_feed = NewsQuery::new("");
        bad_feed.feed_urls = vec!["http://127.0.0.1/feed.xml".to_string()];
        let err = search_news(mock.clone(), bad_feed)
            .await
            .expect_err("non-public feed URL rejected");
        assert!(matches!(err, SocialError::InvalidInput(_)));

        let mut bad_scheme = NewsQuery::new("");
        bad_scheme.feed_urls = vec!["file:///etc/passwd".to_string()];
        let err = search_news(mock, bad_scheme)
            .await
            .expect_err("non-http feed URL rejected");
        assert!(matches!(err, SocialError::InvalidInput(_)));
    }
}

/// Zero-key world news intelligence (merged from `bs-news::intel`).
///
/// Synthesizes four complementary patterns using Beast Search's SSRF-safe
/// [`bs_core::traits::Fetcher`]:
/// - **Country-risk & chokepoint feeds**: static registry of strategic maritime
///   chokepoints and keyword-based risk classification.
/// - **Real-time aggregator source registry**: curated zero-key RSS, Atom, and
///   JSON sources grouped by domain category.
/// - **Trend-radar topic scoring**: cross-source topic extraction and ranking.
/// - **GDELT Doc 2.0 JSON API**: zero-key global event/article search.
pub mod intel {

    use std::collections::{BTreeMap, HashSet};
    use std::sync::Arc;

    use bs_core::traits::{FetchRequest, Fetcher};
    use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
    use serde::{Deserialize, Serialize};
    use thiserror::Error;
    use url::Url;

    /// GDELT Doc 2.0 zero-key JSON endpoint.
    pub const GDELT_DOC_API_URL: &str = "https://api.gdeltproject.org/api/v2/doc/doc";

    /// Default maximum items returned in an [`IntelReport`].
    pub const DEFAULT_MAX_ITEMS: usize = 25;

    /// Hard upper bound for requested GDELT records per query.
    const MAX_GDELT_RECORDS: usize = 100;

    /// Maximum response bytes accepted from an upstream news feed.
    const MAX_FEED_BYTES: usize = 2 * 1024 * 1024;

    /// Upstream fetch timeout in milliseconds.
    const FEED_TIMEOUT_MS: u64 = 15_000;

    /// Percent-encoding set for query values.
    const QUERY_ENCODE_SET: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'%')
        .add(b'&')
        .add(b'+')
        .add(b'=')
        .add(b'?');

    /// Result alias for news intelligence operations.
    pub type IntelResult<T> = Result<T, IntelError>;

    /// Errors produced by the news intelligence module.
    #[derive(Debug, Error)]
    pub enum IntelError {
        /// Upstream HTTP fetch failed.
        #[error("fetch failed for {source_id}: {message}")]
        Fetch { source_id: String, message: String },
        /// Response payload could not be parsed.
        #[error("parse error for {source_id}: {message}")]
        Parse { source_id: String, message: String },
        /// Query was empty or invalid.
        #[error("invalid query: {0}")]
        InvalidQuery(String),
    }

    /// High-level category for aggregator sources and news items.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum IntelCategory {
        /// Global affairs and geopolitics.
        World,
        /// Technology, AI, and infrastructure.
        Tech,
        /// Macro, markets, and commodities.
        Finance,
        /// Energy grids, oil, gas, and renewables.
        Energy,
        /// Cybersecurity, advisories, and defense.
        Security,
        /// Science, climate, and public health.
        Science,
    }

    /// Wire format of a registered upstream feed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum FeedFormat {
        /// JSON API response (e.g. GDELT).
        Json,
        /// RSS 2.0 XML feed.
        Rss,
        /// Atom 1.0 XML feed.
        Atom,
    }

    /// Classified risk level for an intelligence item.
    #[derive(
        Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize,
    )]
    #[serde(rename_all = "lowercase")]
    pub enum RiskLevel {
        /// Routine reporting with no elevated risk keywords.
        #[default]
        Low,
        /// Notable operational, market, or policy friction.
        Moderate,
        /// Active disruption, outage, or diplomatic escalation.
        Elevated,
        /// Armed conflict, severe sanctions, or major infrastructure shock.
        High,
        /// Acute systemic or catastrophic threat signal.
        Critical,
    }

    /// Metadata for a curated zero-key real-time news source.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub struct IntelSourceEntry {
        /// Stable short identifier (e.g. `"gdelt"`, `"bbc-world"`).
        pub id: &'static str,
        /// Human-readable publisher or feed name.
        pub name: &'static str,
        /// Domain category.
        pub category: IntelCategory,
        /// Zero-key endpoint URL.
        pub url: &'static str,
        /// Payload format.
        pub format: FeedFormat,
        /// Suggested polling cadence in seconds.
        pub refresh_secs: u64,
    }

    /// Metadata for a monitored strategic maritime or trade chokepoint.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub struct ChokepointInfo {
        /// Stable short identifier.
        pub id: &'static str,
        /// Display name.
        pub name: &'static str,
        /// Geographic region.
        pub region: &'static str,
        /// Baseline structural risk.
        pub baseline: RiskLevel,
        /// Lowercase match keywords used for lightweight tagging.
        pub keywords: &'static [&'static str],
    }

    /// Curated zero-key source registry.
    pub const INTEL_SOURCE_REGISTRY: &[IntelSourceEntry] = &[
        IntelSourceEntry {
            id: "gdelt",
            name: "GDELT Doc 2.0",
            category: IntelCategory::World,
            url: GDELT_DOC_API_URL,
            format: FeedFormat::Json,
            refresh_secs: 900,
        },
        IntelSourceEntry {
            id: "bbc-world",
            name: "BBC World",
            category: IntelCategory::World,
            url: "https://feeds.bbci.co.uk/news/world/rss.xml",
            format: FeedFormat::Rss,
            refresh_secs: 600,
        },
        IntelSourceEntry {
            id: "aljazeera",
            name: "Al Jazeera",
            category: IntelCategory::World,
            url: "https://www.aljazeera.com/xml/rss/all.xml",
            format: FeedFormat::Rss,
            refresh_secs: 600,
        },
        IntelSourceEntry {
            id: "hn-front",
            name: "Hacker News Front",
            category: IntelCategory::Tech,
            url: "https://hnrss.org/frontpage",
            format: FeedFormat::Rss,
            refresh_secs: 300,
        },
        IntelSourceEntry {
            id: "bbc-tech",
            name: "BBC Technology",
            category: IntelCategory::Tech,
            url: "https://feeds.bbci.co.uk/news/technology/rss.xml",
            format: FeedFormat::Rss,
            refresh_secs: 600,
        },
        IntelSourceEntry {
            id: "cisa-alerts",
            name: "CISA Advisories",
            category: IntelCategory::Security,
            url: "https://www.cisa.gov/cybersecurity-advisories/all.xml",
            format: FeedFormat::Rss,
            refresh_secs: 900,
        },
        IntelSourceEntry {
            id: "oilprice",
            name: "OilPrice Energy",
            category: IntelCategory::Energy,
            url: "https://oilprice.com/rss/main",
            format: FeedFormat::Rss,
            refresh_secs: 900,
        },
        IntelSourceEntry {
            id: "fed-press",
            name: "Federal Reserve Press",
            category: IntelCategory::Finance,
            url: "https://www.federalreserve.gov/feeds/press_all.xml",
            format: FeedFormat::Rss,
            refresh_secs: 1800,
        },
    ];

    /// Strategic global chokepoints for lightweight country-risk and trade tagging.
    pub const CHOKEPOINT_REGISTRY: &[ChokepointInfo] = &[
        ChokepointInfo {
            id: "hormuz",
            name: "Strait of Hormuz",
            region: "Persian Gulf",
            baseline: RiskLevel::High,
            keywords: &["hormuz", "persian gulf", "strait of hormuz"],
        },
        ChokepointInfo {
            id: "bab-el-mandeb",
            name: "Bab el-Mandeb",
            region: "Red Sea / Horn of Africa",
            baseline: RiskLevel::High,
            keywords: &["bab el-mandeb", "bab-el-mandeb", "houthi", "red sea"],
        },
        ChokepointInfo {
            id: "suez",
            name: "Suez Canal",
            region: "Egypt / Mediterranean",
            baseline: RiskLevel::Elevated,
            keywords: &["suez", "suez canal"],
        },
        ChokepointInfo {
            id: "malacca",
            name: "Strait of Malacca",
            region: "Southeast Asia",
            baseline: RiskLevel::Moderate,
            keywords: &["malacca", "strait of malacca"],
        },
        ChokepointInfo {
            id: "panama",
            name: "Panama Canal",
            region: "Central America",
            baseline: RiskLevel::Moderate,
            keywords: &["panama canal"],
        },
        ChokepointInfo {
            id: "taiwan-strait",
            name: "Taiwan Strait",
            region: "East Asia",
            baseline: RiskLevel::High,
            keywords: &["taiwan strait", "taiwan"],
        },
        ChokepointInfo {
            id: "bosphorus",
            name: "Bosphorus Strait",
            region: "Black Sea / Turkey",
            baseline: RiskLevel::Elevated,
            keywords: &["bosphorus", "bosporus", "black sea grain"],
        },
    ];

    /// Compact normalized intelligence item.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct IntelItem {
        /// Headline or article title.
        pub title: String,
        /// Canonical article URL.
        pub url: String,
        /// Source registry ID (e.g. `"gdelt"`, `"bbc-world"`).
        pub source: String,
        /// Publication timestamp string when provided upstream.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub published_at: Option<String>,
        /// ISO-like domain or publisher hostname when available.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub domain: Option<String>,
        /// Country name or code when provided by the feed (e.g. GDELT `sourcecountry`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub country: Option<String>,
        /// Two-letter or upstream language tag when provided.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub language: Option<String>,
        /// Brief snippet/summary trimmed for minimal token burn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub summary: Option<String>,
        /// Detected strategic chokepoint IDs.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub chokepoints: Vec<String>,
        /// Lightweight keyword-derived risk level.
        #[serde(default, skip_serializing_if = "is_low_risk")]
        pub risk: RiskLevel,
    }

    fn is_low_risk(level: &RiskLevel) -> bool {
        *level == RiskLevel::Low
    }

    /// Aggregated trend-radar topic ranked across fetched items.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct TrendTopic {
        /// Normalized topic token or keyword.
        pub topic: String,
        /// Number of distinct items mentioning this topic.
        pub mentions: usize,
        /// Number of distinct sources covering this topic.
        pub source_count: usize,
        /// Weighted score (`mentions + source_count * 2 + risk_bonus`).
        pub score: usize,
        /// Highest risk level observed among matching items.
        #[serde(default, skip_serializing_if = "is_low_risk")]
        pub max_risk: RiskLevel,
    }

    /// Non-fatal per-source diagnostic included in an [`IntelReport`].
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct IntelDiagnostic {
        /// Source registry ID.
        pub source: String,
        /// Compact error or status reason.
        pub error: String,
    }

    /// Query parameters for [`fetch_intel_brief`].
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct IntelQuery {
        /// Search query passed to GDELT and used to filter RSS/Atom feeds.
        pub query: String,
        /// Optional category filter for RSS/Atom sources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub category: Option<IntelCategory>,
        /// Optional GDELT timespan expression (e.g. `"24h"`, `"7d"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub timespan: Option<String>,
        /// Maximum items to include after deduplication.
        pub limit: usize,
        /// Include GDELT Doc 2.0 JSON query when true.
        pub include_gdelt: bool,
        /// Maximum number of RSS/Atom registry feeds to poll alongside GDELT.
        pub max_feeds: usize,
    }

    impl IntelQuery {
        /// Constructs a compact default query.
        #[must_use]
        pub fn new(query: impl Into<String>) -> Self {
            Self {
                query: query.into(),
                category: None,
                timespan: Some("24h".to_string()),
                limit: DEFAULT_MAX_ITEMS,
                include_gdelt: true,
                max_feeds: 3,
            }
        }
    }

    /// Compact structured output returned by [`fetch_intel_brief`].
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct IntelReport {
        /// Original trimmed query string.
        pub query: String,
        /// Number of deduplicated items returned.
        pub count: usize,
        /// Deduplicated, risk-tagged intelligence items.
        pub items: Vec<IntelItem>,
        /// Top ranked cross-source trend topics.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub trends: Vec<TrendTopic>,
        /// Non-fatal errors from individual sources.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub diagnostics: Vec<IntelDiagnostic>,
    }

    /// Returns all registered zero-key news intelligence sources.
    #[must_use]
    pub const fn list_sources() -> &'static [IntelSourceEntry] {
        INTEL_SOURCE_REGISTRY
    }

    /// Returns registered sources matching the requested [`IntelCategory`].
    #[must_use]
    pub fn sources_by_category(category: IntelCategory) -> Vec<&'static IntelSourceEntry> {
        INTEL_SOURCE_REGISTRY
            .iter()
            .filter(|entry| entry.category == category)
            .collect()
    }

    /// Builds a GDELT Doc 2.0 zero-key JSON API URL.
    #[must_use]
    pub fn build_gdelt_doc_url(query: &str, max_records: usize, timespan: Option<&str>) -> String {
        let encoded_q = utf8_percent_encode(query.trim(), QUERY_ENCODE_SET);
        let capped = max_records.clamp(1, MAX_GDELT_RECORDS);
        let mut url = format!(
            "{GDELT_DOC_API_URL}?query={encoded_q}&mode=artlist&format=json&maxrecords={capped}"
        );
        if let Some(ts) = timespan.map(str::trim).filter(|s| !s.is_empty()) {
            let encoded_ts = utf8_percent_encode(ts, QUERY_ENCODE_SET);
            url.push_str("&timespan=");
            url.push_str(&encoded_ts.to_string());
        }
        url
    }

    /// Parses a GDELT Doc 2.0 `artlist` JSON payload into normalized [`IntelItem`]s.
    pub fn parse_gdelt_doc_json(body: &str) -> IntelResult<Vec<IntelItem>> {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let value: serde_json::Value =
            serde_json::from_str(trimmed).map_err(|err| IntelError::Parse {
                source_id: "gdelt".to_string(),
                message: err.to_string(),
            })?;
        let Some(articles) = value.get("articles").and_then(serde_json::Value::as_array) else {
            return Ok(Vec::new());
        };

        let mut items = Vec::with_capacity(articles.len());
        for art in articles {
            let Some(title) = art
                .get("title")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let Some(url) = art
                .get("url")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let domain = clean_opt_str(art.get("domain").and_then(serde_json::Value::as_str));
            let country =
                clean_opt_str(art.get("sourcecountry").and_then(serde_json::Value::as_str));
            let language = clean_opt_str(art.get("language").and_then(serde_json::Value::as_str));
            let published_at =
                clean_opt_str(art.get("seendate").and_then(serde_json::Value::as_str));

            let mut item = IntelItem {
                title: title.to_string(),
                url: url.to_string(),
                source: "gdelt".to_string(),
                published_at,
                domain,
                country,
                language,
                summary: None,
                chokepoints: Vec::new(),
                risk: RiskLevel::Low,
            };
            enrich_item(&mut item);
            items.push(item);
        }
        Ok(items)
    }

    /// Parses an RSS 2.0, Atom 1.0, or JSON Feed document into normalized [`IntelItem`]s using `feed-rs`.
    #[must_use]
    pub fn parse_feed_xml(xml: &str, source_id: &str) -> Vec<IntelItem> {
        crate::news_feeds::parse_feed_entries_rs(xml, source_id)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| !e.title.is_empty() && !e.url.is_empty())
            .map(|e| {
                let domain = host_from_url(&e.url);
                let mut item = IntelItem {
                    title: e.title,
                    url: e.url,
                    source: source_id.to_string(),
                    published_at: e.published,
                    domain,
                    country: None,
                    language: None,
                    summary: (!e.summary.is_empty()).then(|| truncate_chars(&e.summary, 220)),
                    chokepoints: Vec::new(),
                    risk: RiskLevel::Low,
                };
                enrich_item(&mut item);
                item
            })
            .collect()
    }

    /// Detects strategic chokepoint IDs referenced in text.
    #[must_use]
    pub fn detect_chokepoints(text: &str) -> Vec<String> {
        let lower = text.to_ascii_lowercase();
        CHOKEPOINT_REGISTRY
            .iter()
            .filter(|cp| cp.keywords.iter().any(|kw| lower.contains(kw)))
            .map(|cp| cp.id.to_string())
            .collect()
    }

    /// Classifies risk level from headline/summary keywords.
    #[must_use]
    pub fn classify_risk(text: &str) -> RiskLevel {
        let lower = text.to_ascii_lowercase();
        const CRITICAL: &[&str] = &[
            "nuclear strike",
            "blockade",
            "war declared",
            "catastrophic",
            "zero-day worm",
        ];
        const HIGH: &[&str] = &[
            "missile",
            "airstrike",
            "sanctions",
            "ransomware",
            "explosion",
            "martial law",
            "embargo",
            "seized",
            "attack",
        ];
        const ELEVATED: &[&str] = &[
            "outage",
            "disruption",
            "breach",
            "vulnerability",
            "closure",
            "strike",
            "escalation",
            "tariff",
        ];
        const MODERATE: &[&str] = &[
            "delay",
            "warning",
            "advisory",
            "volatility",
            "probe",
            "shortage",
            "surge",
        ];

        if CRITICAL.iter().any(|kw| lower.contains(kw)) {
            RiskLevel::Critical
        } else if HIGH.iter().any(|kw| lower.contains(kw)) {
            RiskLevel::High
        } else if ELEVATED.iter().any(|kw| lower.contains(kw)) {
            RiskLevel::Elevated
        } else if MODERATE.iter().any(|kw| lower.contains(kw)) {
            RiskLevel::Moderate
        } else {
            RiskLevel::Low
        }
    }

    fn enrich_item(item: &mut IntelItem) {
        let combined = match &item.summary {
            Some(summary) => format!("{} {}", item.title, summary),
            None => item.title.clone(),
        };
        item.chokepoints = detect_chokepoints(&combined);
        item.risk = classify_risk(&combined);
    }

    /// Normalizes a URL for deduplication (lowercases scheme/host, strips tracking params and trailing slash).
    #[must_use]
    pub fn normalize_url_key(raw: &str) -> String {
        let trimmed = raw.trim();
        let Ok(mut parsed) = Url::parse(trimmed) else {
            return trimmed.to_ascii_lowercase();
        };
        parsed.set_fragment(None);
        let kept_query: Vec<(String, String)> = parsed
            .query_pairs()
            .filter(|(k, _)| {
                let lk = k.to_ascii_lowercase();
                !(lk.starts_with("utm_") || lk == "fbclid" || lk == "gclid" || lk == "ref")
            })
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        if kept_query.is_empty() {
            parsed.set_query(None);
        } else {
            let mut ser = parsed.query_pairs_mut();
            ser.clear();
            for (k, v) in kept_query {
                ser.append_pair(&k, &v);
            }
        }
        let mut s = parsed.to_string();
        if s.ends_with('/') {
            s.pop();
        }
        s.to_ascii_lowercase()
    }

    /// Normalizes a title into an alphanumeric fingerprint for near-exact deduplication.
    #[must_use]
    pub fn normalize_title_key(title: &str) -> String {
        let mut out = String::with_capacity(title.len());
        let mut prev_space = true;
        for ch in title.chars() {
            if ch.is_alphanumeric() {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
                prev_space = false;
            } else if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        }
        out.trim().to_string()
    }

    /// Deduplicates items by normalized URL and title fingerprint, preserving first occurrence order.
    #[must_use]
    pub fn dedupe_items(items: Vec<IntelItem>) -> Vec<IntelItem> {
        let mut seen_urls = HashSet::new();
        let mut seen_titles = HashSet::new();
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let url_key = normalize_url_key(&item.url);
            let title_key = normalize_title_key(&item.title);
            if (!url_key.is_empty() && !seen_urls.insert(url_key))
                || (!title_key.is_empty() && !seen_titles.insert(title_key))
            {
                continue;
            }
            out.push(item);
        }
        out
    }

    /// Aggregates cross-source trending topics from intelligence items.
    #[must_use]
    pub fn aggregate_trends(items: &[IntelItem], max_topics: usize) -> Vec<TrendTopic> {
        const STOPWORDS: &[&str] = &[
            "about", "after", "again", "against", "being", "below", "between", "could", "first",
            "found", "from", "have", "into", "more", "most", "news", "over", "report", "reports",
            "says", "should", "some", "still", "than", "that", "their", "them", "then", "there",
            "these", "they", "this", "through", "under", "until", "very", "what", "when", "where",
            "which", "while", "with", "would", "your",
        ];

        struct Accum {
            mentions: usize,
            sources: HashSet<String>,
            max_risk: RiskLevel,
        }

        let mut map: BTreeMap<String, Accum> = BTreeMap::new();
        for item in items {
            let mut item_tokens = HashSet::new();
            for tok in normalize_title_key(&item.title).split_whitespace() {
                if tok.len() >= 4 && !STOPWORDS.contains(&tok) {
                    item_tokens.insert(tok.to_string());
                }
            }
            for cp in &item.chokepoints {
                item_tokens.insert(cp.clone());
            }
            for token in item_tokens {
                let entry = map.entry(token).or_insert_with(|| Accum {
                    mentions: 0,
                    sources: HashSet::new(),
                    max_risk: RiskLevel::Low,
                });
                entry.mentions += 1;
                entry.sources.insert(item.source.clone());
                if item.risk > entry.max_risk {
                    entry.max_risk = item.risk;
                }
            }
        }

        let mut topics: Vec<TrendTopic> = map
            .into_iter()
            .map(|(topic, acc)| {
                let source_count = acc.sources.len();
                let risk_bonus = match acc.max_risk {
                    RiskLevel::Low => 0,
                    RiskLevel::Moderate => 1,
                    RiskLevel::Elevated => 2,
                    RiskLevel::High => 3,
                    RiskLevel::Critical => 5,
                };
                let score = acc.mentions + source_count * 2 + risk_bonus;
                TrendTopic {
                    topic,
                    mentions: acc.mentions,
                    source_count,
                    score,
                    max_risk: acc.max_risk,
                }
            })
            .collect();

        topics.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.mentions.cmp(&a.mentions))
                .then_with(|| a.topic.cmp(&b.topic))
        });
        topics.truncate(max_topics);
        topics
    }

    /// Fetches and parses zero-key GDELT Doc 2.0 articles via the provided [`Fetcher`].
    pub async fn fetch_gdelt_intel(
        fetcher: &Arc<dyn Fetcher>,
        query: &str,
        max_records: usize,
        timespan: Option<&str>,
    ) -> IntelResult<Vec<IntelItem>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(IntelError::InvalidQuery(
                "query must not be empty".to_string(),
            ));
        }
        let url = build_gdelt_doc_url(trimmed, max_records, timespan);
        let req = FetchRequest {
            url,
            max_bytes: MAX_FEED_BYTES,
            timeout_ms: FEED_TIMEOUT_MS,
            ..FetchRequest::default()
        };
        let resp = fetcher.fetch(req).await.map_err(|err| IntelError::Fetch {
            source_id: "gdelt".to_string(),
            message: err.to_string(),
        })?;
        let body = resp
            .text
            .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned());
        parse_gdelt_doc_json(&body)
    }

    /// Runs a compact multi-source intelligence brief using GDELT and selected registry feeds.
    pub async fn fetch_intel_brief(
        fetcher: &Arc<dyn Fetcher>,
        query: &IntelQuery,
    ) -> IntelResult<IntelReport> {
        let trimmed = query.query.trim();
        if trimmed.is_empty() {
            return Err(IntelError::InvalidQuery(
                "query must not be empty".to_string(),
            ));
        }

        let mut collected = Vec::new();
        let mut diagnostics = Vec::new();

        if query.include_gdelt {
            match fetch_gdelt_intel(fetcher, trimmed, query.limit, query.timespan.as_deref()).await
            {
                Ok(items) => collected.extend(items),
                Err(err) => diagnostics.push(IntelDiagnostic {
                    source: "gdelt".to_string(),
                    error: err.to_string(),
                }),
            }
        }

        let q_lower = trimmed.to_ascii_lowercase();
        let rss_sources: Vec<&IntelSourceEntry> = INTEL_SOURCE_REGISTRY
            .iter()
            .filter(|src| matches!(src.format, FeedFormat::Rss | FeedFormat::Atom))
            .filter(|src| query.category.is_none_or(|cat| src.category == cat))
            .take(query.max_feeds)
            .collect();

        for src in rss_sources {
            let req = FetchRequest {
                url: src.url.to_string(),
                max_bytes: MAX_FEED_BYTES,
                timeout_ms: FEED_TIMEOUT_MS,
                ..FetchRequest::default()
            };
            match fetcher.fetch(req).await {
                Ok(resp) => {
                    let body = resp
                        .text
                        .unwrap_or_else(|| String::from_utf8_lossy(&resp.body).into_owned());
                    let parsed = parse_feed_xml(&body, src.id);
                    let matched = parsed.into_iter().filter(|item| {
                        q_lower == "*"
                            || item.title.to_ascii_lowercase().contains(&q_lower)
                            || item
                                .summary
                                .as_deref()
                                .is_some_and(|s| s.to_ascii_lowercase().contains(&q_lower))
                    });
                    collected.extend(matched);
                }
                Err(err) => diagnostics.push(IntelDiagnostic {
                    source: src.id.to_string(),
                    error: err.to_string(),
                }),
            }
        }

        let mut items = dedupe_items(collected);
        items.truncate(query.limit);
        let trends = aggregate_trends(&items, 10);
        let count = items.len();

        Ok(IntelReport {
            query: trimmed.to_string(),
            count,
            items,
            trends,
            diagnostics,
        })
    }

    fn clean_opt_str(value: Option<&str>) -> Option<String> {
        value
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    }

    fn host_from_url(raw: &str) -> Option<String> {
        Url::parse(raw)
            .ok()
            .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
    }

    fn truncate_chars(input: &str, max_chars: usize) -> String {
        if input.chars().count() <= max_chars {
            input.to_string()
        } else {
            let mut s: String = input.chars().take(max_chars).collect();
            s.push('…');
            s
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use async_trait::async_trait;
        use bs_core::error::{BeastError, Result as CoreResult};
        use bs_core::traits::FetchResponse;
        use bytes::Bytes;

        struct MockFetcher {
            routes: Vec<(
                &'static str,
                std::result::Result<&'static str, &'static str>,
            )>,
        }

        impl MockFetcher {
            fn new(
                routes: Vec<(
                    &'static str,
                    std::result::Result<&'static str, &'static str>,
                )>,
            ) -> Self {
                Self { routes }
            }
        }

        #[async_trait]
        impl Fetcher for MockFetcher {
            async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
                for (needle, body) in &self.routes {
                    if req.url.contains(needle) {
                        return match body {
                            Ok(text) => Ok(FetchResponse {
                                url: req.url.clone(),
                                status: 200,
                                headers: Vec::new(),
                                body: Bytes::from_static(text.as_bytes()),
                                content_type: "text/plain".to_string(),
                                charset: Some("utf-8".to_string()),
                                title: None,
                                text: None,
                                elapsed_ms: 1,
                            }),
                            Err(msg) => Err(BeastError::Transport((*msg).to_string())),
                        };
                    }
                }
                Err(BeastError::Transport(format!(
                    "no mock route for {}",
                    req.url
                )))
            }
        }

        #[test]
        fn builds_gdelt_doc_url_with_clamping_and_timespan() {
            let url = build_gdelt_doc_url("red sea shipping", 500, Some("24h"));
            assert!(url.starts_with(GDELT_DOC_API_URL));
            assert!(url.contains("query=red%20sea%20shipping"));
            assert!(url.contains("maxrecords=100"));
            assert!(url.contains("timespan=24h"));
        }

        #[test]
        fn parses_gdelt_json_fixture_and_skips_incomplete_articles() {
            let fixture = r#"{
                "articles": [
                    {
                        "title": "Houthi missile disruption in Red Sea",
                        "url": "https://example.com/a?utm_source=feed",
                        "domain": "example.com",
                        "sourcecountry": "UK",
                        "language": "English",
                        "seendate": "20261224T120000Z"
                    },
                    {
                        "title": "",
                        "url": "https://example.com/missing-title"
                    },
                    {
                        "title": "Missing URL article"
                    }
                ]
            }"#;
            let items = parse_gdelt_doc_json(fixture).expect("valid gdelt fixture");
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].source, "gdelt");
            assert_eq!(items[0].chokepoints, vec!["bab-el-mandeb"]);
            assert_eq!(items[0].risk, RiskLevel::High);
        }

        #[test]
        fn handles_empty_and_malformed_gdelt_json() {
            assert!(parse_gdelt_doc_json("").expect("empty").is_empty());
            assert!(parse_gdelt_doc_json("{}").expect("no articles").is_empty());
            assert!(parse_gdelt_doc_json("not json").is_err());
        }

        #[test]
        fn parses_rss_and_atom_fixtures() {
            let rss = r#"
            <rss><channel>
              <item>
                <title><![CDATA[Suez Canal delay &amp; tariff warning]]></title>
                <link>https://news.example.org/suez</link>
                <pubDate>Thu, 24 Dec 2026 10:00:00 GMT</pubDate>
                <description><![CDATA[<p>Shipping disruption reported.</p>]]></description>
              </item>
            </channel></rss>"#;
            let rss_items = parse_feed_xml(rss, "bbc-world");
            assert_eq!(rss_items.len(), 1);
            assert_eq!(rss_items[0].title, "Suez Canal delay & tariff warning");
            assert_eq!(
                rss_items[0].summary.as_deref(),
                Some("Shipping disruption reported.")
            );
            assert_eq!(rss_items[0].chokepoints, vec!["suez"]);
            assert_eq!(rss_items[0].risk, RiskLevel::Elevated);

            let atom = r#"
            <feed>
              <entry>
                <title>Taiwan Strait advisory</title>
                <link rel="alternate" href="https://atom.example.org/taiwan?ref=atom"/>
                <updated>2026-12-24T11:00:00Z</updated>
                <summary>Maritime warning issued.</summary>
              </entry>
            </feed>"#;
            let atom_items = parse_feed_xml(atom, "aljazeera");
            assert_eq!(atom_items.len(), 1);
            assert_eq!(
                atom_items[0].url,
                "https://atom.example.org/taiwan?ref=atom"
            );
            assert_eq!(atom_items[0].chokepoints, vec!["taiwan-strait"]);
            assert_eq!(atom_items[0].risk, RiskLevel::Moderate);
        }

        #[test]
        fn deduplicates_by_normalized_url_and_title() {
            let items = vec![
                IntelItem {
                    title: "Strait of Hormuz shipping warning!".to_string(),
                    url: "https://Example.com/story/?utm_source=x&fbclid=1".to_string(),
                    source: "gdelt".to_string(),
                    published_at: None,
                    domain: None,
                    country: None,
                    language: None,
                    summary: None,
                    chokepoints: vec!["hormuz".to_string()],
                    risk: RiskLevel::Moderate,
                },
                IntelItem {
                    title: "Different headline".to_string(),
                    url: "https://example.com/story".to_string(),
                    source: "bbc-world".to_string(),
                    published_at: None,
                    domain: None,
                    country: None,
                    language: None,
                    summary: None,
                    chokepoints: Vec::new(),
                    risk: RiskLevel::Low,
                },
                IntelItem {
                    title: "strait of hormuz shipping warning".to_string(),
                    url: "https://other.example.com/copy".to_string(),
                    source: "aljazeera".to_string(),
                    published_at: None,
                    domain: None,
                    country: None,
                    language: None,
                    summary: None,
                    chokepoints: vec!["hormuz".to_string()],
                    risk: RiskLevel::Moderate,
                },
            ];
            let deduped = dedupe_items(items);
            assert_eq!(deduped.len(), 1);
            assert_eq!(deduped[0].source, "gdelt");
        }

        #[test]
        fn aggregates_trends_and_ranks_multi_source_topics() {
            let items = vec![
                IntelItem {
                    title: "Suez disruption hits energy flows".to_string(),
                    url: "https://a.example/1".to_string(),
                    source: "gdelt".to_string(),
                    published_at: None,
                    domain: None,
                    country: None,
                    language: None,
                    summary: None,
                    chokepoints: vec!["suez".to_string()],
                    risk: RiskLevel::Elevated,
                },
                IntelItem {
                    title: "Suez shipping disruption deepens".to_string(),
                    url: "https://b.example/2".to_string(),
                    source: "bbc-world".to_string(),
                    published_at: None,
                    domain: None,
                    country: None,
                    language: None,
                    summary: None,
                    chokepoints: vec!["suez".to_string()],
                    risk: RiskLevel::High,
                },
            ];
            let trends = aggregate_trends(&items, 5);
            assert!(!trends.is_empty());
            assert!(trends[0].topic == "suez" || trends[0].topic == "disruption");
            assert_eq!(trends[0].source_count, 2);
            assert_eq!(trends[0].max_risk, RiskLevel::High);
        }

        #[test]
        fn source_registry_and_compact_json_omit_empty_fields() {
            assert!(list_sources().len() >= 6);
            assert!(!sources_by_category(IntelCategory::World).is_empty());
            let item = IntelItem {
                title: "Routine update".to_string(),
                url: "https://example.com/ok".to_string(),
                source: "gdelt".to_string(),
                published_at: None,
                domain: None,
                country: None,
                language: None,
                summary: None,
                chokepoints: Vec::new(),
                risk: RiskLevel::Low,
            };
            let json = serde_json::to_string(&item).expect("serialize item");
            assert!(!json.contains("published_at"));
            assert!(!json.contains("chokepoints"));
            assert!(!json.contains("risk"));
        }

        #[tokio::test]
        async fn fetch_intel_brief_merges_dedupes_and_records_diagnostics() {
            let gdelt = r#"{"articles":[{"title":"Suez outage alert","url":"https://example.com/suez?utm_medium=rss","domain":"example.com"}]}"#;
            let rss = r#"<rss><channel><item><title>Suez outage alert</title><link>https://example.com/suez</link><description>Duplicate from RSS</description></item></channel></rss>"#;
            let mock: Arc<dyn Fetcher> = Arc::new(MockFetcher::new(vec![
                ("api.gdeltproject.org", Ok(gdelt)),
                ("feeds.bbci.co.uk/news/world", Ok(rss)),
                ("aljazeera.com", Err("timeout")),
            ]));
            let query = IntelQuery {
                query: "Suez".to_string(),
                category: Some(IntelCategory::World),
                timespan: Some("24h".to_string()),
                limit: 10,
                include_gdelt: true,
                max_feeds: 2,
            };
            let report = fetch_intel_brief(&mock, &query).await.expect("brief");
            assert_eq!(report.count, 1);
            assert_eq!(report.items[0].chokepoints, vec!["suez"]);
            assert_eq!(report.diagnostics.len(), 1);
            assert_eq!(report.diagnostics[0].source, "aljazeera");
        }
    }
}

pub use crate::news_feeds::{
    BoundedFeedSelection, MAX_FEEDS_PER_QUERY, MAX_OPML_DEPTH, OpmlFeedEntry, OpmlParseResult,
    parse_opml_bounded, select_news_feeds_bounded,
};

pub use intel::{
    CHOKEPOINT_REGISTRY, ChokepointInfo, DEFAULT_MAX_ITEMS, FeedFormat, GDELT_DOC_API_URL,
    INTEL_SOURCE_REGISTRY, IntelCategory, IntelDiagnostic, IntelError, IntelItem, IntelQuery,
    IntelReport, IntelResult, IntelSourceEntry, RiskLevel, TrendTopic, aggregate_trends,
    build_gdelt_doc_url, classify_risk, dedupe_items, detect_chokepoints, fetch_gdelt_intel,
    fetch_intel_brief, list_sources, normalize_title_key, normalize_url_key, parse_feed_xml,
    parse_gdelt_doc_json, sources_by_category,
};
