#![forbid(unsafe_code)]
//! Zero-key deal discovery with strict SEO coupon-farm blocking and mandatory provenance.
//!
//! Sources:
//! - CheapShark API (`https://www.cheapshark.com/api/1.0/deals`), preserving required redirect links
//! - Community deal RSS: OzBargain (`ozbargain.com.au`), DealNews (`dealnews.com`)
//! - First-party merchant offer URL probes (`/deals`, `/offers`, `/student-discount`, `/sales`)
//! - Curated Reddit deal subreddit map for `bs reddit` follow-ups

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::shop::shop_api_get;
use crate::types::{SocialError, SocialResult};
use crate::util::{encode_param, fetch_text, parse_feed_entries};

/// Standard disclaimer attached to every [`DealItem`].
pub const DEAL_DISCLAIMER: &str = "Community-reported or redirected offer; checkout price, promo code validity, region eligibility, and expiration are never guaranteed. Verify directly on the merchant checkout page.";

/// CheapShark public deals API base URL.
pub const CHEAPSHARK_DEALS_URL: &str = "https://www.cheapshark.com/api/1.0/deals";

/// CheapShark required redirect base URL.
pub const CHEAPSHARK_REDIRECT_BASE: &str = "https://www.cheapshark.com/redirect?dealID=";

/// OzBargain community deals RSS feed.
pub const OZBARGAIN_DEALS_RSS_URL: &str = "https://www.ozbargain.com.au/deals/feed";

/// DealNews community deals RSS feed.
pub const DEALNEWS_RSS_URL: &str = "https://www.dealnews.com/?rss=1";

/// Default maximum deal items returned.
pub const DEFAULT_DEALS_LIMIT: usize = 15;

/// Hard upper bound for deal item limits.
pub const MAX_DEALS_LIMIT: usize = 50;

/// Strict blocklist of SEO coupon-farm / fabricated promo-code aggregator domains.
///
/// Genuine community deal feeds (e.g. `ozbargain.com.au`, `dealnews.com`) are intentionally allowed.
pub const BLOCKED_COUPON_FARM_DOMAINS: &[&str] = &[
    "retailmenot.com",
    "honey.com",
    "joinhoney.com",
    "couponfollow.com",
    "coupons.com",
    "groupon.com",
    "dontpayfull.com",
    "worthepenny.com",
    "knoji.com",
    "tenereteam.com",
    "couponbirds.com",
    "hotdeals.com",
    "grabon.in",
    "coupondunia.in",
    "desidime.com",
    "simplycodes.com",
    "goodshop.com",
    "couponchief.com",
    "promopro.com",
    "offers.com",
    "savings.com",
    "dealspotr.com",
];

/// Deal category filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DealCategory {
    /// General deals across categories.
    #[default]
    General,
    /// Tech hardware, electronics, and software.
    Tech,
    /// PC/console games and bundles.
    Games,
    /// Groceries and household essentials.
    Groceries,
    /// Travel, flights, hotels, and transit offers.
    Travel,
    /// Student discounts and education pricing.
    Student,
    /// Event, concert, cinema, and attraction tickets.
    Tickets,
}

impl DealCategory {
    /// Canonical kebab-case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Tech => "tech",
            Self::Games => "games",
            Self::Groceries => "groceries",
            Self::Travel => "travel",
            Self::Student => "student",
            Self::Tickets => "tickets",
        }
    }

    /// Parses a user-supplied deal category or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "general" | "all" | "any" => Some(Self::General),
            "tech" | "electronics" | "hardware" | "pc" | "software" => Some(Self::Tech),
            "game" | "games" | "gaming" => Some(Self::Games),
            "grocery" | "groceries" | "food" => Some(Self::Groceries),
            "travel" | "flights" | "hotels" => Some(Self::Travel),
            "student" | "students" | "edu" | "education" => Some(Self::Student),
            "ticket" | "tickets" | "events" | "concerts" => Some(Self::Tickets),
            _ => None,
        }
    }
}

impl fmt::Display for DealCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DealCategory {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown deal category '{s}'; expected one of: general, tech, games, groceries, travel, student, tickets"
            ))
        })
    }
}

