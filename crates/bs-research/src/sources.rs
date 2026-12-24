#![forbid(unsafe_code)]
//! Multi-source adapters (web, academic, local docs, and page hydration) for `bs-research`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use bs_core::traits::{ExtractOptions, Extractor, FetchRequest, Fetcher, SearchProvider};
use bs_extract::BeastExtractor;
use bs_local::{LocalSearchConfig, LocalSearchEngine, LocalSearchMode};
use bs_social::news::{NewsQuery, NewsSource, search_news};
use bs_social::papers::{PaperQuery, PaperSource, search_papers};
use bs_social::reddit::{RedditSearchQuery, RedditSort, RedditTime, search_reddit};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::cite::extract_publication_date;
use crate::decompose::extract_outbound_links;
use crate::rerank::{RankedBatch, derive_domain, normalize_doc_url};
use crate::types::{AngleQuery, ResearchAngle, ResearchDocument, ResearchResult, SourceKind};

const ACADEMIC_WEIGHT: f64 = 1.25;
const LOCAL_WEIGHT: f64 = 1.10;
const COMMUNITY_WEIGHT: f64 = 1.05;
const NEWS_WEIGHT: f64 = 1.10;
const MARKET_WEIGHT: f64 = 1.00;
const MAX_OUTBOUND_PER_DOC: usize = 6;

/// Executes a batch of angle queries concurrently against a [`SearchProvider`].
pub async fn fan_out_web(
    provider: Arc<dyn SearchProvider>,
    queries: &[AngleQuery],
    hits_per_query: usize,
) -> (Vec<RankedBatch>, Vec<String>, usize) {
    let mut set = JoinSet::new();
    for aq in queries {
        let p = Arc::clone(&provider);
        let q = aq.query.clone();
        let angle = aq.angle;
        let depth = aq.depth;
        set.spawn(async move { (angle, depth, q.clone(), p.search(&q, hits_per_query).await) });
    }

    let mut batches = Vec::new();
    let mut warnings = Vec::new();
    let mut count = 0usize;

    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((angle, depth, _q, Ok(res))) => {
                for (eng, reason) in res.unresponsive_engines {
                    warnings.push(format!("{eng}: {reason}"));
                }
                let docs: Vec<ResearchDocument> =
                    res.hits
                        .into_iter()
                        .map(|hit| {
                            let url = normalize_doc_url(&hit.url, SourceKind::Web);
                            let domain = derive_domain(&url, SourceKind::Web);
                            let (published_year, published_date) = extract_publication_date(
                                &format!("{} {} {}", url, hit.title, hit.snippet),
                            );
                            let outbound_links =
                                extract_outbound_links(&hit.snippet, MAX_OUTBOUND_PER_DOC);
                            ResearchDocument {
                                url,
                                domain,
                                title: hit.title,
                                snippet: hit.snippet,
                                body: String::new(),
                                source_kind: SourceKind::Web,
                                engine: hit.engine,
                                published_year,
                                published_date,
                                rrf_score: hit.score,
                                depth,
                                origin_angle: angle,
                                outbound_links,
                            }
                        })
                        .collect();
                count += docs.len();
                if !docs.is_empty() {
                    batches.push(RankedBatch {
                        weight: angle.rrf_weight(),
                        docs,
                    });
                }
            }
            Ok((angle, _depth, q, Err(err))) => {
                warnings.push(format!("web/{} ({}): {err}", angle.as_str(), q));
            }
            Err(err) => warnings.push(format!("web task failed: {err}")),
        }
    }

    (batches, warnings, count)
}

