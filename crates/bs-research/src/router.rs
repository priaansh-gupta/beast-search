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
}

/// Classifies `query` deterministically into a [`RouteDecision`].
#[must_use]
pub fn route_query(query: &str) -> RouteDecision {
    let lower = query.to_ascii_lowercase();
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

    RouteDecision {
        intent: best_intent,
        backends: best_intent
            .recommended_backends()
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        sources: best_intent.recommended_sources(),
        matched_signals: best_signals,
    }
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
}