/// Verification provenance for a [`DealItem`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VerifiedStatus {
    /// Published directly on a first-party merchant offer page.
    MerchantOfficial,
    /// Reported by a community feed or aggregator API.
    CommunityReported,
    /// Explicitly marked expired by the upstream community feed.
    ExpiredReported,
    /// No verification status available.
    Unverified,
}

impl VerifiedStatus {
    /// Canonical kebab-case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MerchantOfficial => "merchant-official",
            Self::CommunityReported => "community-reported",
            Self::ExpiredReported => "expired-reported",
            Self::Unverified => "unverified",
        }
    }
}

impl fmt::Display for VerifiedStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Deal record with mandatory provenance and checkout-validity disclaimer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealItem {
    /// Deal title / headline.
    pub title: String,
    /// Merchant or source label.
    pub merchant: String,
    /// Promo/coupon code when explicitly listed in the source (never fabricated).
    pub code: Option<String>,
    /// Human-readable discount summary (e.g. `"-75% ($4.99 vs $19.99)"`).
    pub discount_summary: String,
    /// Deal category.
    pub category: DealCategory,
    /// Optional region code (e.g. `"AU"`, `"US"`).
    pub region: Option<String>,
    /// Optional ISO-4217 currency code.
    pub currency: Option<String>,
    /// Optional conditions / eligibility notes.
    pub conditions: Option<String>,
    /// Source or required redirect URL (e.g. CheapShark redirect link).
    pub source_url: String,
    /// Publication timestamp string if available.
    pub posted_at: Option<String>,
    /// Expiration timestamp string if available.
    pub expires_at: Option<String>,
    /// Provenance verification status.
    pub verified_status: VerifiedStatus,
    /// Mandatory honesty disclaimer (never claims checkout validity).
    pub disclaimer: String,
}

/// Query parameters for [`search_deals`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealsQuery {
    /// Search terms (empty string returns latest deals in the category).
    pub query: String,
    /// Category filter.
    pub category: DealCategory,
    /// Optional region code (e.g. `"AU"`, `"US"`, `"GB"`, `"IN"`).
    pub region: Option<String>,
    /// Optional merchant domain for first-party official offer URL probing.
    pub merchant_domain: Option<String>,
    /// Maximum deal items returned.
    pub limit: usize,
}

impl DealsQuery {
    /// Creates a new [`DealsQuery`] with sensible defaults.
    #[must_use]
    pub fn new(query: impl Into<String>, category: DealCategory) -> Self {
        Self {
            query: query.into(),
            category,
            region: None,
            merchant_domain: None,
            limit: DEFAULT_DEALS_LIMIT,
        }
    }

    /// Sets the target region code.
    #[must_use]
    pub fn with_region(mut self, region: impl Into<String>) -> Self {
        let trimmed = region.into().trim().to_ascii_uppercase();
        self.region = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Sets an optional merchant domain for first-party offer probe URLs.
    #[must_use]
    pub fn with_merchant_domain(mut self, domain: impl Into<String>) -> Self {
        let trimmed = domain.into().trim().to_string();
        self.merchant_domain = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Sets the result limit, clamped to `1..=MAX_DEALS_LIMIT`.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.clamp(1, MAX_DEALS_LIMIT);
        self
    }
}

/// Structured report returned by [`search_deals`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealsReport {
    /// Original query string.
    pub query: String,
    /// Requested deal category.
    pub category: DealCategory,
    /// Requested region code, if any.
    pub region: Option<String>,
    /// Filtered deals with provenance (explicit empty array when none).
    pub deals: Vec<DealItem>,
    /// First-party merchant offer URLs to check directly.
    pub official_offer_urls: Vec<String>,
    /// Relevant Reddit deal subreddits for follow-up searches.
    pub reddit_subreddits: Vec<String>,
    /// Number of items dropped due to the SEO coupon-farm blocklist.
    pub blocked_count: usize,
    /// Non-fatal warnings from individual upstream sources.
    pub warnings: Vec<String>,
}

