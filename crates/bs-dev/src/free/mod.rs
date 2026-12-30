//! Curated free tiers and credit programs (`bs free`).

pub mod free_llm;
pub mod startup_credits;

use std::path::Path;
use std::sync::OnceLock;

use bs_core::overlay::{OverlayDiagnostic, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use serde::{Deserialize, Serialize};

pub use free_llm::{
    AWESOME_FREE_LLM_APIS_URL, CURATED_FREE_LLM_APIS, FreeLlmProvider, curated_free_llm_apis,
    filter_free_llm_apis,
};

pub use startup_credits::{
    CreditAccessTier, STARTUP_CREDITS_ATTRIBUTION, STARTUP_CREDITS_CACHE_KEY,
    STARTUP_CREDITS_CACHE_TTL, STARTUP_CREDITS_URL, StartupCreditDeal, StartupCreditsReport,
    classify_access_tier, embedded_startup_credit_fallback, fetch_startup_credits,
    filter_startup_credits, parse_startup_credits_json, parse_usd_value, summarize_startup_credits,
};

const FREE_TIERS_JSON: &str = include_str!("../../data/free_tiers.json");

static FREE_CATALOG: OnceLock<FreeTierCatalog> = OnceLock::new();

/// Embedded free-tier directory backing `bs free`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierCatalog {
    /// Data version.
    pub version: String,
    /// Available top-level categories (`dev`, `students`, `startups`, `opensource`, `designers`).
    pub categories: Vec<String>,
    /// Curated free-tier programs.
    pub items: Vec<FreeTierItem>,
}

/// Top-level free-tier category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FreeTierCategory {
    /// Free tiers for developers.
    Dev,
    /// Student packs, IDEs, and education credits.
    Students,
    /// Startup cloud and tooling credit programs.
    Startups,
    /// Free hosting, CI, monitoring, docs, and security for open source.
    Opensource,
    /// Free design, typography, media, and creator tools.
    Designers,
}

impl FreeTierCategory {
    /// Returns the canonical lowercase category slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Students => "students",
            Self::Startups => "startups",
            Self::Opensource => "opensource",
            Self::Designers => "designers",
        }
    }
}

/// A single free tier or credit program entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierItem {
    /// Stable identifier (`<category>:<slug>`).
    pub id: String,
    /// Program or product name.
    pub name: String,
    /// Top-level category slug.
    #[serde(default)]
    pub category: String,
    /// Functional subcategory (e.g. `hosting`, `database`, `cloud`, `ui-design`).
    #[serde(default)]
    pub subcategory: String,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Official program or pricing URL.
    pub url: String,
    /// Key free limits or credit amount.
    #[serde(default)]
    pub limits: String,
    /// Eligibility criteria.
    #[serde(default)]
    pub eligibility: String,
}

impl OverlayEntry for FreeTierItem {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        vec![self.url.as_str()]
    }
}

/// Search and filter parameters for `bs free`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierSearchRequest {
    /// Free-text query matched against name, description, subcategory, and limits.
    pub query: Option<String>,
    /// Optional category filter (`dev`, `students`, `startups`, `opensource`, `designers`).
    pub category: Option<String>,
    /// Optional subcategory filter.
    pub subcategory: Option<String>,
    /// Maximum results to return (default 50 when 0).
    pub limit: usize,
}

impl FreeTierSearchRequest {
    /// Creates a search request filtered by an optional query.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            limit: 50,
            ..Default::default()
        }
    }
}

/// Result set returned by [`search_free_tiers`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierSearchResult {
    /// Total matching items before truncation.
    pub total_matches: usize,
    /// Returned free-tier entries.
    pub items: Vec<FreeTierItem>,
}

/// Loads the embedded [`FreeTierCatalog`] merged with an optional `free.toml` / `free.json` overlay directory.
#[must_use]
#[optimize(size)]
pub fn load_free_tier_catalog_from_dir(
    dir: Option<&Path>,
) -> (FreeTierCatalog, Vec<OverlayDiagnostic>) {
    let mut catalog: FreeTierCatalog =
        serde_json::from_str(FREE_TIERS_JSON).expect("embedded free_tiers.json must be valid JSON");
    let Some(dir) = dir else {
        return (catalog, Vec::new());
    };
    let overlay = load_overlay_dir(dir, "free", "items", catalog.items);
    catalog.items = overlay.items;
    (catalog, overlay.diagnostics)
}

/// Lazily loads and returns the embedded [`FreeTierCatalog`] merged with `free.toml` / `free.json` overlays.
#[must_use]
pub fn load_free_tier_catalog() -> &'static FreeTierCatalog {
    FREE_CATALOG.get_or_init(|| load_free_tier_catalog_from_dir(resolve_sources_dir().as_deref()).0)
}

