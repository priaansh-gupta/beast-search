#![forbid(unsafe_code)]
//! Dynamic 4-stage deterministic research router for `bs-research`.
//!
//! 1. **Intent routing**: Classifies queries into [`ResearchIntent`] and picks optimal backends.
//! 2. **Timeframe / freshness parsing**: Parses `24h`, `7d`, `30d`, `3m`, `6m`, `1y`, `5y`
//!    windows and computes an exponential recency decay multiplier.
//! 3. **Source confidence scoring**: Combines RRF (`k=60`), domain-authority priors,
//!    cross-backend corroboration, recency decay, and a per-domain diversity cap.
//! 4. **Confidence-gated fallback metadata**: Emits structured `gaps`, `warnings`, and
//!    `broadening_suggestions` (always `[]`, never `null`).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::rerank::{RankedBatch, derive_domain, normalize_doc_url};
use crate::types::{DEFAULT_RRF_K, ResearchDocument};
use crate::window::ResearchSource;

/// Stage 1: Deterministic intent bucket for research queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchIntent {
    /// Code, SDK, compiler, API, stack-trace, or error debugging queries.
    CodeSdkError,
    /// Scientific papers, clinical/academic studies, algorithms, benchmarks.
    Scientific,
    /// Product reviews, comparisons, alternatives, sentiment, pricing.
    ProductSentiment,
    /// Security/threat intelligence, CVEs, domains, IPs, handles, IOCs.
    EntityThreat,
    /// Grants, sponsors, funding, fellowships, scholarships, universities.
    FundingSponsorsAcademia,
    /// Broad general-purpose research query.
    General,
}

impl ResearchIntent {
    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CodeSdkError => "code_sdk_error",
            Self::Scientific => "scientific",
            Self::ProductSentiment => "product_sentiment",
            Self::EntityThreat => "entity_threat",
            Self::FundingSponsorsAcademia => "funding_sponsors_academia",
            Self::General => "general",
        }
    }

    /// Optimal backend names to prioritize for this intent.
    #[must_use]
    pub const fn recommended_backends(self) -> &'static [&'static str] {
        match self {
            Self::CodeSdkError => &["docs", "pkg", "git", "stackoverflow", "web"],
            Self::Scientific => &["arxiv", "openalex", "europepmc", "semanticscholar", "web"],
            Self::ProductSentiment => &["reddit", "hn", "communities", "news", "web"],
            Self::EntityThreat => &["osint", "rdap", "crtsh", "tweetfeed", "news", "web"],
            Self::FundingSponsorsAcademia => &["sponsors", "startups", "academia", "grants", "web"],
            Self::General => &["web", "arxiv", "hn", "reddit", "news"],
        }
    }

    /// Mapping to built-in [`ResearchSource`] fan-out selectors.
    #[must_use]
    pub fn recommended_sources(self) -> Vec<ResearchSource> {
        match self {
            Self::CodeSdkError => vec![ResearchSource::Web, ResearchSource::Hn],
            Self::Scientific => vec![ResearchSource::Arxiv, ResearchSource::Web],
            Self::ProductSentiment => vec![
                ResearchSource::Reddit,
                ResearchSource::Hn,
                ResearchSource::News,
                ResearchSource::Web,
            ],
            Self::EntityThreat => vec![
                ResearchSource::Web,
                ResearchSource::News,
                ResearchSource::Hn,
            ],
            Self::FundingSponsorsAcademia => vec![
                ResearchSource::Web,
                ResearchSource::News,
                ResearchSource::Arxiv,
            ],
            Self::General => vec![ResearchSource::Web, ResearchSource::Arxiv],
        }
    }
}

/// Maximum number of categories auto-selected for a multi-intent query.
pub const MAX_AUTO_CATEGORIES: usize = 2;

/// Maximum query byte length inspected by the deterministic router.
pub const MAX_ROUTER_QUERY_BYTES: usize = 4_096;

/// Smart categorized research routing buckets (11 categories).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchCategory {
    /// General web, news, encyclopedia, and discussion overview.
    General,
    /// Software engineering, docs, repositories, packages, and developer skills.
    Dev,
    /// Scholarly papers, books, patents, datasets, and universities.
    Academic,
    /// Laws, court cases, regulations, policy, and public datasets.
    Legal,
    /// Product recalls, ingredient/health safety, and peer-reviewed evidence.
    Safety,
    /// Startups, investors, grants, ethical prospects, and sponsorships.
    Startup,
    /// Shopping comparison, deals/coupons, recall checks, and user reviews.
    Commerce,
    /// Visas, relocation, maps, travel laws, and safety advisories.
    Travel,
    /// Jobs, hiring, academic programs, communities, and industry news.
    Career,
    /// UI/UX, design tokens, fonts, colors, media, music, and video references.
    Design,
    /// Forums, social threads, emerging trends, and audience intent.
    Community,
}

