#![forbid(unsafe_code)]
//! Live/cached startup credits loader backed by `https://startupcredits.fyi/deals.json`.
//!
//! Performs a polite single static fetch cached for 24 hours in [`bs_core::cache::FileCache`],
//! falling back gracefully to embedded `category == "startups"` items when offline.
//! Distinguishes `$0` self-serve credits from accelerator/VC-gated partner tiers and
//! computes total `"stack worth"` sums in USD.

use std::time::Duration;

use bs_core::cache::FileCache;
use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use serde::{Deserialize, Serialize};

use super::load_free_tier_catalog;

/// Official public static JSON endpoint for Startup Credits.
pub const STARTUP_CREDITS_URL: &str = "https://startupcredits.fyi/deals.json";

/// File cache key for cached `deals.json` entries.
pub const STARTUP_CREDITS_CACHE_KEY: &str = "startup_credits:deals_json:v1";

/// 24-hour TTL for `startupcredits.fyi/deals.json`.
pub const STARTUP_CREDITS_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// Mandatory CC BY 4.0 attribution line for Startup Credits data.
pub const STARTUP_CREDITS_ATTRIBUTION: &str =
    "Source: Startup Credits (curated startup credits catalog) — CC BY 4.0";

/// Access gate classification for startup credit programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditAccessTier {
    /// `$0` self-serve credits open to bootstrapped/independent founders.
    SelfServe,
    /// Requires accelerator, incubator, VC, or partner affiliation.
    GatedPartner,
}

impl CreditAccessTier {
    /// Returns the canonical lowercase slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SelfServe => "self_serve",
            Self::GatedPartner => "gated_partner",
        }
    }
}

/// Normalized startup credit deal entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupCreditDeal {
    /// Provider or deal name.
    pub name: String,
    /// Credit category/subcategory (e.g. `cloud`, `ai`, `database`, `analytics`).
    pub category: String,
    /// Short description.
    pub description: String,
    /// Official application or deal URL.
    pub url: String,
    /// Human-readable credit or limit label (e.g. `"Up to $100,000"`).
    pub value_label: String,
    /// Parsed estimated USD value for `"stack worth"` totals.
    pub value_usd: Option<u64>,
    /// Eligibility notes.
    pub eligibility: String,
    /// Whether the tier is `$0` self-serve or accelerator/VC-gated partner.
    pub access_tier: CreditAccessTier,
    /// Source attribution string.
    pub attribution: String,
}

/// Aggregated report with tier separation, `"stack worth"` totals, and attribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupCreditsReport {
    /// Normalized credit deals.
    pub deals: Vec<StartupCreditDeal>,
    /// Count of `$0` self-serve credit deals.
    pub self_serve_count: usize,
    /// Count of accelerator/VC-gated partner credit deals.
    pub gated_partner_count: usize,
    /// Sum of parsed USD values across self-serve deals.
    pub self_serve_worth_usd: u64,
    /// Sum of parsed USD values across gated partner deals.
    pub gated_partner_worth_usd: u64,
    /// Total `"stack worth"` across all deals with parseable USD values.
    pub total_stack_worth_usd: u64,
    /// Whether deals were served from the 24h `FileCache`.
    pub from_cache: bool,
    /// Whether offline fallback to embedded `free_tiers.json` was used.
    pub offline_fallback: bool,
    /// Mandatory attribution string.
    pub attribution: String,
}

