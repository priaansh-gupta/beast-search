//! Live documentation lookup (`bs docs`): library/version resolution,
//! `/llms.txt` & `/llms-full.txt` indexing, multi-format ingestion,
//! code-fence-safe chunking, and relevance scoring.

pub mod ingest;
pub mod llms;
pub mod resolve;

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use url::Url;

pub use ingest::{
    DocChunk, DocFormat, chunk_markdown, clean_mdx, convert_rst_to_markdown, detect_doc_format,
    ingest_document, score_chunk,
};
pub use llms::{LlmsEntry, LlmsIndex, parse_llms_txt, resolve_llms_links};
pub use resolve::{DocEcosystem, DocSource, detect_ecosystem, resolve_doc_targets};

/// Request parameters for live documentation lookup (`bs docs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocsRequest {
    /// Library name, RFC identifier, or direct documentation URL.
    pub target: String,
    /// Optional search query used to rank documentation chunks and `/llms.txt` links.
    pub query: String,
    /// Optional package/doc version pin.
    pub version: Option<String>,
    /// Optional explicit ecosystem (auto-detected when `None`).
    pub ecosystem: Option<DocEcosystem>,
    /// Maximum characters per returned chunk (default: 1,600).
    pub max_chunk_chars: usize,
    /// Maximum number of ranked chunks returned (default: 8).
    pub max_chunks: usize,
    /// Whether to probe `/llms.txt` and `/llms-full.txt` on the target host.
    pub probe_llms_txt: bool,
}

impl DocsRequest {
    /// Creates a new [`DocsRequest`] with sensible defaults.
    #[must_use]
    pub fn new(target: impl Into<String>, query: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            query: query.into(),
            version: None,
            ecosystem: None,
            max_chunk_chars: 1_600,
            max_chunks: 8,
            probe_llms_txt: true,
        }
    }
}

/// Complete documentation lookup response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocsResult {
    /// Original target identifier or URL.
    pub target: String,
    /// Optional resolved version.
    pub version: Option<String>,
    /// Resolved ecosystem (if non-URL target).
    pub ecosystem: Option<DocEcosystem>,
    /// Candidate sources resolved for this lookup.
    pub sources: Vec<DocSource>,
    /// Parsed `/llms.txt` index when discovered.
    pub llms_index: Option<LlmsIndex>,
    /// Top ranked code-fence-safe documentation chunks.
    pub chunks: Vec<DocChunk>,
}

/// Resolves documentation sources, probes `/llms.txt`, ingests pages, and returns ranked chunks.
pub async fn lookup_docs(fetcher: &dyn Fetcher, req: &DocsRequest) -> Result<DocsResult> {
    let target = req.target.trim();
    if target.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }

    let (ecosystem, sources) = if target.starts_with("http://") || target.starts_with("https://") {
        let llms_url = origin_llms_url(target, "/llms.txt");
        (
            req.ecosystem,
            vec![DocSource {
                ecosystem: req.ecosystem.unwrap_or(DocEcosystem::DocsRs),
                url: target.to_string(),
                llms_url,
                label: target.to_string(),
            }],
        )
    } else {
        let eco = req.ecosystem.unwrap_or_else(|| detect_ecosystem(target));
        (
            Some(eco),
            resolve_doc_targets(target, req.version.as_deref(), eco),
        )
    };

    let mut llms_index = None;
    let mut chunks = Vec::new();

    if req.probe_llms_txt
        && let Some(llms_url) = sources.iter().find_map(|s| s.llms_url.as_deref())
        && let Ok((body, _ct)) = fetch_bytes(fetcher, llms_url).await
    {
        let text = String::from_utf8_lossy(&body);
        let parsed = parse_llms_txt(&text, Some(llms_url));
        if parsed.is_full_text {
            chunks.extend(chunk_markdown(
                &text,
                llms_url,
                req.max_chunk_chars,
                &req.query,
            ));
        } else if !parsed.entries.is_empty() {
            let picked = resolve_llms_links(&parsed, &req.query, 3);
            for entry in picked {
                if let Ok((page_bytes, page_ct)) = fetch_bytes(fetcher, &entry.url).await {
                    let (_fmt, md) = ingest_document(&page_bytes, &entry.url, &page_ct);
                    chunks.extend(chunk_markdown(
                        &md,
                        &entry.url,
                        req.max_chunk_chars,
                        &req.query,
                    ));
                }
            }
        }
        llms_index = Some(parsed);
    }

    if chunks.is_empty() {
        for source in &sources {
            if let Ok((body, ct)) = fetch_bytes(fetcher, &source.url).await {
                let (_fmt, md) = ingest_document(&body, &source.url, &ct);
                chunks.extend(chunk_markdown(
                    &md,
                    &source.url,
                    req.max_chunk_chars,
                    &req.query,
                ));
                if !chunks.is_empty() {
                    break;
                }
            }
        }
    }

    chunks.sort_by(|a, b| b.score.total_cmp(&a.score));
    chunks.truncate(req.max_chunks.max(1));

    Ok(DocsResult {
        target: target.to_string(),
        version: req.version.clone(),
        ecosystem,
        sources,
        llms_index,
        chunks,
    })
}

fn origin_llms_url(raw: &str, path: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    url.join(path).ok().map(|u| u.to_string())
}

async fn fetch_bytes(fetcher: &dyn Fetcher, url: &str) -> Result<(Vec<u8>, String)> {
    let req = FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        headers: vec![("User-Agent".to_string(), "beast-search/0.1".to_string())],
        ..Default::default()
    };
    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }
    Ok((resp.body.to_vec(), resp.content_type))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;
    use std::collections::HashMap;

    struct MockFetcher(HashMap<String, (u16, String, &'static str)>);

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let (status, ct, body) = self
                .0
                .get(&req.url)
                .map(|(s, c, b)| (*s, c.clone(), *b))
                .unwrap_or_else(|| (404, "text/plain".to_string(), "not found"));
            Ok(FetchResponse {
                url: req.url,
                status,
                content_type: ct,
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(body.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn lookup_docs_uses_llms_txt_and_ranks_chunks() {
        let mut map = HashMap::new();
        map.insert(
            "https://example.dev/llms.txt".to_string(),
            (
                200,
                "text/plain".to_string(),
                "# Example\n## Guide\n- [Caching](/caching.md): Redis and memory caching\n",
            ),
        );
        map.insert(
            "https://example.dev/caching.md".to_string(),
            (
                200,
                "text/markdown".to_string(),
                "# Caching\nUse `Cache::new()` for in-memory caching.\n\n## Eviction\nLRU eviction policy.\n",
            ),
        );
        let fetcher = MockFetcher(map);
        let req = DocsRequest::new("https://example.dev/docs/", "caching eviction lru");
        let res = lookup_docs(&fetcher, &req).await.unwrap();
        assert!(res.llms_index.is_some());
        assert!(!res.chunks.is_empty());
        assert_eq!(res.chunks[0].heading, "Eviction");
    }
}