impl ResearchCategory {
    /// All 11 canonical research categories in stable order.
    pub const ALL: &'static [Self] = &[
        Self::General,
        Self::Dev,
        Self::Academic,
        Self::Legal,
        Self::Safety,
        Self::Startup,
        Self::Commerce,
        Self::Travel,
        Self::Career,
        Self::Design,
        Self::Community,
    ];

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Dev => "dev",
            Self::Academic => "academic",
            Self::Legal => "legal",
            Self::Safety => "safety",
            Self::Startup => "startup",
            Self::Commerce => "commerce",
            Self::Travel => "travel",
            Self::Career => "career",
            Self::Design => "design",
            Self::Community => "community",
        }
    }

    /// Ordered tool plan for this category.
    #[must_use]
    pub const fn tools(self) -> &'static [&'static str] {
        match self {
            Self::General => &["search", "news", "wikipedia", "reddit"],
            Self::Dev => &["search", "docs", "git", "pkg", "reddit", "skill_search"],
            Self::Academic => &["papers", "books", "patents", "dataset", "academia"],
            Self::Legal => &["legal", "dataset", "news", "search"],
            Self::Safety => &["safety", "papers", "search"],
            Self::Startup => &[
                "startups",
                "investors",
                "grants",
                "prospects",
                "sponsors",
                "news",
                "reddit",
            ],
            Self::Commerce => &["shop", "deals", "safety", "reddit"],
            Self::Travel => &["visas", "maps", "legal", "safety"],
            Self::Career => &["jobs", "academia", "communities", "news", "reddit"],
            Self::Design => &[
                "ui", "design", "fonts", "colors", "media", "music", "youtube",
            ],
            Self::Community => &[
                "reddit",
                "communities",
                "doomscroll",
                "intent",
                "youtube",
                "x",
                "news",
            ],
        }
    }

    /// Parses a case-insensitive category name or alias into a [`ResearchCategory`].
    ///
    /// Returns a human-readable error listing valid category names when unknown.
    pub fn from_alias(raw: &str) -> Result<Self, String> {
        let normalized = raw.trim().to_ascii_lowercase().replace(['_', '-'], " ");
        let collapsed = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
        match collapsed.as_str() {
            "general" | "web" | "overview" | "default" | "all" => Ok(Self::General),
            "dev" | "development" | "engineering" | "coding" | "code" | "software"
            | "programming" | "rust" | "python" | "typescript" | "javascript" | "golang"
            | "sdk" | "api" => Ok(Self::Dev),
            "academic" | "academia" | "research" | "uni" | "university" | "universities"
            | "scholarship" | "scholarships" | "paper" | "papers" | "science" | "scientific"
            | "patent" | "patents" | "books" => Ok(Self::Academic),
            "legal" | "law" | "laws" | "policy" | "regulation" | "regulations" | "compliance"
            | "court" | "statute" => Ok(Self::Legal),
            "safety" | "health" | "recall" | "recalls" | "ingredient" | "ingredients"
            | "contamination" | "recall check" => Ok(Self::Safety),
            "startup" | "startups" | "business" | "funding" | "leads" | "investor"
            | "investors" | "vc" | "grant" | "grants" | "prospects" | "sponsor" | "sponsors" => {
                Ok(Self::Startup)
            }
            "commerce" | "shopping" | "shop" | "price" | "prices" | "pricing" | "deal"
            | "deals" | "coupon" | "coupons" | "ecommerce" | "buy" => Ok(Self::Commerce),
            "travel" | "visa" | "visas" | "relocation" | "relocate" | "flight" | "flights"
            | "trip" | "immigration" | "passport" | "maps" => Ok(Self::Travel),
            "career" | "careers" | "job" | "jobs" | "hiring" | "work" | "resume" | "salary"
            | "salaries" | "interview" => Ok(Self::Career),
            "design" | "ui" | "ux" | "ui ux" | "audio" | "music" | "fonts" | "font" | "colors"
            | "color" | "media" | "branding" | "typography" => Ok(Self::Design),
            "community" | "communities" | "forum" | "forums" | "social" | "trends" | "trend"
            | "reddit" | "twitter" | "x" | "youtube" => Ok(Self::Community),
            other => {
                let valid = Self::ALL
                    .iter()
                    .map(|c| c.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(format!(
                    "unknown research category '{other}'. Valid categories: {valid}"
                ))
            }
        }
    }
}

/// Parses a case-insensitive `--category` alias into a [`ResearchCategory`].
pub fn parse_research_category(raw: &str) -> Result<ResearchCategory, String> {
    ResearchCategory::from_alias(raw)
}