/// Searches and filters the embedded free-tier catalog.
#[must_use]
pub fn search_free_tiers(req: &FreeTierSearchRequest) -> FreeTierSearchResult {
    let catalog = load_free_tier_catalog();
    let tokens: Vec<String> = req
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.to_ascii_lowercase()
                .split_whitespace()
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let cat = req
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let sub = req
        .subcategory
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);

    let mut matched: Vec<FreeTierItem> = catalog
        .items
        .iter()
        .filter(|item| {
            if let Some(ref c) = cat
                && !item.category.eq_ignore_ascii_case(c)
            {
                return false;
            }
            if let Some(ref s) = sub
                && !item.subcategory.to_ascii_lowercase().contains(s)
            {
                return false;
            }
            if !tokens.is_empty() {
                let hay = format!(
                    "{} {} {} {} {}",
                    item.name, item.category, item.subcategory, item.description, item.limits
                )
                .to_ascii_lowercase();
                if !tokens.iter().all(|tok| hay.contains(tok.as_str())) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let total_matches = matched.len();
    let limit = if req.limit == 0 { 50 } else { req.limit };
    matched.truncate(limit);

    FreeTierSearchResult {
        total_matches,
        items: matched,
    }
}

/// Returns the 5 supported top-level free-tier category slugs.
#[must_use]
pub fn list_free_tier_categories() -> Vec<String> {
    load_free_tier_catalog().categories.clone()
}

/// Single slot in a cohesive `$0` starter stack recommendation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackSlot {
    pub role: String,
    pub provider: String,
    pub limits: String,
    pub egress: String,
    pub card_required: bool,
    pub oss_status: String,
    pub url: String,
}

/// Cohesive `$0` starter stack recommendation (`bs free --stack`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackRecommendation {
    pub name: String,
    pub use_case: String,
    pub monthly_cost: String,
    pub summary: String,
    pub slots: Vec<StackSlot>,
}

/// Side-by-side comparison row for free-tier providers (`bs free --compare`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeTierComparisonRow {
    pub name: String,
    pub category: String,
    pub subcategory: String,
    pub limits: String,
    pub egress: String,
    pub card_required: String,
    pub oss_status: String,
    pub url: String,
}

