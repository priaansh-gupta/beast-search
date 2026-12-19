#![forbid(unsafe_code)]
//! Academic paper search across arXiv, OpenAlex, Semantic Scholar, and Europe PMC (`bs papers`).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    api_get, decode_xml_entities, elapsed_ms, encode_param, error_to_diagnostic, extract_attr,
    extract_blocks, extract_tag_text, fetch_json, fetch_text, truncate_chars,
};

/// Academic literature providers for `bs papers`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperSource {
    /// arXiv Atom API.
    Arxiv,
    /// OpenAlex REST API.
    OpenAlex,
    /// Semantic Scholar Graph API.
    SemanticScholar,
    /// Europe PMC REST API.
    EuropePmc,
}

impl PaperSource {
    /// All 4 built-in academic sources.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Arxiv,
            Self::OpenAlex,
            Self::SemanticScholar,
            Self::EuropePmc,
        ]
    }
}

/// Query parameters for `bs papers`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaperQuery {
    /// Research topic, title, or author query.
    pub query: String,
    /// Sources to query (defaults to all 4).
    #[serde(default)]
    pub sources: Vec<PaperSource>,
    /// Maximum results per source.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

const fn default_limit() -> usize {
    10
}

impl PaperQuery {
    /// Creates a paper search query across all 4 academic sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: PaperSource::all(),
            limit: 10,
        }
    }
}

/// Normalized academic paper metadata with BibTeX citation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperItem {
    /// Source database (`"arxiv"`, `"openalex"`, `"semantic_scholar"`, `"europe_pmc"`).
    pub source: String,
    /// Paper title.
    pub title: String,
    /// Ordered list of author names.
    pub authors: Vec<String>,
    /// Publication year if known.
    pub year: Option<u16>,
    /// Abstract text.
    pub abstract_text: String,
    /// Landing page URL.
    pub url: String,
    /// Direct open-access PDF URL if available.
    pub pdf_url: Option<String>,
    /// DOI if available.
    pub doi: Option<String>,
    /// Citation count if available.
    pub citations: Option<u64>,
    /// Generated BibTeX entry.
    pub bibtex: String,
}