/// Fetches `startupcredits.fyi/deals.json` politely with 24h `FileCache` and graceful offline fallback.
pub async fn fetch_startup_credits(
    fetcher: &dyn Fetcher,
    cache: &FileCache,
) -> StartupCreditsReport {
    if let Some(cached) = cache.get_with_ttl::<Vec<StartupCreditDeal>>(
        STARTUP_CREDITS_CACHE_KEY,
        STARTUP_CREDITS_CACHE_TTL,
    ) && !cached.is_empty()
    {
        return summarize_startup_credits(cached, true, false);
    }

    let mut req = FetchRequest::get(STARTUP_CREDITS_URL);
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.stealthy_headers = false;
    req.negotiate_markdown = false;
    req.impersonate = ImpersonateProfile::None;
    req.max_bytes = 4 * 1024 * 1024;
    req.headers.push((
        "Accept".to_string(),
        "application/json, */*;q=0.8".to_string(),
    ));
    req.headers.push((
        "User-Agent".to_string(),
        concat!(
            "beast-search/",
            env!("CARGO_PKG_VERSION"),
            " (startup-credits-client)"
        )
        .to_string(),
    ));

    if let Ok(resp) = fetcher.fetch(req).await
        && resp.status >= 200
        && resp.status < 300
        && let Ok(deals) = parse_startup_credits_json(&resp.body)
        && !deals.is_empty()
    {
        cache.set(STARTUP_CREDITS_CACHE_KEY, &deals, STARTUP_CREDITS_CACHE_TTL);
        return summarize_startup_credits(deals, false, false);
    }

    summarize_startup_credits(embedded_startup_credit_fallback(), false, true)
}

/// Defensively parses `startupcredits.fyi/deals.json` bytes into normalized deals.
pub fn parse_startup_credits_json(
    bytes: &[u8],
) -> Result<Vec<StartupCreditDeal>, serde_json::Error> {
    let val: serde_json::Value = serde_json::from_slice(bytes)?;
    let arr = val
        .as_array()
        .or_else(|| val.get("deals").and_then(serde_json::Value::as_array))
        .or_else(|| val.get("items").and_then(serde_json::Value::as_array))
        .or_else(|| val.get("programs").and_then(serde_json::Value::as_array));
    let Some(arr) = arr else {
        return Ok(Vec::new());
    };

    let deals = arr
        .iter()
        .filter_map(|item| {
            let name = first_str(item, &["name", "provider", "company", "title"])?;
            let description =
                first_str(item, &["description", "summary", "details"]).unwrap_or_default();
            let url = first_str(item, &["url", "apply_url", "applyUrl", "link", "website"])
                .unwrap_or_else(|| "https://startupcredits.fyi/".to_string());
            let category = first_str(item, &["category", "subcategory", "type"])
                .unwrap_or_else(|| "cloud".to_string());
            let value_label = first_str(
                item,
                &[
                    "value",
                    "amount",
                    "maxValue",
                    "credit_amount",
                    "credits",
                    "limits",
                ],
            )
            .unwrap_or_default();
            let eligibility =
                first_str(item, &["eligibility", "requirements", "terms", "criteria"])
                    .unwrap_or_default();
            let explicit_gated = item
                .get("requires_partner")
                .or_else(|| item.get("gated"))
                .or_else(|| item.get("vc_required"))
                .and_then(serde_json::Value::as_bool);
            let access_tier = match explicit_gated {
                Some(true) => CreditAccessTier::GatedPartner,
                Some(false) => CreditAccessTier::SelfServe,
                None => classify_access_tier(&name, &eligibility, &description, &value_label),
            };
            let value_usd = item
                .get("value_usd")
                .or_else(|| item.get("valueUsd"))
                .and_then(serde_json::Value::as_u64)
                .or_else(|| parse_usd_value(&value_label))
                .or_else(|| parse_usd_value(&description));

            Some(StartupCreditDeal {
                name,
                category,
                description,
                url,
                value_label,
                value_usd,
                eligibility,
                access_tier,
                attribution: STARTUP_CREDITS_ATTRIBUTION.to_string(),
            })
        })
        .collect();

    Ok(deals)
}

