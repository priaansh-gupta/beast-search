#![forbid(unsafe_code)]
//! Multi-source adapters (web, academic, local docs, and page hydration) for `bs-research`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bs_core::traits::{ExtractOptions, Extractor, FetchRequest, Fetcher, SearchProvider};
use bs_extract::BeastExtractor;
use bs_local::{LocalSearchConfig, LocalSearchEngine, LocalSearchMode};
use bs_social::legal::{LegalQuery, search_legal};
use bs_social::news::{NewsQuery, NewsSource, search_news};
use bs_social::papers::{PaperQuery, PaperSource, search_papers};
use bs_social::patents::{PatentQuery, search_patents};
use bs_social::reddit::{RedditSearchQuery, RedditSort, RedditTime, search_reddit};
use bs_social::safety::{SafetyCategory, SafetyQuery, search_safety};
use bs_social::youtube::search_youtube;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::cite::extract_publication_date;
use crate::decompose::extract_outbound_links;
use crate::rerank::{RankedBatch, derive_domain, normalize_doc_url};
use crate::router::{ResearchIntent, RouteDecision};
use crate::types::{AngleQuery, ResearchAngle, ResearchDocument, ResearchResult, SourceKind};
use crate::window::{CivilDate, DateMatch, DateRange, DurationSpec};

const ACADEMIC_WEIGHT: f64 = 1.25;
const LOCAL_WEIGHT: f64 = 1.10;
const COMMUNITY_WEIGHT: f64 = 1.05;
const NEWS_WEIGHT: f64 = 1.10;
const MARKET_WEIGHT: f64 = 1.00;
const VERTICAL_WEIGHT: f64 = 1.15;
const VERTICAL_LEG_TIMEOUT: Duration = Duration::from_secs(5);
const VERTICAL_DEADLINE: Duration = Duration::from_secs(6);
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

/// Builds the [`PaperQuery`] for [`fetch_academic_batch`] across all 4 zero-key paper sources.
#[must_use]
pub fn academic_paper_query(query: &str, limit: usize) -> PaperQuery {
    PaperQuery {
        query: query.to_string(),
        sources: vec![
            PaperSource::Arxiv,
            PaperSource::EuropePmc,
            PaperSource::OpenAlex,
            PaperSource::SemanticScholar,
        ],
        limit: limit.clamp(1, 15),
    }
}

/// Retains documents whose publication date/year falls inside `range` (or is undated).
pub fn filter_docs_by_date_range(docs: &mut Vec<ResearchDocument>, range: &DateRange) {
    docs.retain(|doc| {
        matches!(
            range.matches_doc(doc.published_date.as_deref(), doc.published_year),
            DateMatch::InRange | DateMatch::Undated
        )
    });
}

/// Fetches academic papers from arXiv, Europe PMC, OpenAlex, and Semantic Scholar via `bs-social`.
pub async fn fetch_academic_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> ResearchResult<(RankedBatch, Vec<String>)> {
    let pq = academic_paper_query(query, limit);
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

fn path_to_file_url(path: &std::path::Path) -> String {
    url::Url::from_file_path(path)
        .map(String::from)
        .unwrap_or_else(|()| {
            let path_str = path.to_string_lossy().replace('\\', "/");
            let encoded = path_str
                .replace('%', "%25")
                .replace(' ', "%20")
                .replace('#', "%23")
                .replace('?', "%3F");
            if encoded.starts_with('/') {
                format!("file://{encoded}")
            } else {
                format!("file:///{encoded}")
            }
        })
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
            let url = path_to_file_url(&h.path);
            let title = h
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| h.path.to_string_lossy().replace('\\', "/"));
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
    fetch_hn_batch_with_range(fetcher, query, limit, None).await
}

/// Fetches Hacker News stories via `bs-social` Algolia adapter and applies an optional [`DateRange`] filter.
pub async fn fetch_hn_batch_with_range(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
    date_range: Option<&DateRange>,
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
        window: None,
        days: None,
        since: None,
        until: None,
    };
    let resp = search_news(fetcher, nq).await?;
    let warnings = resp
        .warnings
        .into_iter()
        .map(|w| format!("hn: {w:?}"))
        .collect();
    let mut docs: Vec<ResearchDocument> = resp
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
    if let Some(range) = date_range {
        filter_docs_by_date_range(&mut docs, range);
    }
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
    fetch_news_batch_with_range(fetcher, query, limit, None).await
}