/// Searches arXiv, OpenAlex, Semantic Scholar, and Europe PMC concurrently.
pub async fn search_papers(
    fetcher: Arc<dyn Fetcher>,
    query: PaperQuery,
) -> SocialResult<SocialSearchResponse<PaperItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let sources = if query.sources.is_empty() {
        PaperSource::all()
    } else {
        query.sources.clone()
    };
    let limit = query.limit.clamp(1, 25);
    let mut set: JoinSet<(&'static str, SocialResult<Vec<PaperItem>>)> = JoinSet::new();

    for src in sources {
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        match src {
            PaperSource::Arxiv => {
                set.spawn(async move { ("arxiv", fetch_arxiv(&*f, &q, limit).await) });
            }
            PaperSource::OpenAlex => {
                set.spawn(async move { ("openalex", fetch_openalex(&*f, &q, limit).await) });
            }
            PaperSource::SemanticScholar => {
                set.spawn(async move {
                    (
                        "semantic_scholar",
                        fetch_semantic_scholar(&*f, &q, limit).await,
                    )
                });
            }
            PaperSource::EuropePmc => {
                set.spawn(async move { ("europe_pmc", fetch_europe_pmc(&*f, &q, limit).await) });
            }
        }
    }

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((_src, Ok(batch))) => items.extend(batch),
            Ok((src, Err(err))) => warnings.push(error_to_diagnostic(src, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "papers".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let items = dedup_and_rank_papers(items);

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Deduplicates papers by normalized DOI (when present) or normalized lowercase title,
/// retaining the richer metadata record, and sorts by recency (`year` desc) then citations.
#[must_use]
pub fn dedup_and_rank_papers(raw: Vec<PaperItem>) -> Vec<PaperItem> {
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<PaperItem> = Vec::new();
    for item in raw {
        let key = paper_dedup_key(&item);
        if let Some(&slot) = index_by_key.get(&key) {
            if paper_richness(&item) > paper_richness(&out[slot]) {
                out[slot] = item;
            }
        } else {
            let slot = out.len();
            index_by_key.insert(key, slot);
            out.push(item);
        }
    }
    out.sort_by(|a, b| {
        b.year
            .unwrap_or(0)
            .cmp(&a.year.unwrap_or(0))
            .then_with(|| b.citations.unwrap_or(0).cmp(&a.citations.unwrap_or(0)))
            .then_with(|| a.title.cmp(&b.title))
    });
    out
}

fn paper_dedup_key(p: &PaperItem) -> String {
    if let Some(doi) = p.doi.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let clean = doi
            .to_ascii_lowercase()
            .trim_start_matches("https://doi.org/")
            .trim_start_matches("http://doi.org/")
            .trim_start_matches("doi:")
            .trim()
            .to_string();
        if !clean.is_empty() {
            return format!("doi:{clean}");
        }
    }
    let norm_title: String = p
        .title
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    format!("title:{norm_title}")
}

fn paper_richness(p: &PaperItem) -> (u64, usize, usize, usize) {
    (
        p.citations.unwrap_or(0),
        usize::from(p.doi.is_some()),
        usize::from(p.pdf_url.is_some()),
        p.abstract_text.len(),
    )
}

/// Formats a [`PaperItem`] as a clean BibTeX `@article` entry.
#[must_use]
pub fn format_bibtex(
    source: &str,
    title: &str,
    authors: &[String],
    year: Option<u16>,
    doi: Option<&str>,
    url: &str,
) -> String {
    let first_author = authors
        .first()
        .and_then(|a| a.split_whitespace().last())
        .unwrap_or("unknown")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let yr = year.map_or_else(|| "nd".to_string(), |y| y.to_string());
    let key = format!("{first_author}{yr}");
    let author_str = if authors.is_empty() {
        "Unknown".to_string()
    } else {
        authors.join(" and ")
    };
    let mut bib = format!(
        "@article{{{key},\n  title = {{{title}}},\n  author = {{{author_str}}},\n  year = {{{yr}}},\n  url = {{{url}}},\n  note = {{Source: {source}}}"
    );
    if let Some(d) = doi.filter(|s| !s.is_empty()) {
        bib.push_str(&format!(",\n  doi = {{{d}}}"));
    }
    bib.push_str("\n}");
    bib
}

async fn fetch_arxiv(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<PaperItem>> {
    let url = format!(
        "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results={limit}",
        encode_param(q)
    );
    let xml = fetch_text(fetcher, api_get(url), "arxiv").await?;
    let mut out = Vec::new();
    for entry in extract_blocks(&xml, "entry") {
        let title = extract_tag_text(entry, "title")
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let id_url = extract_tag_text(entry, "id").unwrap_or_default();
        if title.is_empty() || id_url.is_empty() {
            continue;
        }
        let abstract_text = truncate_chars(
            &extract_tag_text(entry, "summary")
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            1000,
        );
        let authors: Vec<String> = extract_blocks(entry, "author")
            .into_iter()
            .filter_map(|a| extract_tag_text(a, "name"))
            .collect();
        let year = extract_tag_text(entry, "published")
            .and_then(|p| p.get(0..4).and_then(|y| y.parse::<u16>().ok()));
        let pdf_url = extract_arxiv_pdf(entry).or_else(|| {
            id_url
                .contains("/abs/")
                .then(|| format!("{}.pdf", id_url.replace("/abs/", "/pdf/")))
        });
        let bibtex = format_bibtex("arxiv", &title, &authors, year, None, &id_url);
        out.push(PaperItem {
            source: "arxiv".to_string(),
            title,
            authors,
            year,
            abstract_text,
            url: id_url,
            pdf_url,
            doi: None,
            citations: None,
            bibtex,
        });
    }
    Ok(out)
}

fn extract_arxiv_pdf(entry: &str) -> Option<String> {
    let mut rest = entry;
    while let Some(idx) = rest.find("<link") {
        let after = &rest[idx..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        if extract_attr(tag, "title").as_deref() == Some("pdf")
            || extract_attr(tag, "type").as_deref() == Some("application/pdf")
        {
            return extract_attr(tag, "href").map(|h| decode_xml_entities(&h));
        }
        rest = &after[end + 1..];
    }
    None
}

async fn fetch_openalex(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    let url = format!(
        "https://api.openalex.org/works?search={}&per-page={limit}",
        encode_param(q)
    );
    let data: Value = fetch_json(fetcher, api_get(url), "openalex").await?;
    let results = data
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(results
        .into_iter()
        .filter_map(|w| {
            let title = w.get("title")?.as_str()?.to_string();
            let url = w
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let year = w
                .get("publication_year")
                .and_then(Value::as_u64)
                .and_then(|y| u16::try_from(y).ok());
            let doi = w
                .get("doi")
                .and_then(Value::as_str)
                .map(|d| d.trim_start_matches("https://doi.org/").to_string());
            let pdf_url = w
                .pointer("/open_access/oa_url")
                .and_then(Value::as_str)
                .map(str::to_string);
            let citations = w.get("cited_by_count").and_then(Value::as_u64);
            let authors: Vec<String> = w
                .get("authorships")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| {
                            a.pointer("/author/display_name")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let abstract_text = w
                .get("abstract_inverted_index")
                .map(reconstruct_inverted_abstract)
                .unwrap_or_default();
            let bibtex = format_bibtex("openalex", &title, &authors, year, doi.as_deref(), &url);
            Some(PaperItem {
                source: "openalex".to_string(),
                title,
                authors,
                year,
                abstract_text: truncate_chars(&abstract_text, 1000),
                url,
                pdf_url,
                doi,
                citations,
                bibtex,
            })
        })
        .collect())
}

fn reconstruct_inverted_abstract(inv: &Value) -> String {
    let Some(obj) = inv.as_object() else {
        return String::new();
    };
    let mut positioned: BTreeMap<usize, &str> = BTreeMap::new();
    for (word, positions) in obj {
        if let Some(arr) = positions.as_array() {
            for pos in arr.iter().filter_map(Value::as_u64) {
                positioned.insert(pos as usize, word.as_str());
            }
        }
    }
    positioned.values().copied().collect::<Vec<_>>().join(" ")
}

#[derive(Deserialize)]
struct S2Response {
    data: Vec<S2Paper>,
}

#[derive(Deserialize)]
struct S2Paper {
    title: String,
    url: Option<String>,
    year: Option<u16>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
    #[serde(rename = "citationCount")]
    citation_count: Option<u64>,
    #[serde(rename = "openAccessPdf")]
    open_access_pdf: Option<S2Pdf>,
    authors: Option<Vec<S2Author>>,
    #[serde(rename = "externalIds")]
    external_ids: Option<S2ExternalIds>,
}

#[derive(Deserialize)]
struct S2Pdf {
    url: Option<String>,
}

#[derive(Deserialize)]
struct S2Author {
    name: String,
}

#[derive(Deserialize)]
struct S2ExternalIds {
    #[serde(rename = "DOI")]
    doi: Option<String>,
}

async fn fetch_semantic_scholar(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    let url = format!(
        "https://api.semanticscholar.org/graph/v1/paper/search?query={}&limit={limit}&fields=title,authors,year,abstract,url,openAccessPdf,citationCount,externalIds",
        encode_param(q)
    );
    let resp: S2Response = match fetch_json(fetcher, api_get(&url), "semantic_scholar").await {
        Ok(r) => r,
        Err(SocialError::Fetch(bs_core::BeastError::Blocked {
            status: Some(429), ..
        })) => {
            tokio::time::sleep(Duration::from_millis(400)).await;
            fetch_json(fetcher, api_get(&url), "semantic_scholar").await?
        }
        Err(err) => return Err(err),
    };
    Ok(resp
        .data
        .into_iter()
        .map(|p| {
            let authors: Vec<String> = p
                .authors
                .unwrap_or_default()
                .into_iter()
                .map(|a| a.name)
                .collect();
            let doi = p.external_ids.and_then(|e| e.doi);
            let url = p.url.unwrap_or_default();
            let pdf_url = p.open_access_pdf.and_then(|o| o.url);
            let bibtex = format_bibtex(
                "semantic_scholar",
                &p.title,
                &authors,
                p.year,
                doi.as_deref(),
                &url,
            );
            PaperItem {
                source: "semantic_scholar".to_string(),
                title: p.title,
                authors,
                year: p.year,
                abstract_text: truncate_chars(p.abstract_text.as_deref().unwrap_or(""), 1000),
                url,
                pdf_url,
                doi,
                citations: p.citation_count,
                bibtex,
            }
        })
        .collect())
}

async fn fetch_europe_pmc(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    let url = format!(
        "https://www.ebi.ac.uk/europepmc/webservices/rest/search?query={}&format=json&pageSize={limit}&resultType=core",
        encode_param(q)
    );
    let data: Value = fetch_json(fetcher, api_get(url), "europe_pmc").await?;
    let list = data
        .pointer("/resultList/result")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|r| {
            let title = r.get("title")?.as_str()?.to_string();
            let pmid = r.get("id").and_then(Value::as_str).unwrap_or("");
            let src = r.get("source").and_then(Value::as_str).unwrap_or("MED");
            let url = format!("https://europepmc.org/article/{src}/{pmid}");
            let year = r
                .get("pubYear")
                .and_then(Value::as_str)
                .and_then(|y| y.parse::<u16>().ok());
            let doi = r.get("doi").and_then(Value::as_str).map(str::to_string);
            let authors: Vec<String> = r
                .get("authorString")
                .and_then(Value::as_str)
                .map(|s| s.split(',').map(|a| a.trim().to_string()).collect())
                .unwrap_or_default();
            let abstract_text = truncate_chars(
                r.get("abstractText").and_then(Value::as_str).unwrap_or(""),
                1000,
            );
            let pdf_url = r
                .pointer("/fullTextUrlList/fullTextUrl/0/url")
                .and_then(Value::as_str)
                .map(str::to_string);
            let citations = r.get("citedByCount").and_then(Value::as_u64);
            let bibtex = format_bibtex("europe_pmc", &title, &authors, year, doi.as_deref(), &url);
            Some(PaperItem {
                source: "europe_pmc".to_string(),
                title,
                authors,
                year,
                abstract_text,
                url,
                pdf_url,
                doi,
                citations,
                bibtex,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn papers_queries_all_four_sources_and_generates_bibtex() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_xml(
                    "export.arxiv.org",
                    r#"<feed><entry><id>http://arxiv.org/abs/2401.00001v1</id><title>Attention Is All</title><summary>We propose</summary><published>2024-01-02T00:00:00Z</published><author><name>Jane Doe</name></author><link title="pdf" href="http://arxiv.org/pdf/2401.00001v1"/></entry></feed>"#,
                )
                .with_json(
                    "api.openalex.org",
                    r#"{"results":[{"id":"https://openalex.org/W1","title":"OpenAlex Paper","publication_year":2025,"doi":"https://doi.org/10.1000/oa","cited_by_count":42,"open_access":{"oa_url":"https://oa.example/p.pdf"},"authorships":[{"author":{"display_name":"Alan Turing"}}],"abstract_inverted_index":{"Hello":[0],"world":[1]}}]}"#,
                )
                .with_json(
                    "api.semanticscholar.org",
                    r#"{"data":[{"title":"S2 Paper","url":"https://s2.example/1","year":2023,"abstract":"S2 abs","citationCount":10,"openAccessPdf":{"url":"https://s2.example/1.pdf"},"authors":[{"name":"Ada Lovelace"}],"externalIds":{"DOI":"10.1000/s2"}}]}"#,
                )
                .with_json(
                    "ebi.ac.uk/europepmc",
                    r#"{"resultList":{"result":[{"id":"123","source":"MED","title":"PMC Study","pubYear":"2024","doi":"10.1000/pmc","authorString":"Grace Hopper","abstractText":"Bio abs","citedByCount":7}]}}"#,
                ),
        );

        let res = search_papers(mock.clone(), PaperQuery::new("transformers"))
            .await
            .expect("papers");
        mock.assert_no_fallbacks();
        assert_eq!(res.items.len(), 4);
        let oa = res.items.iter().find(|p| p.source == "openalex").unwrap();
        assert_eq!(oa.abstract_text, "Hello world");
        assert!(oa.bibtex.contains("@article{turing2025"));
        assert!(
            res.items
                .iter()
                .any(|p| p.source == "arxiv" && p.pdf_url.is_some())
        );
    }

    #[test]
    fn dedup_and_rank_papers_merges_doi_and_title_and_sorts_recency_citations() {
        let mk =
            |src: &str, title: &str, year: Option<u16>, doi: Option<&str>, cit: Option<u64>| {
                PaperItem {
                    source: src.to_string(),
                    title: title.to_string(),
                    authors: vec![],
                    year,
                    abstract_text: String::new(),
                    url: "https://example.org".to_string(),
                    pdf_url: None,
                    doi: doi.map(str::to_string),
                    citations: cit,
                    bibtex: String::new(),
                }
            };
        let ranked = dedup_and_rank_papers(vec![
            mk(
                "arxiv",
                "Alpha Paper",
                Some(2024),
                Some("10.1000/a"),
                Some(5),
            ),
            mk(
                "openalex",
                "Alpha Paper (v2)",
                Some(2024),
                Some("https://doi.org/10.1000/A"),
                Some(40),
            ),
            mk("arxiv", "Beta: Study!", Some(2025), None, Some(2)),
            mk("europe_pmc", "beta study", Some(2025), None, Some(15)),
            mk("openalex", "Gamma Work", Some(2025), None, Some(30)),
        ]);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].title, "Gamma Work");
        assert_eq!(ranked[1].citations, Some(15));
        assert_eq!(ranked[2].citations, Some(40));
    }
}
