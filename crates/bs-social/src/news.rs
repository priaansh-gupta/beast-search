#![forbid(unsafe_code)]
//! Tech news aggregator: Hacker News Algolia, Lobsters, Product Hunt, Dev.to, Hashnode, and RSS/Atom feeds.

use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::{Fetcher, ImpersonateProfile};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    RrfItem, api_get, api_post_json, elapsed_ms, encode_param, error_to_diagnostic, fetch_json,
    fetch_text, fuse_rrf, parse_feed_entries, strip_html_tags, truncate_chars,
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
        }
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

/// Executes a concurrent `bs news` search with URL deduplication and RRF fusion.
pub async fn search_news(
    fetcher: Arc<dyn Fetcher>,
    query: NewsQuery,
) -> SocialResult<SocialSearchResponse<NewsItem>> {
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
            let q = trimmed.to_string();
            let cc = country.clone();
            let tp = topic.clone().filter(|t| t != "FINANCE");
            let tp_task = tp.clone();
            set.spawn(async move {
                (
                    "google_news",
                    1.2,
                    fetch_google_news(&*f, &q, cc.as_deref(), tp_task.as_deref(), per_source).await,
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
                    set.spawn(
                        async move { ("hackernews", 1.2, fetch_hn(&*f, &q, per_source).await) },
                    );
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
                    set.spawn(
                        async move { ("devto", 0.95, fetch_devto(&*f, &q, per_source).await) },
                    );
                }
                NewsSource::Hashnode => {
                    set.spawn(async move {
                        ("hashnode", 0.9, fetch_hashnode(&*f, &q, per_source).await)
                    });
                }
                NewsSource::GoogleNews => {
                    included_gnews = true;
                    let cc = country.clone();
                    let tp = topic.clone().filter(|t| t != "FINANCE");
                    set.spawn(async move {
                        (
                            "google_news",
                            1.1,
                            fetch_google_news(&*f, &q, cc.as_deref(), tp.as_deref(), per_source)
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
            set.spawn(async move {
                (
                    "google_news",
                    1.1,
                    fetch_google_news(&*f, &q, cc.as_deref(), tp_task.as_deref(), per_source).await,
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
            Ok((_name, weight, Ok(items))) => batches.push((weight, items)),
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
    Ok(parse_feed_entries(&xml, &source_label)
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
        .collect())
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

async fn fetch_hn(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<NewsItem>> {
    let url = format!(
        "https://hn.algolia.com/api/v1/search?query={}&tags=story&hitsPerPage={limit}",
        encode_param(q)
    );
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
        parse_feed_entries(&xml, "producthunt"),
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

async fn fetch_devto(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<NewsItem>> {
    let tag = q
        .split_whitespace()
        .next()
        .unwrap_or(q)
        .to_ascii_lowercase();
    let url = format!(
        "https://dev.to/api/articles?tag={}&per_page={limit}",
        encode_param(&tag)
    );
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

async fn fetch_hashnode(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<NewsItem>> {
    let gql = json!({
        "query": "query($first:Int!){ feed(first:$first, filter:{type:RELEVANT}){ edges{ node{ title url brief reactionCount responseCount publishedAt author{ username } } } } }",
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
        parse_feed_entries(&xml, feed_url),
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