/// Returns `true` if `url_or_host` belongs to a known SEO coupon-farm aggregator domain.
///
/// Handles full URLs, bare hostnames, subdomains, ports, and case differences.
/// Genuine community deal feeds (`ozbargain.com.au`, `dealnews.com`) return `false`.
#[must_use]
pub fn is_blocked_coupon_farm(url_or_host: &str) -> bool {
    let Some(host) = extract_normalized_host(url_or_host) else {
        return false;
    };
    BLOCKED_COUPON_FARM_DOMAINS
        .iter()
        .any(|blocked| host == *blocked || host.ends_with(&format!(".{blocked}")))
}

/// Returns curated Reddit deal subreddits for the given [`DealCategory`].
#[must_use]
pub fn deals_subreddits(category: DealCategory) -> Vec<&'static str> {
    match category {
        DealCategory::General => vec!["deals", "frugal", "Frugal", "DealsReddit"],
        DealCategory::Tech => vec!["buildapcsales", "hardwareswap", "techdeals", "deals"],
        DealCategory::Games => vec![
            "GameDeals",
            "FreeGameFindings",
            "SteamDeals",
            "patientgamers",
        ],
        DealCategory::Groceries => vec!["frugal", "EatCheapAndHealthy", "deals"],
        DealCategory::Travel => vec!["traveldeals", "flightdeals", "awardtravel", "frugal"],
        DealCategory::Student => vec!["StudentDiscounts", "frugal", "deals"],
        DealCategory::Tickets => vec!["deals", "frugal", "concerts"],
    }
}

/// Builds first-party merchant offer probe URLs (`/deals`, `/offers`, `/student-discount`, `/sales`).
///
/// Returns an empty list if the supplied domain is invalid or matches [`is_blocked_coupon_farm`].
#[must_use]
pub fn build_official_offer_urls(merchant_domain: &str) -> Vec<String> {
    let Some(raw_host) = extract_normalized_host(merchant_domain) else {
        return Vec::new();
    };
    if is_blocked_coupon_farm(&raw_host) {
        return Vec::new();
    }
    if !raw_host.contains('.') || raw_host.contains("..") {
        return Vec::new();
    }
    let host = raw_host.strip_prefix("www.").unwrap_or(&raw_host);
    vec![
        format!("https://{host}/deals"),
        format!("https://{host}/offers"),
        format!("https://{host}/student-discount"),
        format!("https://{host}/sales"),
    ]
}

/// Builds a CheapShark deals API URL.
#[must_use]
pub fn build_cheapshark_url(query: &str, limit: usize) -> String {
    let size = limit.clamp(1, MAX_DEALS_LIMIT);
    let trimmed = query.trim();
    if trimmed.is_empty() {
        format!("{CHEAPSHARK_DEALS_URL}?pageSize={size}")
    } else {
        format!(
            "{CHEAPSHARK_DEALS_URL}?title={}&pageSize={size}",
            encode_param(trimmed)
        )
    }
}

/// Parses a CheapShark `/api/1.0/deals` JSON array, preserving required redirect links.
#[must_use]
pub fn parse_cheapshark_deals(json: &str, limit: usize) -> Vec<DealItem> {
    let Ok(items) = serde_json::from_str::<Vec<Value>>(json) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            let title = opt_str(&item, "title")?;
            let deal_id = opt_str(&item, "dealID")?;
            let source_url = format!("{CHEAPSHARK_REDIRECT_BASE}{}", encode_param(&deal_id));
            let sale_price = opt_str(&item, "salePrice");
            let normal_price = opt_str(&item, "normalPrice");
            let savings = opt_str(&item, "savings")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite());

            let discount_summary = match (savings, sale_price.as_deref(), normal_price.as_deref()) {
                (Some(pct), Some(sale), Some(normal)) => {
                    format!("-{pct:.0}% (${sale} vs ${normal})")
                }
                (None, Some(sale), Some(normal)) => format!("${sale} (was ${normal})"),
                (_, Some(sale), None) => format!("${sale}"),
                _ => "See CheapShark deal link".to_string(),
            };

            let store_id = opt_str(&item, "storeID");
            let merchant = store_id
                .map(|id| format!("CheapShark Store #{id}"))
                .unwrap_or_else(|| "CheapShark".to_string());
            let is_on_sale = opt_str(&item, "isOnSale").as_deref() != Some("0");

            Some(DealItem {
                title,
                merchant,
                code: None,
                discount_summary,
                category: DealCategory::Games,
                region: None,
                currency: Some("USD".to_string()),
                conditions: None,
                source_url,
                posted_at: item
                    .get("lastChange")
                    .and_then(Value::as_i64)
                    .map(|ts| ts.to_string()),
                expires_at: None,
                verified_status: if is_on_sale {
                    VerifiedStatus::CommunityReported
                } else {
                    VerifiedStatus::ExpiredReported
                },
                disclaimer: DEAL_DISCLAIMER.to_string(),
            })
        })
        .take(limit.clamp(1, MAX_DEALS_LIMIT))
        .collect()
}