/// Normalizes a country name, abbreviation, or alias into a canonical ISO-like 2-letter code.
///
/// Trims surrounding whitespace and ASCII punctuation, folds case, and never panics.
/// Returns `None` for empty or unrecognized values.
#[must_use]
pub fn normalize_country_code(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let cleaned = trimmed
        .chars()
        .map(|c| {
            if c == '.' || c == '-' || c == '_' {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let code = match cleaned.as_str() {
        "us"
        | "usa"
        | "u s"
        | "u s a"
        | "united states"
        | "united states of america"
        | "america" => "US",
        "gb" | "gbr" | "uk" | "u k" | "united kingdom" | "great britain" | "britain"
        | "england" | "scotland" | "wales" | "northern ireland" => "GB",
        "in" | "ind" | "india" => "IN",
        "de" | "deu" | "germany" | "deutschland" => "DE",
        "fr" | "fra" | "france" => "FR",
        "ca" | "can" | "canada" => "CA",
        "au" | "aus" | "australia" => "AU",
        "jp" | "jpn" | "japan" => "JP",
        "sg" | "sgp" | "singapore" => "SG",
        "hk" | "hkg" | "hong kong" => "HK",
        "za" | "zaf" | "south africa" => "ZA",
        "eu" | "eur" | "europe" | "european union" => "EU",
        _ => return None,
    };
    Some(code.to_string())
}

/// Truncates `input` safely to at most `max_bytes` on a UTF-8 character boundary.
fn truncate_utf8_prefix(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

/// Checks whether `term` appears in `haystack` with ASCII word-boundary semantics.
fn contains_word_term(haystack: &str, term: &str) -> bool {
    if term.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let tbytes = term.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric();
    let mut offset = 0usize;
    while let Some(rel) = haystack[offset..].find(term) {
        let start = offset + rel;
        let end = start + tbytes.len();
        let left_ok = start == 0 || !is_word(bytes[start - 1]);
        let right_ok = end == bytes.len() || !is_word(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        offset = start + 1;
        while offset < haystack.len() && !haystack.is_char_boundary(offset) {
            offset += 1;
        }
    }
    false
}

/// Deduplicates and merges ordered tool plans for the given `categories`.
#[must_use]
pub fn plan_tools_for_categories(categories: &[ResearchCategory]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut plan = Vec::new();
    for cat in categories {
        for tool in cat.tools() {
            if seen.insert(*tool) {
                plan.push((*tool).to_string());
            }
        }
    }
    plan
}

/// Deterministically classifies `query` into at most [`MAX_AUTO_CATEGORIES`] (2) categories.
///
/// Always returns at least `[ResearchCategory::General]` when empty, whitespace-only, or
/// when no specialized category matches.
#[must_use]
pub fn classify_categories(query: &str) -> (Vec<ResearchCategory>, Vec<String>) {
    let trimmed = truncate_utf8_prefix(query.trim(), MAX_ROUTER_QUERY_BYTES);
    if trimmed.is_empty() {
        return (vec![ResearchCategory::General], Vec::new());
    }
    let lower = trimmed.to_ascii_lowercase();

    let table: &[(ResearchCategory, &[&str])] = &[
        (
            ResearchCategory::Safety,
            &[
                "recall",
                "recalls",
                "contamination",
                "contaminated",
                "ingredient",
                "ingredients",
                "fda",
                "cpsc",
                "allergen",
                "toxicity",
                "side effect",
                "side effects",
                "health safety",
                "product safety",
                "food safety",
                "baby formula",
                "lead level",
                "safety advisory",
                "safety",
            ],
        ),
        (
            ResearchCategory::Legal,
            &[
                "legal",
                "law",
                "laws",
                "statute",
                "regulation",
                "regulations",
                "compliance",
                "gdpr",
                "ccpa",
                "hipaa",
                "court",
                "lawsuit",
                "ruling",
                "legislation",
                "policy",
                "privacy policy",
                "terms of service",
                "copyright",
                "trademark",
                "case law",
            ],
        ),
        (
            ResearchCategory::Travel,
            &[
                "visa",
                "visas",
                "flight",
                "flights",
                "relocation",
                "relocate",
                "immigration",
                "passport",
                "schengen",
                "itinerary",
                "tourist",
                "travel",
                "airport",
                "embassy",
                "hotel",
                "hostel",
                "expat",
            ],
        ),
        (
            ResearchCategory::Dev,
            &[
                "rust",
                "python",
                "typescript",
                "javascript",
                "golang",
                "cargo",
                "crate",
                "crates",
                "npm",
                "pypi",
                "sdk",
                "api",
                "compile",
                "compiler",
                "syntax",
                "traceback",
                "segfault",
                "panic",
                "error",
                "exception",
                "typeerror",
                "nullpointer",
                "tokio",
                "github",
                "git",
                "repo",
                "docs",
                "documentation",
                "stack trace",
                "debug",
                "debugging",
                "coding",
                "engineering",
                "software",
            ],
        ),
        (
            ResearchCategory::Academic,
            &[
                "paper",
                "papers",
                "arxiv",
                "doi",
                "study",
                "meta-analysis",
                "clinical",
                "randomized",
                "theorem",
                "pubmed",
                "peer-reviewed",
                "literature review",
                "openalex",
                "europepmc",
                "scholarship",
                "scholarships",
                "fellowship",
                "university",
                "universities",
                "patent",
                "patents",
                "dataset",
                "datasets",
                "academia",
                "academic",
                "book",
                "books",
                "textbook",
            ],
        ),
        (
            ResearchCategory::Startup,
            &[
                "startup",
                "startups",
                "seed round",
                "series a",
                "vc",
                "venture capital",
                "investor",
                "investors",
                "funding",
                "fundraising",
                "accelerator",
                "y combinator",
                "grant",
                "grants",
                "sponsor",
                "sponsors",
                "sponsorship",
                "opencollective",
                "prospect",
                "prospects",
                "leads",
                "b2b",
                "saas",
            ],
        ),
        (
            ResearchCategory::Commerce,
            &[
                "buy",
                "shop",
                "shopping",
                "deal",
                "deals",
                "coupon",
                "coupons",
                "discount",
                "discounts",
                "price",
                "prices",
                "pricing",
                "cheap",
                "cheapest",
                "affordable",
                "under $",
                "best value",
                "headphones",
                "laptop",
                "ecommerce",
                "warranty",
                "review",
                "reviews",
            ],
        ),
        (
            ResearchCategory::Career,
            &[
                "job",
                "jobs",
                "hiring",
                "career",
                "careers",
                "salary",
                "salaries",
                "compensation",
                "resume",
                "cv",
                "interview",
                "internship",
                "internships",
                "remote job",
                "recruiter",
                "layoffs",
                "promotion",
            ],
        ),
        (
            ResearchCategory::Design,
            &[
                "ui",
                "ux",
                "design",
                "design system",
                "design tokens",
                "font",
                "fonts",
                "typography",
                "color",
                "colors",
                "palette",
                "branding",
                "logo",
                "icon",
                "icons",
                "illustration",
                "figma",
                "wireframe",
                "music",
                "audio",
                "soundtrack",
                "lyrics",
                "sfx",
            ],
        ),
        (
            ResearchCategory::Community,
            &[
                "reddit",
                "community",
                "communities",
                "forum",
                "forums",
                "hacker news",
                "thread",
                "threads",
                "doomscroll",
                "trends",
                "trending",
                "viral",
                "twitter",
                "youtube",
                "social media",
                "public opinion",
                "opinions",
                "sentiment",
            ],
        ),
    ];

    let mut scored: Vec<(ResearchCategory, Vec<String>, usize)> = Vec::new();
    for (idx, (category, terms)) in table.iter().enumerate() {
        let matched: Vec<String> = terms
            .iter()
            .filter(|t| contains_word_term(&lower, t))
            .map(|t| (*t).to_string())
            .collect();
        if !matched.is_empty() {
            scored.push((*category, matched, idx));
        }
    }

    if scored.is_empty() {
        return (vec![ResearchCategory::General], Vec::new());
    }

    scored.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.2.cmp(&b.2)));
    scored.truncate(MAX_AUTO_CATEGORIES);

    let categories: Vec<ResearchCategory> = scored.iter().map(|(c, _, _)| *c).collect();
    let mut signals = Vec::new();
    for (_, matched, _) in scored {
        for sig in matched {
            if !signals.contains(&sig) {
                signals.push(sig);
            }
        }
    }
    (categories, signals)
}

/// Output of Stage 1 deterministic intent classification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteDecision {
    /// Classified query intent.
    pub intent: ResearchIntent,
    /// Recommended backend identifiers in priority order.
    pub backends: Vec<String>,
    /// Matching [`ResearchSource`] selectors for the core pipeline.
    pub sources: Vec<ResearchSource>,
    /// Matched signal keywords explaining why this intent was chosen.
    pub matched_signals: Vec<String>,
    /// Smart categorized routing buckets (1..=2 items).
    #[serde(default)]
    pub categories: Vec<ResearchCategory>,
    /// Deduplicated ordered tool plan derived from `categories`.
    #[serde(default)]
    pub tool_plan: Vec<String>,
    /// Normalized country code (`US`, `GB`, `IN`, etc.) when specified and recognized.
    #[serde(default)]
    pub country: Option<String>,
    /// Honest note when an explicit `--country` value was unrecognized.
    #[serde(default)]
    pub country_note: Option<String>,
}

/// Classifies `query` deterministically into a [`RouteDecision`] with optional
/// explicit category override and country alias normalization.
#[must_use]
pub fn route_query_with_options(
    query: &str,
    category_override: Option<ResearchCategory>,
    country_raw: Option<&str>,
) -> RouteDecision {
    let trimmed = truncate_utf8_prefix(query.trim(), MAX_ROUTER_QUERY_BYTES);
    let lower = trimmed.to_ascii_lowercase();
    let padded = format!(" {lower} ");

    let code_signals = [
        "error",
        "exception",
        "panic",
        "traceback",
        "segfault",
        "compile",
        "compiler",
        "syntax",
        "sdk",
        "api ",
        "crate",
        "cargo",
        "npm",
        "pypi",
        "rust ",
        "python ",
        "typescript",
        "javascript",
        "golang",
        "e0",
        "typeerror",
        "nullpointer",
        "404",
        "500",
        "502",
        "stack trace",
    ];
    let scientific_signals = [
        "paper",
        "arxiv",
        "doi",
        "study",
        "meta-analysis",
        "clinical",
        "randomized",
        "benchmark",
        "theorem",
        "algorithm",
        "pubmed",
        "peer-reviewed",
        "literature review",
        "neural",
        "transformer",
        "dataset",
    ];
    let sentiment_signals = [
        "review",
        "alternative",
        "alternatives",
        " vs ",
        "versus",
        "compare",
        "comparison",
        "worth it",
        "pros and cons",
        "sentiment",
        "reddit",
        "opinions",
        "best ",
        "pricing",
        "complaint",
    ];
    let threat_signals = [
        "cve-",
        "exploit",
        "vulnerability",
        "malware",
        "phishing",
        "ransomware",
        "ioc",
        "threat",
        "rdap",
        "whois",
        "subdomain",
        "sha256",
        "md5",
        "osint",
        "breach",
        "zero-day",
    ];
    let funding_signals = [
        "grant",
        "grants",
        "sponsor",
        "sponsors",
        "sponsorship",
        "opencollective",
        "funding",
        "seed round",
        "accelerator",
        "scholarship",
        "fellowship",
        "university",
        "universities",
        "visa",
        "erasmus",
        "fulbright",
        "exchange program",
    ];

    let hits = |signals: &[&str]| -> Vec<String> {
        signals
            .iter()
            .filter(|sig| padded.contains(**sig) || lower.contains(**sig))
            .map(|sig| sig.trim().to_string())
            .collect()
    };

    let candidates = [
        (ResearchIntent::EntityThreat, hits(&threat_signals)),
        (
            ResearchIntent::FundingSponsorsAcademia,
            hits(&funding_signals),
        ),
        (ResearchIntent::Scientific, hits(&scientific_signals)),
        (ResearchIntent::CodeSdkError, hits(&code_signals)),
        (ResearchIntent::ProductSentiment, hits(&sentiment_signals)),
    ];

    let mut best_intent = ResearchIntent::General;
    let mut best_signals: Vec<String> = Vec::new();
    for (intent, matched) in candidates {
        if matched.len() > best_signals.len() {
            best_intent = intent;
            best_signals = matched;
        }
    }

    let (categories, cat_signals) = match category_override {
        Some(cat) => (vec![cat], Vec::new()),
        None => classify_categories(trimmed),
    };
    let tool_plan = plan_tools_for_categories(&categories);

    for sig in cat_signals {
        if !best_signals.contains(&sig) {
            best_signals.push(sig);
        }
    }

    let (country, country_note) = match country_raw {
        Some(raw) if !raw.trim().is_empty() => match normalize_country_code(raw) {
            Some(code) => (Some(code), None),
            None => (
                None,
                Some(format!(
                    "unrecognized country '{}' ignored; proceeding without country scoping",
                    truncate_utf8_prefix(raw.trim(), 64)
                )),
            ),
        },
        _ => (None, None),
    };

    RouteDecision {
        intent: best_intent,
        backends: best_intent
            .recommended_backends()
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        sources: best_intent.recommended_sources(),
        matched_signals: best_signals,
        categories,
        tool_plan,
        country,
        country_note,
    }
}

/// Classifies `query` deterministically into a [`RouteDecision`].
#[must_use]
pub fn route_query(query: &str) -> RouteDecision {
    route_query_with_options(query, None, None)
}

/// Stage 2: Parsed timeframe/freshness window for exponential recency decay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreshnessWindow {
    /// Canonical label (`"24h"`, `"7d"`, `"30d"`, `"3m"`, `"6m"`, `"1y"`, `"5y"`).
    pub label: String,
    /// Total window duration in days.
    pub days: f64,
    /// Half-life in days used for exponential decay (set to `days / 2.0`).
    pub half_life_days: f64,
}

impl FreshnessWindow {
    /// Computes the exponential recency decay multiplier in `[0.10, 1.0]`.
    #[must_use]
    pub fn decay_multiplier(&self, age_days: f64) -> f64 {
        recency_decay_multiplier(age_days, self.half_life_days)
    }
}

/// Parses shorthand freshness windows (`24h`, `7d`, `30d`, `3m`, `6m`, `1y`, `5y`, or `<n>h|d|w|m|y`).
#[must_use]
pub fn parse_freshness(raw: &str) -> Option<FreshnessWindow> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let days = match trimmed.as_str() {
        "24h" | "1d" => 1.0,
        "7d" | "1w" => 7.0,
        "30d" | "1m" => 30.0,
        "3m" | "90d" => 90.0,
        "6m" | "180d" => 180.0,
        "1y" | "365d" => 365.0,
        "5y" => 365.0 * 5.0,
        other => {
            let split = other.find(|c: char| !c.is_ascii_digit())?;
            let num: f64 = other[..split].parse().ok()?;
            if !num.is_finite() || num <= 0.0 {
                return None;
            }
            let unit = other[split..].trim();
            match unit {
                "h" | "hr" | "hrs" | "hour" | "hours" => num / 24.0,
                "d" | "day" | "days" => num,
                "w" | "wk" | "wks" | "week" | "weeks" => num * 7.0,
                "m" | "mo" | "mos" | "month" | "months" => num * 30.0,
                "y" | "yr" | "yrs" | "year" | "years" => num * 365.0,
                _ => return None,
            }
        }
    };
    let half_life_days = (days * 0.5).max(0.5);
    Some(FreshnessWindow {
        label: trimmed,
        days,
        half_life_days,
    })
}

