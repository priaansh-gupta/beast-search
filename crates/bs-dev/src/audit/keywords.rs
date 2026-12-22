#![forbid(unsafe_code)]
//! Zero-key 4-signal keyword & question discovery for SEO/AEO/GEO audits.
//!
//! No DataForSEO, no mandatory API keys, and no fabricated paid search volumes.
//! Combines:
//! 1. Multi-engine public autocomplete expansion (Google, Bing, DuckDuckGo, YouTube, Wikipedia).
//! 2. Question intent categorization (`Definitions`, `How-To`, `Comparisons`,
//!    `Pricing / Free`, `Troubleshooting`, `Alternatives`).
//! 3. Pure SERP-overlap keyword clustering (groups keywords sharing top URLs).
//! 4. Wikimedia REST API pageviews helper (free human-demand proxy) with offline fallback.
//! 5. H1-H3 heading gap report comparing page headings against discovered questions.

use std::collections::{BTreeMap, BTreeSet};

use bs_core::traits::{FetchRequest, Fetcher, HttpMethod};
use bs_extract::Selector;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Public autocomplete engines queried with zero API keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestEngine {
    Google,
    Bing,
    DuckDuckGo,
    YouTube,
    Wikipedia,
}

impl SuggestEngine {
    /// All supported zero-key public autocomplete engines.
    pub const ALL: &[Self] = &[
        Self::Google,
        Self::Bing,
        Self::DuckDuckGo,
        Self::YouTube,
        Self::Wikipedia,
    ];

    /// Builds the public autocomplete endpoint URL for a query.
    #[must_use]
    pub fn suggest_url(self, query: &str) -> String {
        let encoded = encode_query_component(query);
        match self {
            Self::Google => {
                format!(
                    "https://suggestqueries.google.com/complete/search?client=firefox&q={encoded}"
                )
            }
            Self::Bing => {
                format!("https://api.bing.com/osjson.aspx?query={encoded}")
            }
            Self::DuckDuckGo => {
                format!("https://duckduckgo.com/ac/?q={encoded}&type=list")
            }
            Self::YouTube => {
                format!(
                    "https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&q={encoded}"
                )
            }
            Self::Wikipedia => {
                format!(
                    "https://en.wikipedia.org/w/api.php?action=opensearch&limit=10&format=json&search={encoded}"
                )
            }
        }
    }

    /// Machine-readable identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Bing => "bing",
            Self::DuckDuckGo => "duckduckgo",
            Self::YouTube => "youtube",
            Self::Wikipedia => "wikipedia",
        }
    }
}

/// Default question and intent modifiers used for autocomplete expansion.
pub const QUESTION_MODIFIERS: &[&str] = &[
    "what",
    "how",
    "why",
    "which",
    "can",
    "vs",
    "best",
    "free",
    "alternative",
];

/// Intent category assigned to a discovered question or keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionCategory {
    Definitions,
    HowTo,
    Comparisons,
    PricingFree,
    Troubleshooting,
    Alternatives,
}

impl QuestionCategory {
    /// Human-readable category label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Definitions => "Definitions",
            Self::HowTo => "How-To",
            Self::Comparisons => "Comparisons",
            Self::PricingFree => "Pricing / Free",
            Self::Troubleshooting => "Troubleshooting",
            Self::Alternatives => "Alternatives",
        }
    }
}

/// Options controlling zero-key autocomplete expansion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeywordDiscoveryOptions {
    /// Engines to query (defaults to all 5).
    pub engines: Vec<SuggestEngine>,
    /// Include `a..=z` suffix expansion probes.
    pub include_az: bool,
    /// Include [`QUESTION_MODIFIERS`] expansion probes.
    pub include_question_modifiers: bool,
    /// Optional cap on total probe queries per engine.
    pub max_queries_per_engine: usize,
    /// Optional Wikimedia article title override (defaults to seed).
    pub wiki_article: Option<String>,
}

impl Default for KeywordDiscoveryOptions {
    fn default() -> Self {
        Self {
            engines: SuggestEngine::ALL.to_vec(),
            include_az: false,
            include_question_modifiers: true,
            max_queries_per_engine: 12,
            wiki_article: None,
        }
    }
}

/// A single keyword or question suggestion aggregated across engines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredKeyword {
    /// Normalized suggestion text.
    pub keyword: String,
    /// Distinct engines that suggested this phrase.
    pub engines: Vec<SuggestEngine>,
    /// Optional categorized question intent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<QuestionCategory>,
}