/// Parses a community deal RSS feed (OzBargain, DealNews) using bounded `parse_feed_entries`.
///
/// Filters out any entry whose URL matches [`is_blocked_coupon_farm`] and returns
/// `(deals, blocked_count)`.
#[must_use]
pub fn parse_community_deal_rss(
    xml: &str,
    source_name: &str,
    default_region: Option<&str>,
    default_currency: Option<&str>,
    query_filter: &str,
    category: DealCategory,
    limit: usize,
) -> (Vec<DealItem>, usize) {
    let entries = parse_feed_entries(xml, source_name);
    let needle = query_filter.trim().to_ascii_lowercase();
    let mut blocked_count = 0usize;
    let mut deals = Vec::new();

    for entry in entries {
        if is_blocked_coupon_farm(&entry.url) {
            blocked_count += 1;
            continue;
        }
        if !needle.is_empty() {
            let haystack = format!("{} {}", entry.title, entry.summary).to_ascii_lowercase();
            if !haystack.contains(&needle) {
                continue;
            }
        }
        let lower_title = entry.title.to_ascii_lowercase();
        let verified_status =
            if lower_title.contains("[expired]") || lower_title.contains("(expired)") {
                VerifiedStatus::ExpiredReported
            } else {
                VerifiedStatus::CommunityReported
            };
        let discount_summary = if entry.summary.is_empty() {
            entry.title.clone()
        } else {
            entry.summary
        };

        deals.push(DealItem {
            title: entry.title,
            merchant: source_name.to_string(),
            code: None,
            discount_summary,
            category,
            region: default_region.map(str::to_string),
            currency: default_currency.map(str::to_string),
            conditions: None,
            source_url: entry.url,
            posted_at: entry.published,
            expires_at: None,
            verified_status,
            disclaimer: DEAL_DISCLAIMER.to_string(),
        });

        if deals.len() >= limit.clamp(1, MAX_DEALS_LIMIT) {
            break;
        }
    }

    (deals, blocked_count)
}

/// Hardware / non-gaming product keywords that should not be routed to CheapShark PC game deals.
const NON_GAMING_HARDWARE_KEYWORDS: &[&str] = &[
    "laptop",
    "laptops",
    "notebook",
    "macbook",
    "monitor",
    "monitors",
    "keyboard",
    "keyboards",
    "mechanical",
    "mouse",
    "mice",
    "headset",
    "headphones",
    "earbuds",
    "speaker",
    "speakers",
    "webcam",
    "microphone",
    "ssd",
    "hdd",
    "nvme",
    "ram",
    "ddr4",
    "ddr5",
    "gpu",
    "cpu",
    "motherboard",
    "router",
    "charger",
    "hub",
    "dock",
    "cable",
    "tablet",
    "ipad",
    "phone",
    "iphone",
    "pixel",
    "desk",
    "chair",
    "tv",
    "television",
    "printer",
    "scanner",
    "camera",
    "lens",
    "tripod",
];

/// Returns `true` when the query targets non-gaming hardware/consumer electronics.
#[must_use]
pub fn is_non_gaming_hardware_query(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|tok| NON_GAMING_HARDWARE_KEYWORDS.contains(&tok))
}