/// Computes an exponential recency decay multiplier `exp(-age_days * ln(2) / half_life_days)`.
///
/// Always clamped to `[0.10, 1.0]` so authoritative older sources are penalized
/// smoothly without collapsing completely to zero.
#[must_use]
pub fn recency_decay_multiplier(age_days: f64, half_life_days: f64) -> f64 {
    if !age_days.is_finite() || age_days <= 0.0 {
        return 1.0;
    }
    if !half_life_days.is_finite() || half_life_days <= 0.0 {
        return 1.0;
    }
    let lambda = std::f64::consts::LN_2 / half_life_days;
    (-lambda * age_days).exp().clamp(0.10, 1.0)
}

/// Stage 3: Heuristic domain-authority prior multiplier (`[0.85, 1.25]`).
#[must_use]
pub fn domain_authority_prior(domain: &str) -> f64 {
    let d = domain.trim().to_ascii_lowercase();
    if d.is_empty() {
        return 1.0;
    }
    if d.ends_with(".gov")
        || d.ends_with(".edu")
        || d.ends_with(".ac.uk")
        || d.ends_with(".europa.eu")
        || d == "gov.uk"
    {
        return 1.25;
    }
    if matches!(
        d.as_str(),
        "arxiv.org"
            | "openalex.org"
            | "europepmc.org"
            | "pubmed.ncbi.nlm.nih.gov"
            | "nature.com"
            | "science.org"
            | "ieee.org"
            | "acm.org"
            | "rfc-editor.org"
            | "docs.rs"
            | "doc.rust-lang.org"
            | "github.com"
            | "developer.mozilla.org"
            | "w3.org"
    ) {
        return 1.20;
    }
    if matches!(
        d.as_str(),
        "stackoverflow.com"
            | "python.org"
            | "go.dev"
            | "nodejs.org"
            | "crates.io"
            | "wikipedia.org"
            | "en.wikipedia.org"
    ) {
        return 1.12;
    }
    if d.contains("medium.com") || d.contains("pinterest.") || d.contains("quora.com") {
        return 0.90;
    }
    if d.contains("indeed.") || d.contains("glassdoor.") {
        return 0.50;
    }
    1.0
}