/// Topic cluster produced by SERP-overlap keyword clustering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeywordCluster {
    /// Representative seed keyword for the cluster.
    pub representative: String,
    /// Member keywords sharing overlapping SERP URLs.
    pub keywords: Vec<String>,
    /// Shared URLs observed across the cluster.
    pub shared_urls: Vec<String>,
}

/// Wikimedia REST API pageviews proxy (free human-demand signal).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiDemandProxy {
    /// Article title queried.
    pub article: String,
    /// Total views across the returned daily buckets.
    pub total_views: u64,
    /// Number of daily buckets included.
    pub days: usize,
    /// Whether live Wikimedia data was retrieved (false on offline fallback).
    pub available: bool,
    /// Optional diagnostic note when offline or article not found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Gap report comparing a page's `<h1>`-`<h3>` headings against discovered questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadingGapReport {
    /// Headings extracted from `<h1>`–`<h3>`.
    pub existing_headings: Vec<String>,
    /// Discovered questions covered by at least one heading.
    pub covered_questions: Vec<String>,
    /// Discovered questions missing from page headings.
    pub missing_questions: Vec<String>,
}

/// Combined 4-signal zero-key keyword discovery report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeywordDiscoveryReport {
    /// Seed topic or keyword.
    pub seed: String,
    /// Deduplicated suggestions ordered by engine consensus descending.
    pub keywords: Vec<DiscoveredKeyword>,
    /// Discovered questions grouped by [`QuestionCategory`].
    pub questions_by_category: BTreeMap<QuestionCategory, Vec<String>>,
    /// Free Wikimedia human-demand proxy (when attempted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wiki_demand: Option<WikiDemandProxy>,
    /// Non-fatal warnings from offline or failed engine probes.
    pub warnings: Vec<String>,
}

/// Builds expansion queries for a seed using optional question modifiers and `a-z` suffixes.
#[must_use]
pub fn expand_seed_queries(seed: &str, opts: &KeywordDiscoveryOptions) -> Vec<String> {
    let trimmed = seed.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut queries = vec![trimmed.to_string()];
    if opts.include_question_modifiers {
        for &m in QUESTION_MODIFIERS {
            if matches!(m, "vs" | "alternative") {
                queries.push(format!("{trimmed} {m}"));
            } else {
                queries.push(format!("{m} {trimmed}"));
            }
        }
    }
    if opts.include_az {
        for ch in 'a'..='z' {
            queries.push(format!("{trimmed} {ch}"));
        }
    }
    if opts.max_queries_per_engine > 0 && queries.len() > opts.max_queries_per_engine {
        queries.truncate(opts.max_queries_per_engine);
    }
    queries
}

/// Parses an OpenSearch / Firefox suggest JSON array payload (shared by all 5 engines).
#[must_use]
pub fn parse_suggest_response(body: &str) -> Vec<String> {
    let Ok(Value::Array(root)) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(Value::Array(items)) = root.get(1) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Categorizes a keyword or question into a [`QuestionCategory`], if it matches known intent cues.
#[must_use]
pub fn categorize_question(text: &str) -> Option<QuestionCategory> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if lower.contains("alternative") || lower.contains("instead of") || lower.contains("replace ") {
        return Some(QuestionCategory::Alternatives);
    }
    if lower.contains(" vs ")
        || lower.ends_with(" vs")
        || lower.contains("versus")
        || lower.contains("compare")
        || lower.contains("comparison")
        || lower.contains("difference between")
        || lower.starts_with("which ")
        || lower.starts_with("best ")
    {
        return Some(QuestionCategory::Comparisons);
    }
    if lower.contains("price")
        || lower.contains("pricing")
        || lower.contains("cost")
        || lower.contains("free")
        || lower.contains("open source")
        || lower.contains("license")
    {
        return Some(QuestionCategory::PricingFree);
    }
    if lower.contains("error")
        || lower.contains("fix ")
        || lower.contains("not working")
        || lower.contains("broken")
        || lower.contains("troubleshoot")
        || lower.contains("issue")
        || lower.contains("failed")
        || lower.starts_with("why ")
    {
        return Some(QuestionCategory::Troubleshooting);
    }
    if lower.starts_with("how ")
        || lower.contains("how to ")
        || lower.contains("tutorial")
        || lower.contains("guide")
        || lower.starts_with("can ")
    {
        return Some(QuestionCategory::HowTo);
    }
    if lower.starts_with("what ")
        || lower.starts_with("define ")
        || lower.contains("meaning")
        || lower.contains("definition")
        || lower.ends_with('?')
    {
        return Some(QuestionCategory::Definitions);
    }
    None
}