fn extract_first_usd_price(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'$' {
            let tail = &text[idx + 1..];
            let mut end = 0usize;
            let mut saw_digit = false;
            let mut saw_dot = false;
            for ch in tail.chars() {
                if ch.is_ascii_digit() {
                    saw_digit = true;
                    end += ch.len_utf8();
                } else if ch == ',' && saw_digit && !saw_dot {
                    end += ch.len_utf8();
                } else if ch == '.' && !saw_dot && saw_digit {
                    saw_dot = true;
                    end += ch.len_utf8();
                } else {
                    break;
                }
            }
            if saw_digit {
                let raw = tail[..end].replace(',', "");
                if let Ok(price) = raw.parse::<f64>()
                    && price.is_finite()
                    && price >= 0.0
                {
                    return Some(price);
                }
            }
        }
    }
    None
}

/// Filters `deals` to those with a parseable USD sale price less than or equal to `max_price`.
#[must_use]
pub fn filter_deals_by_max_price(deals: Vec<DealItem>, max_price: f64) -> Vec<DealItem> {
    if !max_price.is_finite() || max_price < 0.0 {
        return Vec::new();
    }
    deals
        .into_iter()
        .filter(|deal| {
            extract_first_usd_price(&deal.discount_summary)
                .or_else(|| extract_first_usd_price(&deal.title))
                .is_some_and(|price| price <= max_price)
        })
        .collect()
}

fn is_zero_discount_noise(deal: &DealItem) -> bool {
    deal.discount_summary.starts_with("-0% ") || deal.discount_summary == "-0%"
}

/// Executes a zero-key deal search across CheapShark and community deal RSS feeds.
///
/// Drops any coupon-farm URLs, expired/`-0%` noise, attaches mandatory provenance disclaimers,
/// skips CheapShark for non-gaming hardware queries, and degrades gracefully on offline or
/// upstream errors.
pub async fn search_deals(
    fetcher: Arc<dyn Fetcher>,
    query: DealsQuery,
) -> SocialResult<DealsReport> {
    let limit = query.limit.clamp(1, MAX_DEALS_LIMIT);
    let trimmed = query.query.trim();
    let mut deals = Vec::new();
    let mut blocked_count = 0usize;
    let mut warnings = Vec::new();

    let include_cheapshark = query.category == DealCategory::Games
        || (query.category == DealCategory::General && !is_non_gaming_hardware_query(trimmed));
    if include_cheapshark {
        let cs_url = build_cheapshark_url(trimmed, limit);
        match fetch_text(fetcher.as_ref(), shop_api_get(&cs_url), "cheapshark").await {
            Ok(body) => {
                deals.extend(parse_cheapshark_deals(&body, limit));
            }
            Err(e) => warnings.push(format!("cheapshark: {e}")),
        }
    }

    if !matches!(query.category, DealCategory::Games) {
        let oz_want = query
            .region
            .as_deref()
            .is_none_or(|r| r.eq_ignore_ascii_case("AU"));
        if oz_want {
            match fetch_text(
                fetcher.as_ref(),
                shop_api_get(OZBARGAIN_DEALS_RSS_URL),
                "ozbargain",
            )
            .await
            {
                Ok(xml) => {
                    let (items, blocked) = parse_community_deal_rss(
                        &xml,
                        "OzBargain",
                        Some("AU"),
                        Some("AUD"),
                        trimmed,
                        query.category,
                        limit,
                    );
                    blocked_count += blocked;
                    deals.extend(items);
                }
                Err(e) => warnings.push(format!("ozbargain: {e}")),
            }
        }

        let dn_want = query
            .region
            .as_deref()
            .is_none_or(|r| r.eq_ignore_ascii_case("US"));
        if dn_want {
            match fetch_text(fetcher.as_ref(), shop_api_get(DEALNEWS_RSS_URL), "dealnews").await {
                Ok(xml) => {
                    let (items, blocked) = parse_community_deal_rss(
                        &xml,
                        "DealNews",
                        Some("US"),
                        Some("USD"),
                        trimmed,
                        query.category,
                        limit,
                    );
                    blocked_count += blocked;
                    deals.extend(items);
                }
                Err(e) => warnings.push(format!("dealnews: {e}")),
            }
        }
    }

    // Final safety pass ensuring zero coupon-farm links and no expired/-0% noise leak into output.
    let before = deals.len();
    deals.retain(|d| !is_blocked_coupon_farm(&d.source_url));
    blocked_count += before.saturating_sub(deals.len());
    deals.retain(|d| {
        d.verified_status != VerifiedStatus::ExpiredReported && !is_zero_discount_noise(d)
    });
    if deals.len() > limit {
        deals.truncate(limit);
    }

    if deals.is_empty() {
        warnings.push(format!(
            "No active deals found for '{trimmed}' across checked sources; try broader keywords or a different --category/--region."
        ));
    }

    let official_offer_urls = query
        .merchant_domain
        .as_deref()
        .map(build_official_offer_urls)
        .unwrap_or_default();

    let reddit_subreddits = deals_subreddits(query.category)
        .into_iter()
        .map(str::to_string)
        .collect();

    Ok(DealsReport {
        query: query.query,
        category: query.category,
        region: query.region,
        deals,
        official_offer_urls,
        reddit_subreddits,
        blocked_count,
        warnings,
    })
}