/// Candidate document enriched with Stage 3 confidence breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoredCandidate {
    /// Underlying research document.
    pub doc: ResearchDocument,
    /// Raw Reciprocal Rank Fusion score (`weight / (k + rank)` summed across batches).
    pub rrf_score: f64,
    /// Domain-authority prior multiplier.
    pub authority_prior: f64,
    /// Number of distinct backends/engines corroborating this canonical URL.
    pub corroborating_backends: usize,
    /// Cross-backend corroboration multiplier.
    pub corroboration_boost: f64,
    /// Exponential recency decay multiplier applied.
    pub recency_multiplier: f64,
    /// Final composite confidence score.
    pub confidence_score: f64,
}

/// Stage 3: Scores ranked batches with RRF (`k=60`), domain-authority priors,
/// cross-backend corroboration, exponential recency decay, and a per-domain diversity cap.
#[must_use]
pub fn score_with_confidence(
    batches: &[RankedBatch],
    k: f64,
    per_domain: usize,
    max_sources: usize,
    freshness: Option<&FreshnessWindow>,
    reference_year: u16,
) -> Vec<ScoredCandidate> {
    let k = if k.is_finite() && k > 0.0 {
        k
    } else {
        DEFAULT_RRF_K
    };
    let cap = per_domain.max(1);

    struct Accum {
        doc: ResearchDocument,
        rrf: f64,
        backends: HashSet<String>,
        first_seen: usize,
    }

    let mut by_url: HashMap<String, Accum> = HashMap::new();
    let mut seq = 0usize;

    for batch in batches {
        let mut seen_in_batch: HashSet<String> = HashSet::new();
        for (idx, doc) in batch.docs.iter().enumerate() {
            let canonical = normalize_doc_url(&doc.url, doc.source_kind);
            if canonical.is_empty() || !seen_in_batch.insert(canonical.clone()) {
                continue;
            }
            let rank = (idx + 1) as f64;
            let contrib = batch.weight / (k + rank);
            let engine = doc.engine.trim().to_ascii_lowercase();

            if let Some(acc) = by_url.get_mut(&canonical) {
                acc.rrf += contrib;
                if !engine.is_empty() {
                    acc.backends.insert(engine);
                }
                if acc.doc.published_year.is_none() {
                    acc.doc.published_year = doc.published_year;
                }
                if acc.doc.snippet.len() < doc.snippet.len() {
                    acc.doc.snippet = doc.snippet.clone();
                }
            } else {
                let mut entry = doc.clone();
                entry.url = canonical.clone();
                if entry.domain.is_empty() {
                    entry.domain = derive_domain(&canonical, entry.source_kind);
                }
                let mut backends = HashSet::new();
                if !engine.is_empty() {
                    backends.insert(engine);
                }
                by_url.insert(
                    canonical,
                    Accum {
                        doc: entry,
                        rrf: contrib,
                        backends,
                        first_seen: seq,
                    },
                );
                seq += 1;
            }
        }
    }

    let mut scored: Vec<(ScoredCandidate, usize)> = by_url
        .into_values()
        .map(|mut acc| {
            let authority_prior = domain_authority_prior(&acc.doc.domain);
            let corroborating_backends = acc.backends.len().max(1);
            let corroboration_boost = 1.0 + 0.15 * ((corroborating_backends - 1).min(4) as f64);
            let recency_multiplier = match (freshness, acc.doc.published_year) {
                (Some(win), Some(year)) => {
                    let age_years = reference_year.saturating_sub(year) as f64;
                    win.decay_multiplier(age_years * 365.0)
                }
                (Some(_), None) => 0.85,
                (None, _) => 1.0,
            };
            let confidence_score =
                acc.rrf * authority_prior * corroboration_boost * recency_multiplier;
            acc.doc.rrf_score = confidence_score;
            (
                ScoredCandidate {
                    doc: acc.doc,
                    rrf_score: acc.rrf,
                    authority_prior,
                    corroborating_backends,
                    corroboration_boost,
                    recency_multiplier,
                    confidence_score,
                },
                acc.first_seen,
            )
        })
        .collect();

    scored.sort_by(|(a, a_seq), (b, b_seq)| {
        b.confidence_score
            .total_cmp(&a.confidence_score)
            .then_with(|| a_seq.cmp(b_seq))
    });

    let mut domain_counts: HashMap<String, usize> = HashMap::new();
    let mut selected = Vec::new();
    for (cand, _) in scored {
        if max_sources > 0 && selected.len() >= max_sources {
            break;
        }
        let dom = cand.doc.domain.to_ascii_lowercase();
        let count = domain_counts.entry(dom).or_insert(0);
        if *count >= cap {
            continue;
        }
        *count += 1;
        selected.push(cand);
    }
    selected
}