/// Fetches news items from Google News RSS, Lobsters, and Dev.to via `bs-social` and applies an optional [`DateRange`] filter.
pub async fn fetch_news_batch_with_range(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
    date_range: Option<&DateRange>,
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
        window: None,
        days: None,
        since: None,
        until: None,
    };
    let resp = search_news(fetcher, nq).await?;
    let warnings = resp
        .warnings
        .into_iter()
        .map(|w| format!("news: {w:?}"))
        .collect();
    let mut docs: Vec<ResearchDocument> = resp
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
    if let Some(range) = date_range {
        filter_docs_by_date_range(&mut docs, range);
    }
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
                let trimmed = text.trim();
                let min_useful = docs[idx].snippet.len().min(60);
                if !trimmed.is_empty() && trimmed.len() >= min_useful {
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
            .map(strip_inline_markup)
            .unwrap_or_default();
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
            .map(strip_inline_markup)
            .unwrap_or_default();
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
            .map(strip_inline_markup)
            .unwrap_or_default();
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

fn strip_inline_markup(raw: &str) -> String {
    let mut no_tags = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<'
            && i + 1 < bytes.len()
            && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'/')
            && let Some(rel_end) = raw[i..].find('>')
        {
            i += rel_end + 1;
            continue;
        }
        if let Some(ch) = raw[i..].chars().next() {
            no_tags.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    let decoded = no_tags
        .replace("O_ST_ABS", " ")
        .replace("C_ST_ABS", " ")
        .replace("O_ST_SEC", " ")
        .replace("C_ST_SEC", " ")
        .replace("[&ge;]", "≥")
        .replace("[&le;]", "≤")
        .replace("[&lt;]", "<")
        .replace("[&gt;]", ">")
        .replace("[&amp;]", "&")
        .replace("[&plusmn;]", "±")
        .replace("[&times;]", "×")
        .replace("[&ndash;]", "–")
        .replace("[&mdash;]", "—")
        .replace("&ge;", "≥")
        .replace("&le;", "≤")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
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

/// Activates the zero-key `crossref`, `biorxiv`, and `medrxiv` scholarly adapters concurrently.
///
/// bioRxiv and medRxiv are interval-based APIs, so returned preprints are filtered by
/// non-stopword query token overlap to avoid polluting unrelated research queries.
pub async fn fetch_scholarly_extras_batch(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Vec<RankedBatch>, Vec<String>) {
    let today = CivilDate::today_utc();
    let start = DurationSpec::parse("30d")
        .ok()
        .flatten()
        .map_or(today, |d| today.subtract(d));
    let interval = format!("{start}/{today}");
    let capped = limit.clamp(1, 15);
    let tokens = query_filter_tokens(query);

    let (crossref_res, biorxiv_res, medrxiv_res) = tokio::join!(
        tokio::time::timeout(
            VERTICAL_LEG_TIMEOUT,
            fetch_crossref_batch(Arc::clone(&fetcher), query, capped, None),
        ),
        tokio::time::timeout(
            VERTICAL_LEG_TIMEOUT,
            fetch_biorxiv_batch(Arc::clone(&fetcher), &interval, 0, 25),
        ),
        tokio::time::timeout(
            VERTICAL_LEG_TIMEOUT,
            fetch_medrxiv_batch(Arc::clone(&fetcher), &interval, 0, 25),
        ),
    );

    let mut batches = Vec::new();
    let mut warnings = Vec::new();

    match crossref_res {
        Ok(Ok((batch, w))) => {
            if !batch.docs.is_empty() {
                batches.push(batch);
            }
            warnings.extend(w);
        }
        Ok(Err(err)) => warnings.push(format!("crossref: {err}")),
        Err(_) => warnings.push("crossref: timed out".to_string()),
    }

    for (name, res) in [("biorxiv", biorxiv_res), ("medrxiv", medrxiv_res)] {
        match res {
            Ok(Ok((mut batch, w))) => {
                if !tokens.is_empty() {
                    batch.docs.retain(|doc| {
                        let hay = format!("{} {}", doc.title, doc.snippet).to_ascii_lowercase();
                        tokens.iter().any(|t| hay.contains(t.as_str()))
                    });
                }
                batch.docs.truncate(capped);
                if !batch.docs.is_empty() {
                    batches.push(batch);
                }
                warnings.extend(w);
            }
            Ok(Err(err)) => warnings.push(format!("{name}: {err}")),
            Err(_) => warnings.push(format!("{name}: timed out")),
        }
    }

    (batches, warnings)
}

/// Identifies specialized zero-key vertical backends to activate from a [`RouteDecision`].
#[must_use]
pub fn select_vertical_intents(route: &RouteDecision) -> Vec<&'static str> {
    let mut selected = Vec::new();
    let has_tool = |name: &str| {
        route.tool_plan.iter().any(|t| t == name) || route.backends.iter().any(|b| b == name)
    };

    if route.intent == ResearchIntent::EntityThreat
        && route.matched_signals.iter().any(|s| {
            matches!(
                s.as_str(),
                "cve-"
                    | "vulnerability"
                    | "exploit"
                    | "zero-day"
                    | "breach"
                    | "ransomware"
                    | "malware"
            )
        })
    {
        selected.push("vuln");
    }
    for name in [
        "legal", "safety", "patents", "youtube", "docs", "git", "pkg",
    ] {
        if has_tool(name) {
            selected.push(name);
        }
    }
    selected
}

/// Routes specialized vertical intents (`vuln`, `legal`, `safety`, `patents`, `youtube`, `docs`, `git`, `pkg`)
/// concurrently with bounded per-leg timeouts and an overall tier deadline.
pub async fn fetch_vertical_batches(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    route: &RouteDecision,
    limit: usize,
) -> (Vec<RankedBatch>, Vec<String>) {
    let verticals = select_vertical_intents(route);
    if verticals.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let capped = limit.clamp(1, 10);
    let mut set: JoinSet<(&'static str, Option<RankedBatch>, Vec<String>)> = JoinSet::new();

    for vertical in verticals {
        let f = Arc::clone(&fetcher);
        let q = query.to_string();
        set.spawn(async move {
            let fut = async move {
                match vertical {
                    "vuln" => fetch_vuln_vertical(f, &q, capped).await,
                    "legal" => fetch_legal_vertical(f, &q, capped).await,
                    "safety" => fetch_safety_vertical(f, &q, capped).await,
                    "patents" => fetch_patents_vertical(f, &q, capped).await,
                    "youtube" => fetch_youtube_vertical(f, &q, capped).await,
                    "docs" => fetch_docs_vertical(f, &q, capped).await,
                    "git" => fetch_git_vertical(f, &q, capped).await,
                    "pkg" => fetch_pkg_vertical(f, &q, capped).await,
                    _ => (None, Vec::new()),
                }
            };
            match tokio::time::timeout(VERTICAL_LEG_TIMEOUT, fut).await {
                Ok((batch, w)) => (vertical, batch, w),
                Err(_) => (
                    vertical,
                    None,
                    vec![format!(
                        "{vertical}: timed out after {}ms",
                        VERTICAL_LEG_TIMEOUT.as_millis()
                    )],
                ),
            }
        });
    }

    let mut batches = Vec::new();
    let mut warnings = Vec::new();
    let deadline = tokio::time::Instant::now() + VERTICAL_DEADLINE;
    loop {
        match tokio::time::timeout_at(deadline, set.join_next()).await {
            Ok(Some(Ok((_v, Some(batch), w)))) => {
                if !batch.docs.is_empty() {
                    batches.push(batch);
                }
                warnings.extend(w);
            }
            Ok(Some(Ok((_v, None, w)))) => warnings.extend(w),
            Ok(Some(Err(err))) => warnings.push(format!("vertical task failed: {err}")),
            Ok(None) => break,
            Err(_) => {
                set.abort_all();
                warnings.push(format!(
                    "vertical router deadline reached ({}ms); returning partial results",
                    VERTICAL_DEADLINE.as_millis()
                ));
                break;
            }
        }
    }

    (batches, warnings)
}

fn query_filter_tokens(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|t| t.len() >= 4)
        .filter(|t| {
            !matches!(
                t.as_str(),
                "what"
                    | "with"
                    | "from"
                    | "that"
                    | "this"
                    | "about"
                    | "into"
                    | "have"
                    | "been"
                    | "more"
                    | "best"
            )
        })
        .collect()
}

fn make_vertical_doc(
    url: String,
    title: String,
    snippet: String,
    engine: &str,
    angle: ResearchAngle,
    published_date_hint: Option<&str>,
) -> ResearchDocument {
    let url = normalize_doc_url(&url, SourceKind::Web);
    let domain = derive_domain(&url, SourceKind::Web);
    let (published_year, published_date) = published_date_hint
        .map(extract_publication_date)
        .unwrap_or_else(|| extract_publication_date(&format!("{url} {title} {snippet}")));
    ResearchDocument {
        url,
        domain,
        title,
        snippet,
        body: String::new(),
        source_kind: SourceKind::Web,
        engine: engine.to_string(),
        published_year,
        published_date,
        rrf_score: 0.0,
        depth: 1,
        origin_angle: angle,
        outbound_links: Vec::new(),
    }
}

async fn fetch_vuln_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!(
        "https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch={encoded}&resultsPerPage={limit}"
    );
    let mut req = FetchRequest::get(url);
    req.timeout_ms = 4_500;
    req.allow_fallbacks = false;
    req.max_bytes = 512 * 1024;
    let Ok(resp) = fetcher.fetch(req).await else {
        return (None, Vec::new());
    };
    if resp.status >= 400 {
        return (None, vec![format!("vuln: HTTP {}", resp.status)]);
    }
    let Ok(json) = serde_json::from_slice::<Value>(&resp.body) else {
        return (None, Vec::new());
    };
    let docs: Vec<ResearchDocument> = json
        .get("vulnerabilities")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(limit)
                .filter_map(|row| {
                    let cve = row.get("cve")?;
                    let id = cve.get("id").and_then(Value::as_str)?.trim();
                    let desc = cve
                        .get("descriptions")
                        .and_then(Value::as_array)
                        .and_then(|arr| {
                            arr.iter()
                                .find(|d| d.get("lang").and_then(Value::as_str) == Some("en"))
                        })
                        .and_then(|d| d.get("value"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let published = cve.get("published").and_then(Value::as_str);
                    Some(make_vertical_doc(
                        format!("https://nvd.nist.gov/vuln/detail/{id}"),
                        id.to_string(),
                        desc.to_string(),
                        "vuln",
                        ResearchAngle::Critiques,
                        published,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let batch = (!docs.is_empty()).then_some(RankedBatch {
        weight: VERTICAL_WEIGHT,
        docs,
    });
    (batch, Vec::new())
}

async fn fetch_legal_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let mut lq = LegalQuery::new(query);
    lq.limit = limit;
    match search_legal(fetcher, lq).await {
        Ok(report) => {
            let docs: Vec<ResearchDocument> = report
                .items
                .into_iter()
                .take(limit)
                .filter(|d| !d.url.is_empty())
                .map(|d| {
                    make_vertical_doc(
                        d.url,
                        d.title,
                        d.summary,
                        "legal",
                        ResearchAngle::Papers,
                        d.published.as_deref(),
                    )
                })
                .collect();
            let batch = (!docs.is_empty()).then_some(RankedBatch {
                weight: VERTICAL_WEIGHT,
                docs,
            });
            (batch, Vec::new())
        }
        Err(err) => (None, vec![format!("legal: {err}")]),
    }
}

async fn fetch_safety_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let mut sq = SafetyQuery::new(query, SafetyCategory::All);
    sq.limit = limit;
    match search_safety(fetcher, sq).await {
        Ok(report) => {
            let docs: Vec<ResearchDocument> = report
                .items
                .into_iter()
                .take(limit)
                .filter_map(|r| {
                    let url = r.url.filter(|u| !u.is_empty())?;
                    Some(make_vertical_doc(
                        url,
                        r.title,
                        r.summary,
                        "safety",
                        ResearchAngle::Critiques,
                        r.published.as_deref(),
                    ))
                })
                .collect();
            let batch = (!docs.is_empty()).then_some(RankedBatch {
                weight: VERTICAL_WEIGHT,
                docs,
            });
            (batch, Vec::new())
        }
        Err(err) => (None, vec![format!("safety: {err}")]),
    }
}

async fn fetch_patents_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let mut pq = PatentQuery::new(query);
    pq.limit = limit;
    match search_patents(fetcher, pq).await {
        Ok(resp) => {
            let docs: Vec<ResearchDocument> = resp
                .items
                .into_iter()
                .take(limit)
                .filter(|p| !p.url.is_empty())
                .map(|p| {
                    make_vertical_doc(
                        p.url,
                        p.title,
                        p.abstract_text,
                        "patents",
                        ResearchAngle::Papers,
                        p.pub_date.as_deref(),
                    )
                })
                .collect();
            let batch = (!docs.is_empty()).then_some(RankedBatch {
                weight: VERTICAL_WEIGHT,
                docs,
            });
            (batch, Vec::new())
        }
        Err(err) => (None, vec![format!("patents: {err}")]),
    }
}

async fn fetch_youtube_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    match search_youtube(fetcher, query, limit).await {
        Ok(resp) => {
            let docs: Vec<ResearchDocument> = resp
                .items
                .into_iter()
                .take(limit)
                .filter(|v| !v.url.is_empty())
                .map(|v| {
                    let snippet = format!(
                        "{} {} {}",
                        v.channel,
                        v.views_text.as_deref().unwrap_or(""),
                        v.published_text.as_deref().unwrap_or("")
                    )
                    .trim()
                    .to_string();
                    make_vertical_doc(
                        v.url,
                        v.title,
                        snippet,
                        "youtube",
                        ResearchAngle::Overview,
                        v.published_text.as_deref(),
                    )
                })
                .collect();
            let batch = (!docs.is_empty()).then_some(RankedBatch {
                weight: MARKET_WEIGHT,
                docs,
            });
            (batch, Vec::new())
        }
        Err(err) => (None, vec![format!("youtube: {err}")]),
    }
}

async fn fetch_docs_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!("https://docs.rs/releases/search?query={encoded}&paginate=1");
    let mut req = FetchRequest::get(url);
    req.timeout_ms = 4_500;
    req.allow_fallbacks = false;
    req.max_bytes = 256 * 1024;
    req.headers
        .push(("Accept".to_string(), "application/json".to_string()));
    let Ok(resp) = fetcher.fetch(req).await else {
        return (None, Vec::new());
    };
    if resp.status >= 400 {
        return (None, Vec::new());
    }
    let Ok(json) = serde_json::from_slice::<Value>(&resp.body) else {
        return (None, Vec::new());
    };
    let docs: Vec<ResearchDocument> = json
        .get("results")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(limit)
                .filter_map(|item| {
                    let name = item.get("name").and_then(Value::as_str)?.trim();
                    let version = item
                        .get("version")
                        .and_then(Value::as_str)
                        .unwrap_or("latest");
                    let desc = item
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    Some(make_vertical_doc(
                        format!("https://docs.rs/{name}/{version}"),
                        format!("{name} {version} docs"),
                        desc.to_string(),
                        "docs",
                        ResearchAngle::Overview,
                        None,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let batch = (!docs.is_empty()).then_some(RankedBatch {
        weight: VERTICAL_WEIGHT,
        docs,
    });
    (batch, Vec::new())
}

async fn fetch_git_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!("https://api.github.com/search/repositories?q={encoded}&per_page={limit}");
    let mut req = FetchRequest::get(url);
    req.timeout_ms = 4_500;
    req.allow_fallbacks = false;
    req.max_bytes = 512 * 1024;
    req.headers.push((
        "Accept".to_string(),
        "application/vnd.github+json".to_string(),
    ));
    req.headers.push((
        "User-Agent".to_string(),
        concat!(
            "beast-search/",
            env!("CARGO_PKG_VERSION"),
            " (research-router)"
        )
        .to_string(),
    ));
    let Ok(resp) = fetcher.fetch(req).await else {
        return (None, Vec::new());
    };
    if resp.status >= 400 {
        return (None, Vec::new());
    }
    let Ok(json) = serde_json::from_slice::<Value>(&resp.body) else {
        return (None, Vec::new());
    };
    let docs: Vec<ResearchDocument> = json
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(limit)
                .filter_map(|item| {
                    let html_url = item.get("html_url").and_then(Value::as_str)?.trim();
                    let full_name = item.get("full_name").and_then(Value::as_str)?.trim();
                    let desc = item
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let stars = item
                        .get("stargazers_count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let pushed = item.get("pushed_at").and_then(Value::as_str);
                    Some(make_vertical_doc(
                        html_url.to_string(),
                        format!("{full_name} ({stars} stars)"),
                        desc.to_string(),
                        "git",
                        ResearchAngle::Overview,
                        pushed,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let batch = (!docs.is_empty()).then_some(RankedBatch {
        weight: VERTICAL_WEIGHT,
        docs,
    });
    (batch, Vec::new())
}

async fn fetch_pkg_vertical(
    fetcher: Arc<dyn Fetcher>,
    query: &str,
    limit: usize,
) -> (Option<RankedBatch>, Vec<String>) {
    let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    let url = format!("https://crates.io/api/v1/crates?q={encoded}&per_page={limit}");
    let mut req = FetchRequest::get(url);
    req.timeout_ms = 4_500;
    req.allow_fallbacks = false;
    req.max_bytes = 512 * 1024;
    req.headers.push((
        "User-Agent".to_string(),
        concat!(
            "beast-search/",
            env!("CARGO_PKG_VERSION"),
            " (research-router)"
        )
        .to_string(),
    ));
    let Ok(resp) = fetcher.fetch(req).await else {
        return (None, Vec::new());
    };
    if resp.status >= 400 {
        return (None, Vec::new());
    }
    let Ok(json) = serde_json::from_slice::<Value>(&resp.body) else {
        return (None, Vec::new());
    };
    let docs: Vec<ResearchDocument> = json
        .get("crates")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(limit)
                .filter_map(|item| {
                    let name = item.get("name").and_then(Value::as_str)?.trim();
                    let version = item
                        .get("newest_version")
                        .or_else(|| item.get("max_version"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let desc = item
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim();
                    let updated = item.get("updated_at").and_then(Value::as_str);
                    Some(make_vertical_doc(
                        format!("https://crates.io/crates/{name}"),
                        format!("{name} {version}"),
                        desc.to_string(),
                        "pkg",
                        ResearchAngle::Overview,
                        updated,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let batch = (!docs.is_empty()).then_some(RankedBatch {
        weight: VERTICAL_WEIGHT,
        docs,
    });
    (batch, Vec::new())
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
                    "abstract": "<jats:p>We introduce <sc>ConLoc</sc> &amp; deterministic ledgers.</jats:p>",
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
        assert_eq!(
            papers[0].abstract_text,
            "We introduce ConLoc & deterministic ledgers."
        );
        assert_eq!(papers[0].authors, vec!["Grace Hopper"]);
        assert_eq!(papers[0].published_year, Some(2025));
        assert_eq!(papers[0].published_date.as_deref(), Some("2025-11-03"));
        assert_eq!(
            papers[0].license.as_deref(),
            Some("https://creativecommons.org/licenses/by/4.0/")
        );
    }

    #[test]
    fn parse_rxiv_json_strips_medrxiv_jats_markup_and_abstract_markers() {
        let payload = br#"{
            "collection": [{
                "title": "<sc>SARS-CoV-2</sc> Incidence &amp; Risk",
                "authors": "Jane Doe",
                "abstract": "O_ST_ABS<jats:title>Background</jats:title><jats:p>Patients aged [&ge;] 18 years with <sc>COVID-19</sc> (a < 5) showed [&le;] 2% risk.</jats:p>C_ST_ABS",
                "doi": "10.1101/2026.02.01.000001",
                "date": "2026-02-01"
            }]
        }"#;
        let papers = parse_rxiv_json(payload, "medrxiv").expect("parse medrxiv");
        assert_eq!(papers.len(), 1);
        assert_eq!(papers[0].title, "SARS-CoV-2 Incidence & Risk");
        assert_eq!(
            papers[0].abstract_text,
            "BackgroundPatients aged ≥ 18 years with COVID-19 (a < 5) showed ≤ 2% risk."
        );
        assert!(!papers[0].abstract_text.contains("<sc>"));
        assert!(!papers[0].abstract_text.contains("[&ge;]"));
        assert!(!papers[0].abstract_text.contains("O_ST_ABS"));
        assert!(!papers[0].abstract_text.contains("C_ST_ABS"));
    }

    #[test]
    fn academic_batch_config_includes_semantic_scholar() {
        let pq = academic_paper_query("sparse retrieval", 25);
        assert_eq!(pq.limit, 15);
        assert!(pq.sources.contains(&PaperSource::Arxiv));
        assert!(pq.sources.contains(&PaperSource::EuropePmc));
        assert!(pq.sources.contains(&PaperSource::OpenAlex));
        assert!(pq.sources.contains(&PaperSource::SemanticScholar));
    }

    #[tokio::test]
    async fn hn_and_news_batches_filter_by_date_range() {
        struct MockFeedFetcher;

        #[async_trait::async_trait]
        impl Fetcher for MockFeedFetcher {
            async fn fetch(
                &self,
                req: FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                let body = if req.url.contains("hn.algolia.com") {
                    r#"{
                        "hits": [
                            {
                                "objectID": "1",
                                "title": "Old Rust Release",
                                "url": "https://example.org/old-hn",
                                "created_at": "2024-01-10T00:00:00Z"
                            },
                            {
                                "objectID": "2",
                                "title": "Fresh Rust Release",
                                "url": "https://example.org/fresh-hn",
                                "created_at": "2026-06-15T00:00:00Z"
                            }
                        ]
                    }"#
                } else if req.url.contains("dev.to") {
                    r#"[
                        {
                            "title": "Old DevTo Article",
                            "url": "https://dev.to/old-post",
                            "description": "old",
                            "published_at": "2023-05-01T00:00:00Z"
                        },
                        {
                            "title": "Recent DevTo Article",
                            "url": "https://dev.to/recent-post",
                            "description": "fresh",
                            "published_at": "2026-06-20T00:00:00Z"
                        }
                    ]"#
                } else if req.url.contains("news.google.com") {
                    "<rss><channel></channel></rss>"
                } else {
                    "[]"
                };
                Ok(bs_core::traits::FetchResponse {
                    url: req.url,
                    status: 200,
                    content_type: "application/json".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: bytes::Bytes::from(body),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                })
            }
        }

        let range = DateRange {
            from: CivilDate::new(2026, 1, 1),
            to: CivilDate::new(2026, 12, 31),
            label: "range:2026-01-01..2026-12-31".to_string(),
        };
        let fetcher: Arc<dyn Fetcher> = Arc::new(MockFeedFetcher);

        let (hn_batch, _) =
            fetch_hn_batch_with_range(Arc::clone(&fetcher), "rust", 10, Some(&range))
                .await
                .expect("hn batch");
        assert_eq!(hn_batch.docs.len(), 1);
        assert_eq!(hn_batch.docs[0].title, "Fresh Rust Release");

        let (news_batch, _) = fetch_news_batch_with_range(fetcher, "rust", 10, Some(&range))
            .await
            .expect("news batch");
        assert_eq!(news_batch.docs.len(), 1);
        assert_eq!(news_batch.docs[0].title, "Recent DevTo Article");
    }

    #[test]
    fn path_to_file_url_uses_triple_slash_and_encodes_spaces() {
        let path = if cfg!(windows) {
            std::path::Path::new(r"C:\My Docs\report 1.md")
        } else {
            std::path::Path::new("/tmp/My Docs/report 1.md")
        };
        let url = path_to_file_url(path);
        assert!(url.starts_with("file:///"), "expected file:///, got {url}");
        assert!(
            url.contains("My%20Docs/report%201.md"),
            "unencoded spaces in {url}"
        );
        assert!(!url.contains(' '), "raw space in {url}");
    }

    #[test]
    fn path_to_file_url_encodes_special_chars_in_relative_fallback() {
        let rel = std::path::Path::new("My Folder/100% draft#sec?v=2.md");
        let url = path_to_file_url(rel);
        assert!(url.starts_with("file:///"), "expected file:///, got {url}");
        assert!(
            url.contains("My%20Folder/100%25%20draft%23sec%3Fv=2.md"),
            "expected encoded relative fallback URL, got {url}"
        );
        assert!(!url.contains(' '), "raw space in {url}");
        assert!(!url.contains('#'), "raw '#' in {url}");
        assert!(!url.contains('?'), "raw '?' in {url}");
    }
}