/// Recommends a cohesive `$0` starter stack for common app shapes.
#[must_use]
pub fn recommend_free_stack(use_case: &str) -> StackRecommendation {
    let key = use_case.trim().to_ascii_lowercase();
    if key.contains("static") || key.contains("doc") || key.contains("blog") {
        return StackRecommendation {
            name: "Zero-Cost Static & Docs Stack".to_string(),
            use_case: "static-docs".to_string(),
            monthly_cost: "$0/mo".to_string(),
            summary: "Global edge hosting, automated builds, analytics, and fonts with zero credit card required.".to_string(),
            slots: vec![
                StackSlot { role: "Hosting & CDN".into(), provider: "Cloudflare Pages".into(), limits: "Unlimited requests, 500 builds/mo".into(), egress: "Unlimited".into(), card_required: false, oss_status: "Proprietary".into(), url: "https://pages.cloudflare.com/".into() },
                StackSlot { role: "Repository & CI".into(), provider: "GitHub Free".into(), limits: "Unlimited repos, 2,000 CI min/mo".into(), egress: "Unlimited".into(), card_required: false, oss_status: "Proprietary".into(), url: "https://github.com/pricing".into() },
                StackSlot { role: "Analytics".into(), provider: "Umami Cloud / Self-hosted".into(), limits: "10k events/mo cloud or unlimited OSS".into(), egress: "N/A".into(), card_required: false, oss_status: "MIT".into(), url: "https://umami.is/".into() },
                StackSlot { role: "Typography".into(), provider: "Fontshare / Google Fonts".into(), limits: "Unlimited commercial use".into(), egress: "CDN included".into(), card_required: false, oss_status: "OFL / Free".into(), url: "https://www.fontshare.com/".into() },
            ],
        };
    }

    if key.contains("api") || key.contains("backend") || key.contains("rust") || key.contains("go")
    {
        return StackRecommendation {
            name: "Zero-Cost Backend API Stack".to_string(),
            use_case: "api-backend".to_string(),
            monthly_cost: "$0/mo".to_string(),
            summary: "Serverless compute, Postgres, Redis cache, and error tracking with predictable free quotas.".to_string(),
            slots: vec![
                StackSlot { role: "API Compute".into(), provider: "Cloudflare Workers".into(), limits: "100k req/day".into(), egress: "Included".into(), card_required: false, oss_status: "workerd (Apache-2.0)".into(), url: "https://workers.cloudflare.com/".into() },
                StackSlot { role: "Postgres DB".into(), provider: "Neon".into(), limits: "0.5 GiB storage, autosuspend".into(), egress: "5 GiB/mo".into(), card_required: false, oss_status: "Apache-2.0".into(), url: "https://neon.tech/pricing".into() },
                StackSlot { role: "Cache / Rate Limit".into(), provider: "Upstash Redis".into(), limits: "10k commands/day".into(), egress: "200 MB/mo".into(), card_required: false, oss_status: "Managed Redis".into(), url: "https://upstash.com/pricing".into() },
                StackSlot { role: "Error Tracking".into(), provider: "Sentry Developer".into(), limits: "5k errors/mo".into(), egress: "N/A".into(), card_required: false, oss_status: "FSL / Self-hostable".into(), url: "https://sentry.io/pricing/".into() },
            ],
        };
    }

    if key.contains("ai") || key.contains("ml") || key.contains("llm") {
        return StackRecommendation {
            name: "Zero-Cost AI / ML Prototype Stack".to_string(),
            use_case: "ai-ml".to_string(),
            monthly_cost: "$0/mo".to_string(),
            summary: "Local/open-weights inference, vector storage, and notebook compute without billing risk.".to_string(),
            slots: vec![
                StackSlot { role: "Model Hub & Spaces".into(), provider: "Hugging Face".into(), limits: "Free CPU Spaces & model hosting".into(), egress: "Fair use".into(), card_required: false, oss_status: "Apache-2.0 SDKs".into(), url: "https://huggingface.co/pricing".into() },
                StackSlot { role: "Notebooks / GPU".into(), provider: "Kaggle / Google Colab".into(), limits: "30h/wk GPU quota (Kaggle)".into(), egress: "Fair use".into(), card_required: false, oss_status: "Proprietary".into(), url: "https://www.kaggle.com/".into() },
                StackSlot { role: "Vector DB".into(), provider: "Qdrant Free / Local".into(), limits: "1 GB cluster cloud or unlimited local".into(), egress: "Included".into(), card_required: false, oss_status: "Apache-2.0".into(), url: "https://qdrant.tech/pricing/".into() },
                StackSlot { role: "App Frontend".into(), provider: "Vercel Hobby".into(), limits: "100 GB bandwidth/mo".into(), egress: "100 GB/mo".into(), card_required: false, oss_status: "Next.js (MIT)".into(), url: "https://vercel.com/pricing".into() },
            ],
        };
    }

    if key.contains("startup") || key.contains("credit") {
        let report = summarize_startup_credits(embedded_startup_credit_fallback(), false, true);
        let slots: Vec<StackSlot> = report
            .deals
            .iter()
            .take(6)
            .map(|d| StackSlot {
                role: match d.access_tier {
                    CreditAccessTier::SelfServe => format!("{} ($0 self-serve)", d.category),
                    CreditAccessTier::GatedPartner => format!("{} (partner-gated)", d.category),
                },
                provider: d.name.clone(),
                limits: d.value_label.clone(),
                egress: "See provider".into(),
                card_required: d.access_tier == CreditAccessTier::GatedPartner,
                oss_status: d.access_tier.as_str().to_string(),
                url: d.url.clone(),
            })
            .collect();
        return StackRecommendation {
            name: "Startup Credits Stack ($0 Self-Serve vs Partner-Gated)".to_string(),
            use_case: "startups".to_string(),
            monthly_cost: "$0/mo (credit-backed)".to_string(),
            summary: format!(
                "Est. stack worth: ${} (${} self-serve across {} deals, ${} partner-gated across {} deals). {}",
                report.total_stack_worth_usd,
                report.self_serve_worth_usd,
                report.self_serve_count,
                report.gated_partner_worth_usd,
                report.gated_partner_count,
                STARTUP_CREDITS_ATTRIBUTION
            ),
            slots,
        };
    }

    // Default: cohesive SaaS starter stack.
    StackRecommendation {
        name: "Zero-Cost SaaS Starter Stack".to_string(),
        use_case: if key.is_empty() {
            "saas".to_string()
        } else {
            key
        },
        monthly_cost: "$0/mo".to_string(),
        summary:
            "Full-stack web app, Postgres, auth, transactional email, and object storage at $0/mo."
                .to_string(),
        slots: vec![
            StackSlot {
                role: "Web Hosting".into(),
                provider: "Cloudflare Pages / Workers".into(),
                limits: "100k req/day, unlimited static".into(),
                egress: "Unlimited static".into(),
                card_required: false,
                oss_status: "workerd (Apache-2.0)".into(),
                url: "https://developers.cloudflare.com/".into(),
            },
            StackSlot {
                role: "Database & Auth".into(),
                provider: "Supabase Free".into(),
                limits: "500 MB Postgres, 50k MAU".into(),
                egress: "5 GB/mo".into(),
                card_required: false,
                oss_status: "Apache-2.0".into(),
                url: "https://supabase.com/pricing".into(),
            },
            StackSlot {
                role: "Object Storage".into(),
                provider: "Cloudflare R2".into(),
                limits: "10 GB storage/mo".into(),
                egress: "$0 egress".into(),
                card_required: true,
                oss_status: "S3-compatible".into(),
                url: "https://developers.cloudflare.com/r2/pricing/".into(),
            },
            StackSlot {
                role: "Email".into(),
                provider: "Resend Free".into(),
                limits: "3,000 emails/mo (100/day)".into(),
                egress: "N/A".into(),
                card_required: false,
                oss_status: "React Email (MIT)".into(),
                url: "https://resend.com/pricing".into(),
            },
            StackSlot {
                role: "Monitoring".into(),
                provider: "Better Stack / Sentry".into(),
                limits: "10 monitors / 5k errors/mo".into(),
                egress: "N/A".into(),
                card_required: false,
                oss_status: "Proprietary / FSL".into(),
                url: "https://betterstack.com/pricing".into(),
            },
        ],
    }
}