/// Pure SERP-overlap keyword clustering: merges keywords sharing at least `min_overlap` URLs.
#[must_use]
pub fn cluster_by_serp_overlap(
    keyword_urls: &BTreeMap<String, Vec<String>>,
    min_overlap: usize,
) -> Vec<KeywordCluster> {
    let threshold = min_overlap.max(1);
    let keys: Vec<String> = keyword_urls.keys().cloned().collect();
    let url_sets: Vec<BTreeSet<String>> = keys
        .iter()
        .map(|k| {
            keyword_urls
                .get(k)
                .map(|urls| {
                    urls.iter()
                        .map(|u| normalize_cluster_url(u))
                        .filter(|u| !u.is_empty())
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();

    let n = keys.len();
    let mut parent: Vec<usize> = (0..n).collect();

    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }

    for i in 0..n {
        for j in (i + 1)..n {
            let shared = url_sets[i].intersection(&url_sets[j]).count();
            if shared >= threshold {
                let ri = find(&mut parent, i);
                let rj = find(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }

    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        groups.entry(root).or_default().push(i);
    }

    let mut clusters = Vec::new();
    for members in groups.into_values() {
        let representative = keys[members[0]].clone();
        let keywords: Vec<String> = members.iter().map(|&idx| keys[idx].clone()).collect();
        let mut url_counts: BTreeMap<String, usize> = BTreeMap::new();
        for &idx in &members {
            for u in &url_sets[idx] {
                *url_counts.entry(u.clone()).or_insert(0) += 1;
            }
        }
        let shared_urls: Vec<String> = url_counts
            .into_iter()
            .filter(|&(_, c)| members.len() == 1 || c >= 2)
            .map(|(u, _)| u)
            .collect();
        clusters.push(KeywordCluster {
            representative,
            keywords,
            shared_urls,
        });
    }

    clusters.sort_by(|a, b| {
        b.keywords
            .len()
            .cmp(&a.keywords.len())
            .then_with(|| a.representative.cmp(&b.representative))
    });
    clusters
}

/// Parses Wikimedia REST API pageviews JSON response into a [`WikiDemandProxy`].
#[must_use]
pub fn parse_wikimedia_pageviews(article: &str, body: &str) -> WikiDemandProxy {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return WikiDemandProxy {
            article: article.to_string(),
            total_views: 0,
            days: 0,
            available: false,
            note: Some("invalid Wikimedia JSON response".to_string()),
        };
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return WikiDemandProxy {
            article: article.to_string(),
            total_views: 0,
            days: 0,
            available: false,
            note: Some("no pageview items returned".to_string()),
        };
    };
    let mut total_views = 0u64;
    for item in items {
        if let Some(v) = item.get("views").and_then(Value::as_u64) {
            total_views = total_views.saturating_add(v);
        }
    }
    WikiDemandProxy {
        article: article.to_string(),
        total_views,
        days: items.len(),
        available: true,
        note: None,
    }
}

/// Fetches Wikimedia REST API daily pageviews for a topic (graceful offline fallback).
pub async fn fetch_wikimedia_pageviews(
    fetcher: Option<&dyn Fetcher>,
    article: &str,
    start_yyyymmdd: &str,
    end_yyyymmdd: &str,
) -> WikiDemandProxy {
    let normalized = article.trim().replace(' ', "_");
    let Some(fetcher) = fetcher else {
        return WikiDemandProxy {
            article: normalized,
            total_views: 0,
            days: 0,
            available: false,
            note: Some("offline mode: Wikimedia pageviews unavailable".to_string()),
        };
    };
    let encoded_title = encode_query_component(&normalized);
    let url = format!(
        "https://wikimedia.org/api/rest_v1/metrics/pageviews/per-article/en.wikipedia/all-access/user/{encoded_title}/daily/{start_yyyymmdd}/{end_yyyymmdd}"
    );
    let req = FetchRequest {
        url,
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        ..Default::default()
    };
    match fetcher.fetch(req).await {
        Ok(resp) if (200..300).contains(&resp.status) => {
            let body = String::from_utf8_lossy(&resp.body);
            parse_wikimedia_pageviews(&normalized, &body)
        }
        Ok(resp) => WikiDemandProxy {
            article: normalized,
            total_views: 0,
            days: 0,
            available: false,
            note: Some(format!("Wikimedia returned HTTP {}", resp.status)),
        },
        Err(err) => WikiDemandProxy {
            article: normalized,
            total_views: 0,
            days: 0,
            available: false,
            note: Some(format!("offline fallback: {err}")),
        },
    }
}

/// Compares a page's `<h1>`-`<h3>` headings against discovered questions to highlight gaps.
#[must_use]
pub fn heading_gap_report(sel: &Selector, questions: &[String]) -> HeadingGapReport {
    let mut existing_headings = Vec::new();
    if let Ok(elements) = sel.css("h1, h2, h3") {
        for el in elements {
            let txt = el.text().trim().to_string();
            if !txt.is_empty() {
                existing_headings.push(txt);
            }
        }
    }
    heading_gap_from_texts(&existing_headings, questions)
}

/// Pure heading-gap comparator working directly on heading strings.
#[must_use]
pub fn heading_gap_from_texts(
    existing_headings: &[String],
    questions: &[String],
) -> HeadingGapReport {
    let heading_tokens: Vec<BTreeSet<String>> = existing_headings
        .iter()
        .map(|h| significant_tokens(h))
        .collect();

    let mut covered_questions = Vec::new();
    let mut missing_questions = Vec::new();
    for q in questions {
        let q_tokens = significant_tokens(q);
        let is_covered = !q_tokens.is_empty()
            && heading_tokens.iter().any(|ht| {
                let overlap = q_tokens.intersection(ht).count();
                overlap * 2 >= q_tokens.len()
            });
        if is_covered {
            covered_questions.push(q.clone());
        } else {
            missing_questions.push(q.clone());
        }
    }

    HeadingGapReport {
        existing_headings: existing_headings.to_vec(),
        covered_questions,
        missing_questions,
    }
}

/// Runs multi-engine zero-key keyword & question discovery with graceful offline fallback.
pub async fn discover_keywords(
    fetcher: Option<&dyn Fetcher>,
    seed: &str,
    opts: &KeywordDiscoveryOptions,
) -> KeywordDiscoveryReport {
    let mut warnings = Vec::new();
    let mut by_keyword: BTreeMap<String, BTreeSet<SuggestEngine>> = BTreeMap::new();

    if let Some(fetcher) = fetcher {
        let queries = expand_seed_queries(seed, opts);
        for &engine in &opts.engines {
            for query in &queries {
                let req = FetchRequest {
                    url: engine.suggest_url(query),
                    method: HttpMethod::Get,
                    allow_fallbacks: false,
                    solve_challenges: false,
                    ..Default::default()
                };
                match fetcher.fetch(req).await {
                    Ok(resp) if (200..300).contains(&resp.status) => {
                        let body = String::from_utf8_lossy(&resp.body);
                        for suggestion in parse_suggest_response(&body) {
                            let norm = suggestion.trim().to_ascii_lowercase();
                            if !norm.is_empty() {
                                by_keyword.entry(norm).or_default().insert(engine);
                            }
                        }
                    }
                    Ok(resp) => {
                        warnings.push(format!(
                            "{} suggest returned HTTP {} for '{query}'",
                            engine.as_str(),
                            resp.status
                        ));
                    }
                    Err(err) => {
                        warnings.push(format!(
                            "{} suggest failed for '{query}': {err}",
                            engine.as_str()
                        ));
                    }
                }
            }
        }
    } else {
        warnings.push("offline mode: autocomplete expansion skipped".to_string());
    }

    let mut keywords: Vec<DiscoveredKeyword> = by_keyword
        .into_iter()
        .map(|(keyword, engine_set)| {
            let category = categorize_question(&keyword);
            DiscoveredKeyword {
                keyword,
                engines: engine_set.into_iter().collect(),
                category,
            }
        })
        .collect();

    keywords.sort_by(|a, b| {
        b.engines
            .len()
            .cmp(&a.engines.len())
            .then_with(|| a.keyword.cmp(&b.keyword))
    });

    let mut questions_by_category: BTreeMap<QuestionCategory, Vec<String>> = BTreeMap::new();
    for kw in &keywords {
        if let Some(cat) = kw.category {
            questions_by_category
                .entry(cat)
                .or_default()
                .push(kw.keyword.clone());
        }
    }

    let wiki_article = opts.wiki_article.as_deref().unwrap_or(seed);
    let wiki_demand = if fetcher.is_some() {
        Some(fetch_wikimedia_pageviews(fetcher, wiki_article, "20260101", "20260131").await)
    } else {
        Some(fetch_wikimedia_pageviews(None, wiki_article, "20260101", "20260131").await)
    };

    KeywordDiscoveryReport {
        seed: seed.to_string(),
        keywords,
        questions_by_category,
        wiki_demand,
        warnings,
    }
}

fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn normalize_cluster_url(url: &str) -> String {
    url.trim()
        .to_ascii_lowercase()
        .trim_end_matches('/')
        .to_string()
}

fn significant_tokens(text: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "your", "into",
        "about", "does", "did", "can", "will", "should", "what", "how", "why", "which",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| t.len() >= 2 && !STOP.contains(&t.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_seed_queries_includes_modifiers_and_az() {
        let opts = KeywordDiscoveryOptions {
            include_az: true,
            include_question_modifiers: true,
            max_queries_per_engine: 40,
            ..Default::default()
        };
        let qs = expand_seed_queries("rust", &opts);
        assert!(qs.contains(&"rust".to_string()));
        assert!(qs.contains(&"what rust".to_string()));
        assert!(qs.contains(&"how rust".to_string()));
        assert!(qs.contains(&"rust vs".to_string()));
        assert!(qs.contains(&"rust alternative".to_string()));
        assert!(qs.contains(&"rust a".to_string()));
        assert!(qs.contains(&"rust z".to_string()));
    }

    #[test]
    fn parse_suggest_and_categorize_questions() {
        let raw = r#"["rust",["what is rust programming","how to install rust","rust vs go","rust free ebook","rust compiler error fix","rust alternative"]]"#;
        let items = parse_suggest_response(raw);
        assert_eq!(items.len(), 6);
        assert_eq!(
            categorize_question("what is rust programming"),
            Some(QuestionCategory::Definitions)
        );
        assert_eq!(
            categorize_question("how to install rust"),
            Some(QuestionCategory::HowTo)
        );
        assert_eq!(
            categorize_question("rust vs go"),
            Some(QuestionCategory::Comparisons)
        );
        assert_eq!(
            categorize_question("rust free ebook"),
            Some(QuestionCategory::PricingFree)
        );
        assert_eq!(
            categorize_question("rust compiler error fix"),
            Some(QuestionCategory::Troubleshooting)
        );
        assert_eq!(
            categorize_question("rust alternative"),
            Some(QuestionCategory::Alternatives)
        );
    }

    #[test]
    fn serp_overlap_clusters_keywords_sharing_urls() {
        let mut map = BTreeMap::new();
        map.insert(
            "best rust scraper".to_string(),
            vec![
                "https://example.com/a".to_string(),
                "https://example.com/b".to_string(),
            ],
        );
        map.insert(
            "rust web scraping library".to_string(),
            vec![
                "https://example.com/a/".to_string(),
                "https://example.com/b".to_string(),
            ],
        );
        map.insert(
            "banana smoothie recipe".to_string(),
            vec!["https://food.example/smoothie".to_string()],
        );
        let clusters = cluster_by_serp_overlap(&map, 2);
        assert_eq!(clusters.len(), 2);
        assert_eq!(clusters[0].keywords.len(), 2);
        assert_eq!(clusters[1].keywords, vec!["banana smoothie recipe"]);
    }

    #[test]
    fn wikimedia_pageviews_parses_and_falls_back_offline() {
        let payload = r#"{"items":[{"views":120},{"views":80},{"views":50}]}"#;
        let ok = parse_wikimedia_pageviews("Rust", payload);
        assert!(ok.available);
        assert_eq!(ok.total_views, 250);
        assert_eq!(ok.days, 3);

        let rt = tokio::runtime::Runtime::new().expect("rt");
        let off = rt.block_on(fetch_wikimedia_pageviews(
            None, "Rust", "20260101", "20260131",
        ));
        assert!(!off.available);
        assert_eq!(off.total_views, 0);
    }

    #[test]
    fn heading_gap_report_identifies_covered_and_missing_questions() {
        let html = r#"
            <html><body>
                <h1>Rust Web Scraping Guide</h1>
                <h2>How to install rust scraper</h2>
                <h3>Performance benchmarks</h3>
            </body></html>
        "#;
        let sel = Selector::parse_bytes(html.as_bytes(), "https://example.com/", None);
        let questions = vec![
            "how to install rust scraper".to_string(),
            "rust scraper vs python scrapy".to_string(),
        ];
        let gap = heading_gap_report(&sel, &questions);
        assert_eq!(gap.existing_headings.len(), 3);
        assert_eq!(gap.covered_questions, vec!["how to install rust scraper"]);
        assert_eq!(gap.missing_questions, vec!["rust scraper vs python scrapy"]);
    }
}