/// Returns embedded `category == "startups"` items converted into [`StartupCreditDeal`] entries
/// for graceful offline fallback.
#[must_use]
pub fn embedded_startup_credit_fallback() -> Vec<StartupCreditDeal> {
    let catalog = load_free_tier_catalog();
    catalog
        .items
        .iter()
        .filter(|i| i.category.eq_ignore_ascii_case("startups"))
        .map(|i| {
            let access_tier =
                classify_access_tier(&i.name, &i.eligibility, &i.description, &i.limits);
            let value_usd = parse_usd_value(&i.limits).or_else(|| parse_usd_value(&i.description));
            StartupCreditDeal {
                name: i.name.clone(),
                category: i.subcategory.clone(),
                description: i.description.clone(),
                url: i.url.clone(),
                value_label: i.limits.clone(),
                value_usd,
                eligibility: i.eligibility.clone(),
                access_tier,
                attribution: STARTUP_CREDITS_ATTRIBUTION.to_string(),
            }
        })
        .collect()
}

/// Summarizes deals into self-serve vs gated-partner counts and `"stack worth"` totals.
#[must_use]
pub fn summarize_startup_credits(
    deals: Vec<StartupCreditDeal>,
    from_cache: bool,
    offline_fallback: bool,
) -> StartupCreditsReport {
    let mut self_serve_count = 0usize;
    let mut gated_partner_count = 0usize;
    let mut self_serve_worth_usd = 0u64;
    let mut gated_partner_worth_usd = 0u64;

    for deal in &deals {
        let amt = deal.value_usd.unwrap_or(0);
        match deal.access_tier {
            CreditAccessTier::SelfServe => {
                self_serve_count += 1;
                self_serve_worth_usd = self_serve_worth_usd.saturating_add(amt);
            }
            CreditAccessTier::GatedPartner => {
                gated_partner_count += 1;
                gated_partner_worth_usd = gated_partner_worth_usd.saturating_add(amt);
            }
        }
    }

    StartupCreditsReport {
        deals,
        self_serve_count,
        gated_partner_count,
        self_serve_worth_usd,
        gated_partner_worth_usd,
        total_stack_worth_usd: self_serve_worth_usd.saturating_add(gated_partner_worth_usd),
        from_cache,
        offline_fallback,
        attribution: STARTUP_CREDITS_ATTRIBUTION.to_string(),
    }
}