fn opt_str(val: &Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extract_normalized_host(host_or_url: &str) -> Option<String> {
    let trimmed = host_or_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(parsed) = Url::parse(trimmed) {
        return parsed
            .host_str()
            .map(|h| h.trim_end_matches('.').to_ascii_lowercase());
    }
    if trimmed.contains(' ') {
        return None;
    }
    let candidate = format!("https://{trimmed}");
    Url::parse(&candidate).ok().and_then(|u| {
        u.host_str()
            .map(|h| h.trim_end_matches('.').to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    const CHEAPSHARK_FIXTURE: &str = r#"[
        {
            "title": "Hollow Knight",
            "dealID": "abc123XYZ",
            "storeID": "1",
            "salePrice": "7.49",
            "normalPrice": "14.99",
            "savings": "50.03",
            "isOnSale": "1",
            "lastChange": 1700000000
        },
        {
            "title": "Expired Bundle",
            "dealID": "exp456",
            "storeID": "7",
            "salePrice": "19.99",
            "normalPrice": "19.99",
            "savings": "0.00",
            "isOnSale": "0"
        }
    ]"#;

    const OZBARGAIN_RSS_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
    <rss version="2.0"><channel>
        <item>
            <title>Mechanical Keyboard 40% Off at Keychron</title>
            <link>https://www.ozbargain.com.au/node/123456</link>
            <description><![CDATA[<p>Great price on K2 wireless mechanical keyboard.</p>]]></description>
            <pubDate>Mon, 21 Dec 2026 10:00:00 +1100</pubDate>
        </item>
        <item>
            <title>[Expired] Spam Coupon Aggregator Offer</title>
            <link>https://www.retailmenot.com/view/example.com</link>
            <description>Fake promo code spam.</description>
        </item>
        <item>
            <title>[Expired] Old Laptop Deal</title>
            <link>https://www.ozbargain.com.au/node/999999</link>
            <description>Out of stock laptop.</description>
        </item>
    </channel></rss>"#;

    const DEALNEWS_RSS_FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
    <rss version="2.0"><channel>
        <item>
            <title>USB-C Hub $14 Free Shipping</title>
            <link>https://www.dealnews.com/USB-C-Hub-deal/98765.html</link>
            <description>7-in-1 aluminum hub deal.</description>
            <pubDate>Mon, 21 Dec 2026 09:00:00 EST</pubDate>
        </item>
    </channel></rss>"#;

    #[test]
    fn coupon_farm_blocklist_blocks_farms_and_allows_community_rss() {
        for blocked in [
            "retailmenot.com",
            "https://www.retailmenot.com/view/nike.com",
            "https://honey.com/shop",
            "joinhoney.com",
            "https://couponfollow.com/site/amazon.com",
            "coupons.com",
            "https://www.groupon.com/coupons/test",
            "dontpayfull.com",
            "worthepenny.com",
            "knoji.com",
            "tenereteam.com",
            "couponbirds.com",
            "hotdeals.com",
            "https://www.grabon.in/amazon-coupons/",
            "coupondunia.in",
            "desidime.com",
        ] {
            assert!(
                is_blocked_coupon_farm(blocked),
                "expected coupon farm blocked: {blocked}"
            );
        }

        for allowed in [
            "https://www.ozbargain.com.au/deals/feed",
            "https://www.dealnews.com/some-deal/123.html",
            "https://www.cheapshark.com/redirect?dealID=abc",
            "https://store.steampowered.com/app/123",
        ] {
            assert!(
                !is_blocked_coupon_farm(allowed),
                "expected genuine deal source allowed: {allowed}"
            );
        }
    }

    #[test]
    fn parses_cheapshark_and_preserves_redirect_links() {
        let deals = parse_cheapshark_deals(CHEAPSHARK_FIXTURE, 10);
        assert_eq!(deals.len(), 2);
        assert_eq!(deals[0].title, "Hollow Knight");
        assert_eq!(
            deals[0].source_url,
            "https://www.cheapshark.com/redirect?dealID=abc123XYZ"
        );
        assert_eq!(deals[0].verified_status, VerifiedStatus::CommunityReported);
        assert!(deals[0].discount_summary.contains("-50%"));
        assert_eq!(deals[0].disclaimer, DEAL_DISCLAIMER);
        assert_eq!(deals[1].verified_status, VerifiedStatus::ExpiredReported);
    }

    #[test]
    fn parses_community_rss_and_counts_blocked_coupon_farms() {
        let (deals, blocked) = parse_community_deal_rss(
            OZBARGAIN_RSS_FIXTURE,
            "OzBargain",
            Some("AU"),
            Some("AUD"),
            "",
            DealCategory::Tech,
            10,
        );
        assert_eq!(blocked, 1);
        assert_eq!(deals.len(), 2);
        assert_eq!(deals[0].verified_status, VerifiedStatus::CommunityReported);
        assert_eq!(deals[1].verified_status, VerifiedStatus::ExpiredReported);
        assert_eq!(deals[0].region.as_deref(), Some("AU"));
        assert_eq!(deals[0].currency.as_deref(), Some("AUD"));
    }

    #[test]
    fn builds_official_offer_urls_and_rejects_coupon_farms() {
        let urls = build_official_offer_urls("https://www.apple.com/store");
        assert_eq!(
            urls,
            vec![
                "https://apple.com/deals",
                "https://apple.com/offers",
                "https://apple.com/student-discount",
                "https://apple.com/sales",
            ]
        );
        assert!(build_official_offer_urls("retailmenot.com").is_empty());
        assert!(build_official_offer_urls("not-a-domain").is_empty());
    }

    #[tokio::test]
    async fn search_deals_aggregates_sources_and_maps_subreddits() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("cheapshark.com", CHEAPSHARK_FIXTURE)
                .with_xml("ozbargain.com.au", OZBARGAIN_RSS_FIXTURE)
                .with_xml("dealnews.com", DEALNEWS_RSS_FIXTURE),
        );
        let report = search_deals(
            mock.clone(),
            DealsQuery::new("", DealCategory::General)
                .with_merchant_domain("keychron.com")
                .with_limit(10),
        )
        .await
        .expect("deals");

        assert_eq!(report.blocked_count, 1);
        assert_eq!(report.deals.len(), 3);
        assert!(
            report
                .deals
                .iter()
                .all(|d| d.verified_status != VerifiedStatus::ExpiredReported)
        );
        assert_eq!(report.official_offer_urls.len(), 4);
        assert!(report.reddit_subreddits.contains(&"deals".to_string()));
        assert!(deals_subreddits(DealCategory::Games).contains(&"GameDeals"));
        assert!(deals_subreddits(DealCategory::Tech).contains(&"buildapcsales"));
        mock.assert_no_fallbacks();
    }

    #[tokio::test]
    async fn hardware_query_skips_cheapshark_and_empty_deals_emit_warning() {
        assert!(is_non_gaming_hardware_query("mechanical keyboard"));
        assert!(is_non_gaming_hardware_query("gaming laptop"));
        assert!(!is_non_gaming_hardware_query("hollow knight"));

        let mock = Arc::new(
            MockFetcher::new()
                .with_xml("ozbargain.com.au", OZBARGAIN_RSS_FIXTURE)
                .with_xml("dealnews.com", DEALNEWS_RSS_FIXTURE),
        );
        let report = search_deals(
            mock.clone(),
            DealsQuery::new("mechanical keyboard", DealCategory::General).with_limit(10),
        )
        .await
        .expect("hardware deals");
        assert!(
            report
                .deals
                .iter()
                .all(|d| d.category != DealCategory::Games),
            "CheapShark game deals leaked into hardware query"
        );
        assert_eq!(report.deals.len(), 1);
        assert!(report.deals[0].title.contains("Mechanical Keyboard"));

        let empty = search_deals(
            mock.clone(),
            DealsQuery::new("nonexistent quantum toaster", DealCategory::General).with_limit(10),
        )
        .await
        .expect("empty deals");
        assert!(empty.deals.is_empty());
        assert!(
            empty
                .warnings
                .iter()
                .any(|w| w.contains("No active deals found")),
            "expected empty deals diagnostic warning, got: {:?}",
            empty.warnings
        );
        mock.assert_no_fallbacks();
    }

    #[test]
    fn filter_deals_by_max_price_filters_parsed_sale_prices() {
        let mk = |title: &str, discount_summary: &str| DealItem {
            title: title.to_string(),
            merchant: "Test".to_string(),
            code: None,
            discount_summary: discount_summary.to_string(),
            category: DealCategory::General,
            region: None,
            currency: Some("USD".to_string()),
            conditions: None,
            source_url: "https://www.dealnews.com/deal/1.html".to_string(),
            posted_at: None,
            expires_at: None,
            verified_status: VerifiedStatus::CommunityReported,
            disclaimer: DEAL_DISCLAIMER.to_string(),
        };
        let filtered = filter_deals_by_max_price(
            vec![
                mk("Game A", "-50% ($7.49 vs $14.99)"),
                mk("Hub B", "USB-C Hub $14 Free Shipping"),
                mk("Monitor C", "-20% ($199.99 vs $249.99)"),
                mk("No Price D", "Free shipping sitewide"),
            ],
            20.0,
        );
        let titles: Vec<&str> = filtered.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(titles, vec!["Game A", "Hub B"]);
        assert!(filter_deals_by_max_price(filtered, f64::NAN).is_empty());
    }

    #[test]
    fn coupon_farm_and_max_price_boundary_guards() {
        for blocked in [
            "HTTPS://SUB.RETAILMENOT.COM.:443/view/example.com",
            "www.SIMPLYCODES.com",
            "promo.dealspotr.com",
        ] {
            assert!(
                is_blocked_coupon_farm(blocked),
                "expected edge-case coupon farm blocked: {blocked}"
            );
        }
        assert!(!is_blocked_coupon_farm("https://myhoney.example.com/deals"));
        assert!(!is_blocked_coupon_farm(""));

        let mk = |title: &str, discount_summary: &str| DealItem {
            title: title.to_string(),
            merchant: "Test".to_string(),
            code: None,
            discount_summary: discount_summary.to_string(),
            category: DealCategory::General,
            region: None,
            currency: Some("USD".to_string()),
            conditions: None,
            source_url: "https://www.dealnews.com/deal/2.html".to_string(),
            posted_at: None,
            expires_at: None,
            verified_status: VerifiedStatus::CommunityReported,
            disclaimer: DEAL_DISCLAIMER.to_string(),
        };
        let sample = vec![mk("Cable $0.00 Free", "Clearance"), mk("Dock", "$25.00")];
        assert!(filter_deals_by_max_price(sample.clone(), -1.0).is_empty());
        assert!(filter_deals_by_max_price(sample.clone(), f64::INFINITY).is_empty());
        let zero = filter_deals_by_max_price(sample, 0.0);
        assert_eq!(zero.len(), 1);
        assert_eq!(zero[0].title, "Cable $0.00 Free");
    }
}