/// Builds a side-by-side comparison table across catalog entries matching `targets`.
#[must_use]
pub fn compare_free_tiers(targets: &[&str]) -> Vec<FreeTierComparisonRow> {
    let catalog = load_free_tier_catalog();
    let needles: Vec<String> = targets
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let items: Vec<&FreeTierItem> = if needles.is_empty() {
        catalog.items.iter().take(10).collect()
    } else {
        catalog
            .items
            .iter()
            .filter(|item| {
                let hay =
                    format!("{} {} {}", item.id, item.name, item.subcategory).to_ascii_lowercase();
                needles.iter().any(|n| hay.contains(n))
            })
            .take(20)
            .collect()
    };

    items
        .into_iter()
        .map(|item| FreeTierComparisonRow {
            name: item.name.clone(),
            category: item.category.clone(),
            subcategory: item.subcategory.clone(),
            limits: item.limits.clone(),
            egress: infer_egress(&item.limits, &item.description),
            card_required: infer_card_required(&item.eligibility, &item.limits),
            oss_status: infer_oss_status(&item.limits, &item.description, &item.category),
            url: item.url.clone(),
        })
        .collect()
}

/// Renders comparison rows as a Markdown table.
#[must_use]
pub fn render_comparison_markdown(rows: &[FreeTierComparisonRow]) -> String {
    let mut out = String::from(
        "| Provider | Category | Limits | Egress | Card Required | OSS Status |\n|---|---|---|---|---|---|\n",
    );
    for r in rows {
        out.push_str(&format!(
            "| [{}]({}) | {} / {} | {} | {} | {} | {} |\n",
            r.name,
            r.url,
            r.category,
            r.subcategory,
            r.limits,
            r.egress,
            r.card_required,
            r.oss_status
        ));
    }
    out
}

fn infer_egress(limits: &str, desc: &str) -> String {
    let hay = format!("{limits} {desc}").to_ascii_lowercase();
    if hay.contains("unlimited bandwidth")
        || hay.contains("zero egress")
        || hay.contains("$0 egress")
    {
        "Unlimited / $0".to_string()
    } else if hay.contains("gb") || hay.contains("bandwidth") || hay.contains("egress") {
        "Metered (see limits)".to_string()
    } else {
        "See docs".to_string()
    }
}

fn contains_token(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
        let after = abs + nlen;
        let after_ok = after == bytes.len() || !bytes[after].is_ascii_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        start = after;
    }
    false
}

fn infer_card_required(eligibility: &str, limits: &str) -> String {
    let hay = format!("{eligibility} {limits}").to_ascii_lowercase();
    if hay.contains("no credit card")
        || hay.contains("100% free")
        || contains_token(&hay, "gpl")
        || contains_token(&hay, "mit")
    {
        "No".to_string()
    } else if hay.contains("credit card") || hay.contains("billing") {
        "Yes".to_string()
    } else {
        "Verify".to_string()
    }
}