/// Fetches academic papers from arXiv, Europe PMC, and OpenAlex via `bs-social`.
pub async fn fetch_academic_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let pq = PaperQuery {
        query: query.to_string(),
        sources: vec![
            PaperSource::Arxiv,
            PaperSource::EuropePmc,
            PaperSource::OpenAlex,
        ],
        limit: limit.clamp(1, 15),
    };
    let resp = search_papers(fetcher, pq).await?;
    let warnings: Vec<String> = resp
        .warnings
        .into_iter()
        .map(|w| format!("academic: {w:?}"))
        .collect();
    let docs = resp
        .items
        .into_iter()
        .map(|p| {
            let url = normalize_doc_url(&p.url, SourceKind::Academic);
            let domain = derive_domain(&url, SourceKind::Academic);
            let published_date = p.year.map(|y| y.to_string());
            ResearchDocument {
                url,
                domain,
                title: p.title,
                snippet: p.abstract_text,
                body: String::new(),
                source_kind: SourceKind::Academic,
                engine: p.source,
                published_year: p.year,
                published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Papers,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    Ok((
        RankedBatch {
            weight: ACADEMIC_WEIGHT,
            docs,
        },
        warnings,
    ))
}

/// Searches optional local documentation roots via `bs-local` BM25 content search.
pub async fn fetch_local_batch(
    roots: &[PathBuf],
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let cfg = LocalSearchConfig {
        allow_local_roots: roots.to_vec(),
        limit: limit.clamp(1, 15),
        ..Default::default()
    };
    let engine = LocalSearchEngine::new(cfg);
    let resp = engine
        .search(roots, query, LocalSearchMode::ContentBm25)
        .await?;
    let docs = resp
        .content_hits
        .into_iter()
        .map(|h| {
            let path_str = h.path.to_string_lossy().replace('\\', "/");
            let url = format!("file://{path_str}");
            let title = h
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path_str.clone());
            ResearchDocument {
                url,
                domain: "local".to_string(),
                title,
                snippet: h.snippet.clone(),
                body: h.snippet,
                source_kind: SourceKind::Local,
                engine: "local".to_string(),
                published_year: None,
                published_date: None,
                rrf_score: f64::from(h.score),
                depth: 1,
                origin_angle: ResearchAngle::Overview,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    Ok((
        RankedBatch {
            weight: LOCAL_WEIGHT,
            docs,
        },
        resp.warnings,
    ))
}

/// Fetches Hacker News stories via `bs-social` Algolia adapter.
pub async fn fetch_hn_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let nq = NewsQuery {
        query: query.to_string(),
        sources: vec![NewsSource::HackerNews],
        feed_urls: Vec::new(),
        limit: limit.clamp(1, 15),
        country: None,
        topic: None,
        currency: None,
        impact: None,
    };
    let resp = search_news(fetcher, nq).await?;
    let warnings = resp
        .warnings
        .into_iter()
        .map(|w| format!("hn: {w:?}"))
        .collect();
    let docs = resp
        .items
        .into_iter()
        .map(|item| {
            let url = normalize_doc_url(&item.url, SourceKind::Web);
            let domain = derive_domain(&url, SourceKind::Web);
            let snippet = item.snippet;
            let (published_year, published_date) = item
                .published_at
                .as_deref()
                .map(extract_publication_date)
                .unwrap_or_else(|| {
                    extract_publication_date(&format!("{} {} {}", url, item.title, snippet))
                });
            ResearchDocument {
                url,
                domain,
                title: item.title,
                snippet,
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "hn".to_string(),
                published_year,
                published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Recency,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    Ok((
        RankedBatch {
            weight: COMMUNITY_WEIGHT,
            docs,
        },
        warnings,
    ))
}

/// Fetches news items from Google News RSS, Lobsters, and Dev.to via `bs-social`.
pub async fn fetch_news_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let nq = NewsQuery {
        query: query.to_string(),
        sources: vec![
            NewsSource::GoogleNews,
            NewsSource::Lobsters,
            NewsSource::DevTo,
        ],
        feed_urls: Vec::new(),
        limit: limit.clamp(1, 15),
        country: None,
        topic: None,
        currency: None,
        impact: None,
    };
    let resp = search_news(fetcher, nq).await?;
    let warnings = resp
        .warnings
        .into_iter()
        .map(|w| format!("news: {w:?}"))
        .collect();
    let docs = resp
        .items
        .into_iter()
        .map(|item| {
            let url = normalize_doc_url(&item.url, SourceKind::Web);
            let domain = derive_domain(&url, SourceKind::Web);
            let snippet = item.snippet;
            let (published_year, published_date) = item
                .published_at
                .as_deref()
                .map(extract_publication_date)
                .unwrap_or_else(|| {
                    extract_publication_date(&format!("{} {} {}", url, item.title, snippet))
                });
            ResearchDocument {
                url,
                domain,
                title: item.title,
                snippet,
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "news".to_string(),
                published_year,
                published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Recency,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    Ok((
        RankedBatch {
            weight: NEWS_WEIGHT,
            docs,
        },
        warnings,
    ))
}

/// Fetches Reddit posts via `bs-social`, mapping an optional time hint (`day`/`week`/`month`/`year`/`all`).
pub async fn fetch_reddit_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
    time_hint: &str,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let time = match time_hint {
        "hour" => RedditTime::Hour,
        "day" => RedditTime::Day,
        "week" => RedditTime::Week,
        "month" => RedditTime::Month,
        "year" => RedditTime::Year,
        _ => RedditTime::All,
    };
    let rq = RedditSearchQuery {
        query: query.to_string(),
        subreddit: None,
        sort: RedditSort::Relevance,
        time,
        limit: limit.clamp(1, 15),
        auth: bs_social::AuthFallbackConfig::default(),
        oauth_token: None,
        text_only: true,
    };
    let resp = search_reddit(fetcher, rq).await?;
    let warnings = resp
        .warnings
        .into_iter()
        .map(|w| format!("reddit: {w:?}"))
        .collect();
    let docs = resp
        .items
        .into_iter()
        .map(|post| {
            let url = normalize_doc_url(&post.url, SourceKind::Web);
            let domain = derive_domain(&url, SourceKind::Web);
            let snippet = post.selftext;
            let (published_year, published_date) = if post.created_utc > 0.0 {
                let days = (post.created_utc as i64).div_euclid(86_400);
                let date = epoch_days_to_ymd(days);
                extract_publication_date(&date)
            } else {
                extract_publication_date(&format!("{} {} {}", url, post.title, snippet))
            };
            ResearchDocument {
                url,
                domain,
                title: post.title,
                snippet,
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "reddit".to_string(),
                published_year,
                published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Critiques,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    Ok((
        RankedBatch {
            weight: COMMUNITY_WEIGHT,
            docs,
        },
        warnings,
    ))
}

/// Fetches public prediction market signals from Polymarket's zero-key Gamma search API.
pub async fn fetch_polymarket_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let search_url = format!(
        "https://gamma-api.polymarket.com/public-search?q={encoded}&limit_per_type={}",
        limit.clamp(1, 10)
    );
    let mut req = FetchRequest::get(search_url);
    req.timeout_ms = 6_000;
    req.max_bytes = 256 * 1024;
    let resp = fetcher.fetch(req).await?;
    let json: Value = match serde_json::from_slice(&resp.body) {
        Ok(v) => v,
        Err(err) => {
            return Ok((
                RankedBatch {
                    weight: MARKET_WEIGHT,
                    docs: Vec::new(),
                },
                vec![format!("polymarket: invalid json: {err}")],
            ));
        }
    };

    let mut docs = Vec::new();
    if let Some(events) = json.get("events").and_then(Value::as_array) {
        for ev in events.iter().take(limit.clamp(1, 10)) {
            let title = ev
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let slug = ev.get("slug").and_then(Value::as_str).unwrap_or("").trim();
            if title.is_empty() || slug.is_empty() {
                continue;
            }
            let url = format!("https://polymarket.com/event/{slug}");
            let desc = ev
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let date_raw = ev
                .get("startDate")
                .or_else(|| ev.get("endDate"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let (published_year, published_date) = extract_publication_date(date_raw);
            docs.push(ResearchDocument {
                url,
                domain: "polymarket.com".to_string(),
                title,
                snippet: desc,
                body: String::new(),
                source_kind: SourceKind::Web,
                engine: "polymarket".to_string(),
                published_year,
                published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Recency,
                outbound_links: Vec::new(),
            });
        }
    }

    Ok((
        RankedBatch {
            weight: MARKET_WEIGHT,
            docs,
        },
        Vec::new(),
    ))
}

fn epoch_days_to_ymd(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}")
}

/// Hydrates full page Markdown bodies for top selected web documents.
pub async fn hydrate_selected_bodies(
    fetcher: Arc<dyn Fetcher>,
    docs: &mut [ResearchDocument],
    max_pages: usize,
    warnings: &mut Vec<String>,
) {
    let extractor = BeastExtractor::new();
    let targets: Vec<(usize, String)> = docs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.source_kind == SourceKind::Web && d.body.is_empty())
        .take(max_pages)
        .map(|(i, d)| (i, d.url.clone()))
        .collect();

    let mut set = JoinSet::new();
    for (idx, url) in targets {
        let f = Arc::clone(&fetcher);
        set.spawn(async move {
            let mut req = FetchRequest::get(url.clone());
            req.timeout_ms = 8_000;
            req.max_bytes = 512 * 1024;
            (idx, url, f.fetch(req).await)
        });
    }

    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((idx, url, Ok(resp))) => {
                let text = resp
                    .text
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        extractor
                            .extract(&resp.body, &ExtractOptions::markdown(&url))
                            .ok()
                            .map(|p| p.text)
                    })
                    .unwrap_or_default();
                if !text.trim().is_empty() {
                    if docs[idx].outbound_links.is_empty() {
                        docs[idx].outbound_links =
                            extract_outbound_links(&text, MAX_OUTBOUND_PER_DOC);
                    }
                    docs[idx].body = text;
                }
            }
            Ok((_idx, url, Err(err))) => warnings.push(format!("fetch {url}: {err}")),
            Err(err) => warnings.push(format!("fetch task failed: {err}")),
        }
    }
}

/// Follows a bounded set of outbound links from top documents for depth expansion.
pub async fn hydrate_outbound_links(
    fetcher: Arc<dyn Fetcher>,
    docs: &[ResearchDocument],
    max_links: usize,
    depth: u8,
    warnings: &mut Vec<String>,
) -> Vec<ResearchDocument> {
    let existing: HashSet<&str> = docs.iter().map(|d| d.url.as_str()).collect();
    let mut urls = Vec::new();
    for doc in docs.iter().take(5) {
        for link in &doc.outbound_links {
            let norm = normalize_doc_url(link, SourceKind::Web);
            if !existing.contains(norm.as_str()) && !urls.contains(&norm) {
                urls.push(norm);
                if urls.len() >= max_links {
                    break;
                }
            }
        }
        if urls.len() >= max_links {
            break;
        }
    }

    let extractor = BeastExtractor::new();
    let mut out = Vec::new();
    for url in urls {
        let mut req = FetchRequest::get(url.clone());
        req.timeout_ms = 6_000;
        req.max_bytes = 256 * 1024;
        match fetcher.fetch(req).await {
            Ok(resp) => {
                let (title, body) =
                    match extractor.extract(&resp.body, &ExtractOptions::markdown(&url)) {
                        Ok(p) => (p.title, p.text),
                        Err(_) => (
                            resp.title.unwrap_or_else(|| url.clone()),
                            resp.text.unwrap_or_default(),
                        ),
                    };
                let (published_year, published_date) = extract_publication_date(&body);
                out.push(ResearchDocument {
                    domain: derive_domain(&url, SourceKind::Web),
                    url,
                    title,
                    snippet: body.chars().take(280).collect(),
                    body,
                    source_kind: SourceKind::Web,
                    engine: "outbound".to_string(),
                    published_year,
                    published_date,
                    rrf_score: 0.0,
                    depth,
                    origin_angle: ResearchAngle::Expansion,
                    outbound_links: Vec::new(),
                });
            }
            Err(err) => warnings.push(format!("outbound {url}: {err}")),
        }
    }
    out
}

/// Zero-key and optional scholarly API definitions supported by `bs-research`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScholarlySource {
    /// bioRxiv preprint API (`api.biorxiv.org`, zero-key, ~1 req/s).
    BioRxiv,
    /// medRxiv preprint API (`api.medrxiv.org`, zero-key, ~1 req/s).
    MedRxiv,
    /// Crossref REST API (`api.crossref.org/works`, zero-key polite pool with optional `mailto`).
    Crossref,
    /// alphaXiv (optional/BYOK only — NOT included in the default zero-key pool).
    AlphaXiv,
}

/// Default zero-key scholarly sources (explicitly excludes BYOK `AlphaXiv`).
pub const DEFAULT_ZERO_KEY_SCHOLARLY_SOURCES: &[ScholarlySource] = &[
    ScholarlySource::BioRxiv,
    ScholarlySource::MedRxiv,
    ScholarlySource::Crossref,
];

impl ScholarlySource {
    /// Stable lowercase identifier for provenance ledgers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BioRxiv => "biorxiv",
            Self::MedRxiv => "medrxiv",
            Self::Crossref => "crossref",
            Self::AlphaXiv => "alphaxiv",
        }
    }

    /// Returns `true` when the source works without any API key or OAuth token.
    #[must_use]
    pub const fn is_zero_key(self) -> bool {
        !matches!(self, Self::AlphaXiv)
    }
}

/// Normalized scholarly record parsed from bioRxiv, medRxiv, or Crossref.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScholarlyPaper {
    /// Paper title.
    pub title: String,
    /// Author names (`Last, First` or full display name).
    #[serde(default)]
    pub authors: Vec<String>,
    /// Abstract or short summary text.
    #[serde(default)]
    pub abstract_text: String,
    /// Canonical landing URL.
    pub url: String,
    /// Source API identifier (`biorxiv`, `medrxiv`, `crossref`).
    pub source_api: String,
    /// DOI identifier if present.
    #[serde(default)]
    pub doi: Option<String>,
    /// arXiv identifier if present.
    #[serde(default)]
    pub arxiv_id: Option<String>,
    /// Publication date string (`YYYY-MM-DD` or `YYYY`).
    #[serde(default)]
    pub published_date: Option<String>,
    /// Publication year if available.
    #[serde(default)]
    pub published_year: Option<u16>,
    /// License URI or SPDX-like label if available.
    #[serde(default)]
    pub license: Option<String>,
    /// Subject category if provided by the preprint server.
    #[serde(default)]
    pub category: Option<String>,
}

/// Builds the zero-key bioRxiv details endpoint URL (`max 100/page`).
#[must_use]
pub fn biorxiv_details_url(interval: &str, cursor: usize) -> String {
    format!(
        "https://api.biorxiv.org/details/biorxiv/{}/{}",
        interval.trim(),
        cursor
    )
}

/// Builds the zero-key medRxiv details endpoint URL (`max 100/page`).
#[must_use]
pub fn medrxiv_details_url(interval: &str, cursor: usize) -> String {
    format!(
        "https://api.medrxiv.org/details/medrxiv/{}/{}",
        interval.trim(),
        cursor
    )
}

/// Builds the Crossref works search URL, adding `mailto` for the polite pool when provided.
#[must_use]
pub fn crossref_works_url(query: &str, rows: usize, mailto: Option<&str>) -> String {
    let encoded_q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let clamped = rows.clamp(1, 100);
    let mut out = format!("https://api.crossref.org/works?query={encoded_q}&rows={clamped}");
    if let Some(m) = mailto.map(str::trim).filter(|s| !s.is_empty()) {
        let encoded_m: String = url::form_urlencoded::byte_serialize(m.as_bytes()).collect();
        out.push_str("&mailto=");
        out.push_str(&encoded_m);
    }
    out
}

/// Parses a bioRxiv or medRxiv `/details/{server}/{interval}/{cursor}` JSON payload.
pub fn parse_rxiv_json(body: &[u8], source_api: &str) -> Result<Vec<ScholarlyPaper>, String> {
    let json: Value = serde_json::from_slice(body).map_err(|e| format!("invalid json: {e}"))?;
    let Some(items) = json.get("collection").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let doi = item
            .get("doi")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let url = doi
            .as_deref()
            .map(|d| format!("https://doi.org/{d}"))
            .unwrap_or_default();
        let authors = item
            .get("authors")
            .and_then(Value::as_str)
            .map(|raw| {
                raw.split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let abstract_text = item
            .get("abstract")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let date = item
            .get("date")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let year = date
            .as_deref()
            .and_then(|d| d.get(0..4))
            .and_then(|y| y.parse::<u16>().ok());
        let license = item
            .get("license")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let category = item
            .get("category")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        out.push(ScholarlyPaper {
            title,
            authors,
            abstract_text,
            url,
            source_api: source_api.to_string(),
            doi,
            arxiv_id: None,
            published_date: date,
            published_year: year,
            license,
            category,
        });
    }
    Ok(out)
}

/// Parses a Crossref `/works` JSON payload into normalized [`ScholarlyPaper`] items.
pub fn parse_crossref_json(body: &[u8]) -> Result<Vec<ScholarlyPaper>, String> {
    let json: Value = serde_json::from_slice(body).map_err(|e| format!("invalid json: {e}"))?;
    let Some(items) = json
        .get("message")
        .and_then(|m| m.get("items"))
        .and_then(Value::as_array)
    else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let title = item
            .get("title")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let doi = item
            .get("DOI")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let url = item
            .get("URL")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| doi.as_deref().map(|d| format!("https://doi.org/{d}")))
            .unwrap_or_default();
        let authors = item
            .get("author")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        let given = a.get("given").and_then(Value::as_str).unwrap_or("").trim();
                        let family = a.get("family").and_then(Value::as_str).unwrap_or("").trim();
                        match (given.is_empty(), family.is_empty()) {
                            (true, true) => None,
                            (true, false) => Some(family.to_string()),
                            (false, true) => Some(given.to_string()),
                            (false, false) => Some(format!("{given} {family}")),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let abstract_text = item
            .get("abstract")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let (year, date) = extract_crossref_date(item);
        let license = item
            .get("license")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|l| l.get("URL"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        out.push(ScholarlyPaper {
            title,
            authors,
            abstract_text,
            url,
            source_api: ScholarlySource::Crossref.as_str().to_string(),
            doi,
            arxiv_id: None,
            published_date: date,
            published_year: year,
            license,
            category: None,
        });
    }
    Ok(out)
}

fn extract_crossref_date(item: &Value) -> (Option<u16>, Option<String>) {
    let parts = item
        .get("published-print")
        .or_else(|| item.get("published-online"))
        .or_else(|| item.get("issued"))
        .and_then(|d| d.get("date-parts"))
        .and_then(Value::as_array)
        .and_then(|rows| rows.first())
        .and_then(Value::as_array);
    let Some(parts) = parts else {
        return (None, None);
    };
    let year = parts
        .first()
        .and_then(Value::as_u64)
        .and_then(|y| u16::try_from(y).ok());
    let month = parts.get(1).and_then(Value::as_u64);
    let day = parts.get(2).and_then(Value::as_u64);
    let date = match (year, month, day) {
        (Some(y), Some(m), Some(d)) => Some(format!("{y:04}-{m:02}-{d:02}")),
        (Some(y), Some(m), None) => Some(format!("{y:04}-{m:02}")),
        (Some(y), None, None) => Some(format!("{y:04}")),
        _ => None,
    };
    (year, date)
}

/// Converts normalized [`ScholarlyPaper`] records into a ranked academic batch.
fn scholarly_to_batch(papers: Vec<ScholarlyPaper>, limit: usize) -> RankedBatch {
    let docs = papers
        .into_iter()
        .take(limit.clamp(1, 100))
        .map(|p| {
            let url = normalize_doc_url(&p.url, SourceKind::Academic);
            let domain = derive_domain(&url, SourceKind::Academic);
            ResearchDocument {
                url,
                domain,
                title: p.title,
                snippet: p.abstract_text,
                body: String::new(),
                source_kind: SourceKind::Academic,
                engine: p.source_api,
                published_year: p.published_year,
                published_date: p.published_date,
                rrf_score: 0.0,
                depth: 1,
                origin_angle: ResearchAngle::Papers,
                outbound_links: Vec::new(),
            }
        })
        .collect();
    RankedBatch {
        weight: ACADEMIC_WEIGHT,
        docs,
    }
}

/// Fetches bioRxiv preprints using the zero-key `/details/biorxiv/{interval}/{cursor}` endpoint.
pub async fn fetch_biorxiv_batch(
    fetcher: Arc<dyn Fetcher>,
    interval: &str,
    cursor: usize,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let mut req = FetchRequest::get(biorxiv_details_url(interval, cursor));
    req.timeout_ms = 8_000;
    req.max_bytes = 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    match parse_rxiv_json(&resp.body, ScholarlySource::BioRxiv.as_str()) {
        Ok(papers) => Ok((scholarly_to_batch(papers, limit), Vec::new())),
        Err(err) => Ok((
            RankedBatch {
                weight: ACADEMIC_WEIGHT,
                docs: Vec::new(),
            },
            vec![format!("biorxiv: {err}")],
        )),
    }
}

/// Fetches medRxiv preprints using the zero-key `/details/medrxiv/{interval}/{cursor}` endpoint.
pub async fn fetch_medrxiv_batch(
    fetcher: Arc<dyn Fetcher>,
    interval: &str,
    cursor: usize,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let mut req = FetchRequest::get(medrxiv_details_url(interval, cursor));
    req.timeout_ms = 8_000;
    req.max_bytes = 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    match parse_rxiv_json(&resp.body, ScholarlySource::MedRxiv.as_str()) {
        Ok(papers) => Ok((scholarly_to_batch(papers, limit), Vec::new())),
        Err(err) => Ok((
            RankedBatch {
                weight: ACADEMIC_WEIGHT,
                docs: Vec::new(),
            },
            vec![format!("medrxiv: {err}")],
        )),
    }
}

/// Fetches works from Crossref's zero-key API, using the polite pool when `mailto` is set.
pub async fn fetch_crossref_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
    mailto: Option<&str>,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let mut req = FetchRequest::get(crossref_works_url(query, limit, mailto));
    req.timeout_ms = 8_000;
    req.max_bytes = 1024 * 1024;
    let resp = fetcher.fetch(req).await?;
    match parse_crossref_json(&resp.body) {
        Ok(papers) => Ok((scholarly_to_batch(papers, limit), Vec::new())),
        Err(err) => Ok((
            RankedBatch {
                weight: ACADEMIC_WEIGHT,
                docs: Vec::new(),
            },
            vec![format!("crossref: {err}")],
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphaxiv_is_excluded_from_default_zero_key_pool() {
        assert!(!DEFAULT_ZERO_KEY_SCHOLARLY_SOURCES.contains(&ScholarlySource::AlphaXiv));
        assert!(DEFAULT_ZERO_KEY_SCHOLARLY_SOURCES.contains(&ScholarlySource::BioRxiv));
        assert!(DEFAULT_ZERO_KEY_SCHOLARLY_SOURCES.contains(&ScholarlySource::MedRxiv));
        assert!(DEFAULT_ZERO_KEY_SCHOLARLY_SOURCES.contains(&ScholarlySource::Crossref));
        assert!(!ScholarlySource::AlphaXiv.is_zero_key());
        assert!(ScholarlySource::BioRxiv.is_zero_key());
    }

    #[test]
    fn builds_biorxiv_medrxiv_and_crossref_urls() {
        assert_eq!(
            biorxiv_details_url("2026-01-01/2026-01-07", 0),
            "https://api.biorxiv.org/details/biorxiv/2026-01-01/2026-01-07/0"
        );
        assert_eq!(
            medrxiv_details_url("2026-02-01/2026-02-07", 100),
            "https://api.medrxiv.org/details/medrxiv/2026-02-01/2026-02-07/100"
        );
        assert_eq!(
            crossref_works_url("rust bm25", 10, None),
            "https://api.crossref.org/works?query=rust+bm25&rows=10"
        );
        assert_eq!(
            crossref_works_url("rust bm25", 10, Some("dev@example.org")),
            "https://api.crossref.org/works?query=rust+bm25&rows=10&mailto=dev%40example.org"
        );
    }

    #[test]
    fn parses_biorxiv_and_medrxiv_collection_json() {
        let payload = br#"{
            "collection": [{
                "title": "Sparse Retrieval in Genomics",
                "authors": "Ada Lovelace; Alan Turing",
                "abstract": "Evaluates BM25 variants on DNA corpora.",
                "doi": "10.1101/2026.01.01.123456",
                "date": "2026-01-05",
                "license": "cc_by_40",
                "category": "bioinformatics"
            }]
        }"#;
        let bio = parse_rxiv_json(payload, "biorxiv").expect("parse biorxiv");
        assert_eq!(bio.len(), 1);
        assert_eq!(bio[0].source_api, "biorxiv");
        assert_eq!(bio[0].authors, vec!["Ada Lovelace", "Alan Turing"]);
        assert_eq!(bio[0].published_year, Some(2026));
        assert_eq!(bio[0].url, "https://doi.org/10.1101/2026.01.01.123456");
        assert_eq!(bio[0].license.as_deref(), Some("cc_by_40"));

        let med = parse_rxiv_json(payload, "medrxiv").expect("parse medrxiv");
        assert_eq!(med[0].source_api, "medrxiv");
    }

    #[test]
    fn parses_crossref_works_json() {
        let payload = br#"{
            "message": {
                "items": [{
                    "title": ["Deterministic Citation Ledgers"],
                    "DOI": "10.1000/xyz123",
                    "URL": "https://doi.org/10.1000/xyz123",
                    "author": [{"given": "Grace", "family": "Hopper"}],
                    "issued": {"date-parts": [[2025, 11, 3]]},
                    "license": [{"URL": "https://creativecommons.org/licenses/by/4.0/"}]
                }]
            }
        }"#;
        let papers = parse_crossref_json(payload).expect("parse crossref");
        assert_eq!(papers.len(), 1);
        assert_eq!(papers[0].source_api, "crossref");
        assert_eq!(papers[0].title, "Deterministic Citation Ledgers");
        assert_eq!(papers[0].authors, vec!["Grace Hopper"]);
        assert_eq!(papers[0].published_year, Some(2025));
        assert_eq!(papers[0].published_date.as_deref(), Some("2025-11-03"));
        assert_eq!(
            papers[0].license.as_deref(),
            Some("https://creativecommons.org/licenses/by/4.0/")
        );
    }
}