/// Stage 4: Confidence-gated fallback metadata.
///
/// All vector fields always serialize as JSON arrays (`[]`), never `null`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FallbackMeta {
    /// Detected evidence or coverage gaps.
    pub gaps: Vec<String>,
    /// Non-fatal confidence or freshness warnings.
    pub warnings: Vec<String>,
    /// Deterministic follow-up broadening suggestions when confidence is low.
    pub broadening_suggestions: Vec<String>,
}

/// Stage 4: Evaluates scored candidates against a confidence gate and returns
/// structured [`FallbackMeta`] (guaranteed non-null arrays).
#[must_use]
pub fn evaluate_confidence_gate(
    query: &str,
    intent: ResearchIntent,
    scored: &[ScoredCandidate],
    min_confidence: f64,
) -> FallbackMeta {
    let mut gaps = Vec::new();
    let mut warnings = Vec::new();
    let mut broadening_suggestions = Vec::new();
    let trimmed = query.trim();

    if scored.is_empty() {
        gaps.push(format!(
            "No sources returned for intent '{}'.",
            intent.as_str()
        ));
        if !trimmed.is_empty() {
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            if words.len() > 3 {
                broadening_suggestions.push(words[..3].join(" "));
            }
            broadening_suggestions.push(format!("{trimmed} overview"));
        }
        return FallbackMeta {
            gaps,
            warnings,
            broadening_suggestions,
        };
    }

    let top = scored[0].confidence_score;
    let corroborated = scored
        .iter()
        .filter(|c| c.corroborating_backends >= 2)
        .count();
    let distinct_domains: HashSet<&str> = scored.iter().map(|c| c.doc.domain.as_str()).collect();

    if top < min_confidence {
        warnings.push(format!(
            "top confidence {top:.4} is below threshold {min_confidence:.4}"
        ));
        if !trimmed.is_empty() {
            broadening_suggestions.push(format!("{trimmed} guide"));
        }
    }
    if corroborated == 0 {
        gaps.push("No URL was corroborated by multiple independent backends.".to_string());
    }
    if distinct_domains.len() < 2 {
        gaps.push("Results come from fewer than 2 distinct domains.".to_string());
        if !trimmed.is_empty() {
            broadening_suggestions.push(format!("{trimmed} comparison"));
        }
    }

    FallbackMeta {
        gaps,
        warnings,
        broadening_suggestions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ResearchAngle, SourceKind};

    fn make_doc(url: &str, engine: &str, year: Option<u16>) -> ResearchDocument {
        ResearchDocument {
            url: url.to_string(),
            domain: String::new(),
            title: url.to_string(),
            snippet: format!("Snippet from {engine}"),
            body: String::new(),
            source_kind: SourceKind::Web,
            engine: engine.to_string(),
            published_year: year,
            published_date: year.map(|y| y.to_string()),
            rrf_score: 0.0,
            depth: 1,
            origin_angle: ResearchAngle::Overview,
            outbound_links: Vec::new(),
        }
    }

    #[test]
    fn stage1_routes_all_intent_buckets() {
        assert_eq!(
            route_query("rust cargo compile error E0308 sdk").intent,
            ResearchIntent::CodeSdkError
        );
        assert_eq!(
            route_query("arxiv paper randomized clinical study").intent,
            ResearchIntent::Scientific
        );
        assert_eq!(
            route_query("Linear vs Jira review alternatives pricing").intent,
            ResearchIntent::ProductSentiment
        );
        assert_eq!(
            route_query("CVE-2026-1234 exploit ioc subdomain rdap").intent,
            ResearchIntent::EntityThreat
        );
        assert_eq!(
            route_query("open source sponsors grant scholarship erasmus visa").intent,
            ResearchIntent::FundingSponsorsAcademia
        );
        assert_eq!(
            route_query("history of alpine cheese").intent,
            ResearchIntent::General
        );
    }

    #[test]
    fn stage2_parses_freshness_windows_and_decays_monotonically() {
        for (raw, expected_days) in [
            ("24h", 1.0),
            ("7d", 7.0),
            ("30d", 30.0),
            ("3m", 90.0),
            ("6m", 180.0),
            ("1y", 365.0),
            ("5y", 1825.0),
        ] {
            let win = parse_freshness(raw).expect("valid freshness");
            assert!((win.days - expected_days).abs() < 1e-6);
        }
        assert!(parse_freshness("bogus").is_none());

        let win = parse_freshness("1y").unwrap();
        let fresh = win.decay_multiplier(0.0);
        let mid = win.decay_multiplier(win.half_life_days);
        let old = win.decay_multiplier(3650.0);
        assert!((fresh - 1.0).abs() < 1e-6);
        assert!((mid - 0.5).abs() < 0.02);
        assert!((old - 0.10).abs() < 1e-6);
    }

    #[test]
    fn stage3_combines_rrf_authority_corroboration_recency_and_domain_cap() {
        let b1 = RankedBatch {
            weight: 1.0,
            docs: vec![
                make_doc("https://blog.example/a", "ddg", Some(2026)),
                make_doc("https://blog.example/b", "ddg", Some(2026)),
                make_doc("https://blog.example/c", "ddg", Some(2026)),
                make_doc("https://arxiv.org/abs/2601.0001", "arxiv", Some(2026)),
            ],
        };
        let b2 = RankedBatch {
            weight: 1.0,
            docs: vec![
                make_doc("https://arxiv.org/abs/2601.0001", "openalex", Some(2026)),
                make_doc("https://old.example/2018", "brave", Some(2018)),
            ],
        };
        let win = parse_freshness("1y").unwrap();
        let scored = score_with_confidence(&[b1, b2], 60.0, 2, 10, Some(&win), 2026);
        assert_eq!(scored[0].doc.domain, "arxiv.org");
        assert_eq!(scored[0].corroborating_backends, 2);
        assert!(scored[0].authority_prior > 1.1);
        assert!(
            scored
                .iter()
                .filter(|c| c.doc.domain == "blog.example")
                .count()
                <= 2
        );
        let old = scored
            .iter()
            .find(|c| c.doc.domain == "old.example")
            .unwrap();
        assert!(old.recency_multiplier < 0.2);
    }

    #[test]
    fn stage4_fallback_meta_always_serializes_arrays_never_null() {
        let empty = evaluate_confidence_gate(
            "very specific obscure topic query",
            ResearchIntent::General,
            &[],
            0.05,
        );
        let v = serde_json::to_value(&empty).unwrap();
        assert!(v["gaps"].is_array());
        assert!(v["warnings"].is_array());
        assert!(v["broadening_suggestions"].is_array());
        assert!(!empty.gaps.is_empty());
        assert!(!empty.broadening_suggestions.is_empty());
    }

    #[test]
    fn categorized_routing_covers_all_11_categories_without_unrelated_tools() {
        let cases: &[(&str, ResearchCategory, &[&str], &[&str])] = &[
            (
                "history of alpine cheese",
                ResearchCategory::General,
                &["search", "news", "wikipedia", "reddit"],
                &["fonts", "git", "visas", "patents"],
            ),
            (
                "rust cargo compile error tokio docs",
                ResearchCategory::Dev,
                &["search", "docs", "git", "pkg", "reddit", "skill_search"],
                &["visas", "shop", "fonts", "patents"],
            ),
            (
                "arxiv paper doi randomized clinical study dataset",
                ResearchCategory::Academic,
                &["papers", "books", "patents", "dataset", "academia"],
                &["shop", "visas", "fonts", "git"],
            ),
            (
                "GDPR statute court ruling regulatory compliance",
                ResearchCategory::Legal,
                &["legal", "dataset", "news", "search"],
                &["fonts", "git", "shop", "visas"],
            ),
            (
                "baby formula recall lead contamination FDA safety",
                ResearchCategory::Safety,
                &["safety", "papers", "search"],
                &["fonts", "git", "visas", "deals"],
            ),
            (
                "seed round VC investors startup grants sponsors",
                ResearchCategory::Startup,
                &[
                    "startups",
                    "investors",
                    "grants",
                    "prospects",
                    "sponsors",
                    "news",
                    "reddit",
                ],
                &["fonts", "visas", "patents", "git"],
            ),
            (
                "best wireless headphones price deal coupon buy",
                ResearchCategory::Commerce,
                &["shop", "deals", "safety", "reddit"],
                &["visas", "patents", "fonts", "git"],
            ),
            (
                "japan tourist visa flights passport itinerary",
                ResearchCategory::Travel,
                &["visas", "maps", "legal", "safety"],
                &["fonts", "git", "deals", "patents"],
            ),
            (
                "remote backend job hiring salary resume interview",
                ResearchCategory::Career,
                &["jobs", "academia", "communities", "news", "reddit"],
                &["visas", "fonts", "patents", "deals"],
            ),
            (
                "minimalist UI design system font typography colors",
                ResearchCategory::Design,
                &[
                    "ui", "design", "fonts", "colors", "media", "music", "youtube",
                ],
                &["visas", "legal", "patents", "git"],
            ),
            (
                "reddit threads hacker news community viral trends",
                ResearchCategory::Community,
                &[
                    "reddit",
                    "communities",
                    "doomscroll",
                    "intent",
                    "youtube",
                    "x",
                    "news",
                ],
                &["visas", "patents", "fonts", "git"],
            ),
        ];

        for (query, expected_cat, expected_tools, forbidden_tools) in cases {
            let decision = route_query(query);
            assert!(
                decision.categories.contains(expected_cat),
                "query '{query}' expected category {expected_cat:?}, got {:?}",
                decision.categories
            );
            for tool in *expected_tools {
                assert!(
                    decision.tool_plan.iter().any(|t| t == tool),
                    "query '{query}' missing tool '{tool}' in {:?}",
                    decision.tool_plan
                );
            }
            for forbidden in *forbidden_tools {
                assert!(
                    !decision.tool_plan.iter().any(|t| t == forbidden),
                    "query '{query}' unexpectedly included forbidden tool '{forbidden}' in {:?}",
                    decision.tool_plan
                );
            }
        }
    }

    #[test]
    fn multi_intent_query_caps_at_two_categories() {
        let query = "rust cargo error startup funding grants investor visa flight headphones coupon UI font";
        let (cats, _) = classify_categories(query);
        assert!(cats.len() <= MAX_AUTO_CATEGORIES);
        assert_eq!(cats.len(), 2);
    }

    #[test]
    fn category_aliases_and_unknown_errors() {
        for (alias, expected) in [
            ("engineering", ResearchCategory::Dev),
            ("Coding", ResearchCategory::Dev),
            ("RUST", ResearchCategory::Dev),
            ("python", ResearchCategory::Dev),
            ("shopping", ResearchCategory::Commerce),
            ("price", ResearchCategory::Commerce),
            ("coupons", ResearchCategory::Commerce),
            ("health", ResearchCategory::Safety),
            ("recalls", ResearchCategory::Safety),
            ("ingredients", ResearchCategory::Safety),
            ("visa", ResearchCategory::Travel),
            ("relocation", ResearchCategory::Travel),
            ("flights", ResearchCategory::Travel),
            ("job", ResearchCategory::Career),
            ("hiring", ResearchCategory::Career),
            ("business", ResearchCategory::Startup),
            ("funding", ResearchCategory::Startup),
            ("leads", ResearchCategory::Startup),
            ("research", ResearchCategory::Academic),
            ("uni", ResearchCategory::Academic),
            ("scholarship", ResearchCategory::Academic),
            ("law", ResearchCategory::Legal),
            ("policy", ResearchCategory::Legal),
            ("ui", ResearchCategory::Design),
            ("ux", ResearchCategory::Design),
            ("audio", ResearchCategory::Design),
            ("forums", ResearchCategory::Community),
            ("social", ResearchCategory::Community),
            ("trends", ResearchCategory::Community),
            ("general", ResearchCategory::General),
        ] {
            assert_eq!(
                parse_research_category(alias).expect(alias),
                expected,
                "alias '{alias}' mismatch"
            );
        }

        let err = parse_research_category("not_a_real_cat").unwrap_err();
        assert!(err.contains("unknown research category"));
        assert!(err.contains("general"));
        assert!(err.contains("dev"));
    }

    #[test]
    fn normalize_country_handles_aliases_punctuation_and_unknowns() {
        for (raw, expected) in [
            ("uk", "GB"),
            ("United Kingdom", "GB"),
            ("England!", "GB"),
            ("usa", "US"),
            ("United States", "US"),
            ("  U.S. ", "US"),
            ("india", "IN"),
            ("GERMANY", "DE"),
            ("france,", "FR"),
            ("Canada", "CA"),
            ("australia", "AU"),
            ("Japan", "JP"),
            ("singapore", "SG"),
            ("Hong Kong", "HK"),
            ("South Africa", "ZA"),
            ("europe", "EU"),
            ("EU", "EU"),
        ] {
            assert_eq!(
                normalize_country_code(raw).as_deref(),
                Some(expected),
                "country '{raw}'"
            );
        }
        assert!(normalize_country_code("").is_none());
        assert!(normalize_country_code("   !!!  ").is_none());
        assert!(normalize_country_code("atlantis").is_none());

        let d =
            route_query_with_options("rust sdk docs", Some(ResearchCategory::Dev), Some("U.S."));
        assert_eq!(d.categories, vec![ResearchCategory::Dev]);
        assert_eq!(d.country.as_deref(), Some("US"));
        assert!(d.country_note.is_none());

        let unknown = route_query_with_options("rust sdk docs", None, Some("narnia"));
        assert!(unknown.country.is_none());
        assert!(unknown.country_note.as_deref().unwrap().contains("narnia"));
    }

    #[test]
    fn empty_whitespace_unicode_and_oversized_queries_never_panic() {
        for q in ["", "   \t\n  ", "🦀 日本語 café résumé"] {
            let d = route_query(q);
            assert_eq!(d.categories, vec![ResearchCategory::General]);
            assert!(!d.tool_plan.is_empty());
        }
        let oversized = "rust ".repeat(2_000) + "🦀".repeat(500).as_str();
        let d = route_query(&oversized);
        assert!(d.categories.contains(&ResearchCategory::Dev));
        assert!(d.categories.len() <= MAX_AUTO_CATEGORIES);
    }
}