/// Filters a [`StartupCreditsReport`] by access tier and optional free-text query.
#[must_use]
pub fn filter_startup_credits(
    report: &StartupCreditsReport,
    access_tier: Option<CreditAccessTier>,
    query: Option<&str>,
) -> StartupCreditsReport {
    let needle = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let filtered: Vec<StartupCreditDeal> = report
        .deals
        .iter()
        .filter(|d| {
            if let Some(tier) = access_tier
                && d.access_tier != tier
            {
                return false;
            }
            if let Some(ref n) = needle {
                let hay = format!(
                    "{} {} {} {} {}",
                    d.name, d.category, d.description, d.value_label, d.eligibility
                )
                .to_ascii_lowercase();
                if !hay.contains(n) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    summarize_startup_credits(filtered, report.from_cache, report.offline_fallback)
}

/// Classifies a credit program as `$0` self-serve vs accelerator/VC-gated partner tier.
#[must_use]
pub fn classify_access_tier(
    name: &str,
    eligibility: &str,
    description: &str,
    limits: &str,
) -> CreditAccessTier {
    let hay = format!("{name} {eligibility} {description} {limits}").to_ascii_lowercase();
    const GATED_KEYWORDS: &[&str] = &[
        "accelerator",
        "incubator",
        "yc ",
        "y combinator",
        "techstars",
        "vc-backed",
        "vc backed",
        "venture backed",
        "venture-backed",
        "partner",
        "portfolio",
        "series a",
        "series b",
        "investor",
        "affiliated",
        "invite-only",
        "invite only",
        "cohort",
    ];
    if GATED_KEYWORDS.iter().any(|kw| hay.contains(kw)) {
        CreditAccessTier::GatedPartner
    } else {
        CreditAccessTier::SelfServe
    }
}

/// Parses the largest USD amount mentioned in a credit string (e.g. `"Up to $100,000"`, `"$5k"`, `"$1M"`).
#[must_use]
pub fn parse_usd_value(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    let mut best: Option<u64> = None;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'$' {
            i += 1;
            let mut num = String::new();
            while i < bytes.len()
                && (bytes[i].is_ascii_digit() || bytes[i] == b',' || bytes[i] == b'.')
            {
                if bytes[i] != b',' {
                    num.push(bytes[i] as char);
                }
                i += 1;
            }
            if !num.is_empty()
                && let Ok(val) = num.parse::<f64>()
            {
                let mult = match bytes.get(i).copied() {
                    Some(b'k' | b'K') => 1_000.0,
                    Some(b'm' | b'M') => 1_000_000.0,
                    _ => 1.0,
                };
                let usd = (val * mult).round();
                if usd.is_finite() && usd >= 0.0 {
                    let candidate = usd as u64;
                    best = Some(best.map_or(candidate, |prev| prev.max(candidate)));
                }
            }
            continue;
        }
        i += 1;
    }

    best
}

fn first_str(obj: &serde_json::Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(v) = obj.get(*key).and_then(serde_json::Value::as_str) {
            let t = v.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::error::Result as CoreResult;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct StaticFetcher {
        status: u16,
        body: &'static str,
        calls: AtomicUsize,
    }

    #[async_trait]
    impl Fetcher for StaticFetcher {
        async fn fetch(&self, request: FetchRequest) -> CoreResult<FetchResponse> {
            assert!(!request.allow_fallbacks);
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(FetchResponse {
                url: request.url,
                status: self.status,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(self.body.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[test]
    fn parses_usd_amounts_and_classifies_tiers() {
        assert_eq!(
            parse_usd_value("Up to $100,000 in cloud credits"),
            Some(100_000)
        );
        assert_eq!(parse_usd_value("$5k credits"), Some(5_000));
        assert_eq!(parse_usd_value("$1.5M compute"), Some(1_500_000));
        assert_eq!(parse_usd_value("No cash value"), None);

        assert_eq!(
            classify_access_tier("Cloudflare", "All early startups", "Free tier", "$0"),
            CreditAccessTier::SelfServe
        );
        assert_eq!(
            classify_access_tier(
                "AWS Activate Portfolio",
                "YC or VC-backed partner startups",
                "Credits",
                "$100,000"
            ),
            CreditAccessTier::GatedPartner
        );
    }

    #[tokio::test]
    async fn fetches_caches_and_falls_back_gracefully() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cache = FileCache::with_dir(dir.path());
        let fetcher = StaticFetcher {
            status: 200,
            body: r#"{"deals":[
                {"name":"Acme Cloud","category":"cloud","value":"$5,000","url":"https://acme.example","eligibility":"Open to all bootstrapped startups"},
                {"name":"BigCloud VC Tier","category":"cloud","value":"$100,000","url":"https://bigcloud.example","eligibility":"Partner VC or accelerator backed"}
            ]}"#,
            calls: AtomicUsize::new(0),
        };

        let r1 = fetch_startup_credits(&fetcher, &cache).await;
        assert!(!r1.from_cache);
        assert!(!r1.offline_fallback);
        assert_eq!(r1.self_serve_count, 1);
        assert_eq!(r1.gated_partner_count, 1);
        assert_eq!(r1.self_serve_worth_usd, 5_000);
        assert_eq!(r1.gated_partner_worth_usd, 100_000);
        assert_eq!(r1.total_stack_worth_usd, 105_000);
        assert!(r1.attribution.contains("CC BY 4.0"));
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        // Second call hits 24h FileCache
        let r2 = fetch_startup_credits(&fetcher, &cache).await;
        assert!(r2.from_cache);
        assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

        // Offline fallback on empty cache + HTTP 503
        let dir2 = tempfile::tempdir().expect("tempdir2");
        let cache2 = FileCache::with_dir(dir2.path());
        let failing = StaticFetcher {
            status: 503,
            body: "unavailable",
            calls: AtomicUsize::new(0),
        };
        let r3 = fetch_startup_credits(&failing, &cache2).await;
        assert!(r3.offline_fallback);
        assert!(!r3.deals.is_empty());
        assert!(r3.attribution.contains("CC BY 4.0"));
    }
}