fn infer_oss_status(limits: &str, desc: &str, category: &str) -> String {
    let hay = format!("{limits} {desc}").to_ascii_lowercase();
    if hay.contains("open-source")
        || hay.contains("open source")
        || contains_token(&hay, "mit")
        || contains_token(&hay, "apache")
        || contains_token(&hay, "gpl")
    {
        "Open Source".to_string()
    } else if category == "opensource" {
        "OSS program".to_string()
    } else {
        "Proprietary / Hosted".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_all_five_categories() {
        let cats = list_free_tier_categories();
        assert_eq!(
            cats,
            vec!["dev", "students", "startups", "opensource", "designers"]
        );
        for cat in &cats {
            let res = search_free_tiers(&FreeTierSearchRequest {
                category: Some(cat.clone()),
                limit: 50,
                ..Default::default()
            });
            assert!(
                res.total_matches >= 10,
                "category {cat} too small: {}",
                res.total_matches
            );
        }
    }

    #[test]
    fn query_finds_github_student_pack() {
        let res = search_free_tiers(&FreeTierSearchRequest {
            query: Some("student pack".to_string()),
            category: Some("students".to_string()),
            limit: 10,
            ..Default::default()
        });
        assert!(res.items.iter().any(|i| i.name.contains("GitHub Student")));
    }

    #[test]
    fn recommends_stacks_and_compares_free_tiers() {
        let saas = recommend_free_stack("saas");
        assert_eq!(saas.monthly_cost, "$0/mo");
        assert!(saas.slots.len() >= 4);

        let api = recommend_free_stack("rust api");
        assert_eq!(api.use_case, "api-backend");

        let rows = compare_free_tiers(&["blender", "figma"]);
        assert!(rows.len() >= 2);
        let md = render_comparison_markdown(&rows);
        assert!(md.contains("| Provider |"));
        assert!(md.contains("Blender"));
    }

    #[test]
    fn free_overlay_merges_disables_and_validates_urls() {
        let missing =
            std::env::temp_dir().join(format!("bs_dev_free_missing_{}", std::process::id()));
        let (defaults, diags) = load_free_tier_catalog_from_dir(Some(&missing));
        assert!(diags.is_empty());
        let first_id = defaults.items[0].id.clone();

        let dir = std::env::temp_dir().join(format!("bs_dev_free_overlay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let toml = format!(
            r#"
disable = ["{first_id}"]

[[items]]
id = "dev:custom-host"
name = "Custom Host"
category = "dev"
subcategory = "hosting"
url = "https://example.org/free"
limits = "100 GB/mo"

[[items]]
id = "dev:ssrf-host"
name = "Bad Host"
url = "http://127.0.0.1/internal"
"#
        );
        std::fs::write(dir.join("free.toml"), toml).unwrap();

        let (merged, diags) = load_free_tier_catalog_from_dir(Some(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!merged.items.iter().any(|i| i.id == first_id));
        assert!(merged.items.iter().any(|i| i.id == "dev:custom-host"));
        assert!(!merged.items.iter().any(|i| i.id == "dev:ssrf-host"));
        assert!(!diags.is_empty());
    }

    #[test]
    fn infer_oss_status_and_card_avoid_mit_substring_false_positives() {
        for text in [
            "100 GB bandwidth limit",
            "Unlimited builds per month",
            "Submit up to 500 forms",
            "1,000 commits per seat",
            "Permit-based team access",
            "Emit custom telemetry events",
            "Transmit logs over HTTPS",
            "Omit headers in webhook",
            "Limite élevée — unlimited API calls",
        ] {
            assert_eq!(
                infer_oss_status(text, "Proprietary SaaS hosting", "dev"),
                "Proprietary / Hosted",
                "false positive OSS status for: {text}"
            );
            assert_eq!(
                infer_oss_status(text, "Program for maintainers", "opensource"),
                "OSS program",
                "should keep OSS program label for: {text}"
            );
            assert_eq!(
                infer_card_required(text, "Requires credit card on file"),
                "Yes",
                "false positive card waiver for: {text}"
            );
        }
    }

    #[test]
    fn infer_oss_status_and_card_match_genuine_license_tokens() {
        for text in [
            "MIT License",
            "Licensed under (MIT)",
            "MIT-licensed CLI tool",
            "Dual-licensed MIT/Apache-2.0",
            "Free tier — Apache 2.0",
            "Released under GPL v3",
            "Open source analytics",
            "Open-source framework",
        ] {
            assert_eq!(
                infer_oss_status("", text, "dev"),
                "Open Source",
                "missed genuine OSS signal for: {text}"
            );
        }
        assert_eq!(infer_card_required("MIT licensed", ""), "No");
        assert_eq!(infer_card_required("GPL-3.0", ""), "No");
    }
}
