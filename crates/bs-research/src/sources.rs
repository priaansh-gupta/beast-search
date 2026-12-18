#![forbid(unsafe_code)]
//! Multi-source adapters (web, academic, local docs, and page hydration) for `bs-research`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

use bs_core::traits::{ExtractOptions, Extractor, FetchRequest, Fetcher, SearchProvider};
use bs_extract::BeastExtractor;
use bs_local::{LocalSearchConfig, LocalSearchEngine, LocalSearchMode};
use bs_social::papers::{PaperQuery, PaperSource, search_papers};
use tokio::task::JoinSet;

use crate::cite::extract_publication_date;
use crate::decompose::extract_outbound_links;
use crate::rerank::{RankedBatch, derive_domain, normalize_doc_url};
use crate::types::{AngleQuery, ResearchAngle, ResearchDocument, ResearchResult, SourceKind};

const ACADEMIC_WEIGHT: f64 = 1.25;
const LOCAL_WEIGHT: f64 = 1.10;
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
