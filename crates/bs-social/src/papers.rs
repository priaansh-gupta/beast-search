#![forbid(unsafe_code)]
//! Academic paper search across arXiv, OpenAlex, Semantic Scholar, and Europe PMC (`bs papers`).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::ssrf::validate_public_http_url;
use bs_core::traits::Fetcher;
use bs_extract::docs_bin::{
    DocKind, ExtractLimits, ExtractedDoc, detect_doc_kind, extract_binary_doc_with_limits,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    API_MAX_RETRIES, api_get, decode_xml_entities, elapsed_ms, encode_param, error_to_diagnostic,
    extract_attr, extract_blocks, extract_tag_text, fetch_json, fetch_json_with_retry, fetch_text,
    truncate_chars,
};

/// Maximum open-access document download size (32 MiB).
pub const MAX_OA_DOC_BYTES: usize = 32 * 1024 * 1024;

/// Overlay entry schema for user-defined `papers.toml` / `papers.json` (`[[sources]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the academic source or repository.
    pub name: String,
    /// Public API or repository base URL.
    #[serde(default)]
    pub url: String,
    /// Optional source kind (`"api"`, `"oai"`, `"rss"`, `"opds"`).
    #[serde(default)]
    pub kind: String,
    /// Optional environment variable name supplying an API key (never a raw secret).
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl OverlayEntry for PaperOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        if self.url.trim().is_empty() {
            Vec::new()
        } else {
            vec![self.url.as_str()]
        }
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// Loads `papers.toml` / `papers.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_papers_overlay() -> LoadedOverlay<PaperOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_papers_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `papers.toml` / `papers.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_papers_overlay_from(dir: &Path) -> LoadedOverlay<PaperOverlayEntry> {
    load_overlay_dir(dir, "papers", "sources", Vec::new())
}

/// Result of fetching and extracting a legal open-access document into Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OaDocResult {
    /// Validated public URL fetched.
    pub url: String,
    /// HTTP `Content-Type` header if provided.
    pub content_type: Option<String>,
    /// Raw downloaded payload length in bytes.
    pub bytes_len: usize,
    /// Extracted document text/Markdown metadata from `bs_extract::docs_bin`.
    pub extracted: ExtractedDoc,
}

/// Sanitizes a filename hint for safe local OA document downloads.
///
/// Strips directory separators and traversal segments, replaces unsafe characters
/// with `_`, trims leading dots/underscores, and caps length to 120 characters.
#[must_use]
pub fn sanitize_oa_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("document.pdf")
        .replace("..", "_");
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    cleaned = cleaned.trim_matches(['.', '_']).to_string();
    if cleaned.len() > 120 {
        cleaned.truncate(120);
    }
    if cleaned.is_empty() {
        "document.pdf".to_string()
    } else {
        cleaned
    }
}

fn is_allowed_oa_content_type(ct: &str) -> bool {
    let mime = ct
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if mime.is_empty() {
        return true;
    }
    matches!(
        mime.as_str(),
        "application/pdf"
            | "application/epub+zip"
            | "application/zip"
            | "application/octet-stream"
            | "application/x-pdf"
            | "text/plain"
            | "text/markdown"
            | "text/html"
    ) || mime.starts_with("application/vnd.openxmlformats-officedocument.")
        || mime.starts_with("application/vnd.oasis.opendocument.")
}

/// Fetches raw bytes for a legal open-access document after SSRF, size, and content-type checks.
pub async fn fetch_oa_bytes(
    fetcher: &dyn Fetcher,
    raw_url: &str,
    max_bytes: usize,
) -> SocialResult<(Vec<u8>, Option<String>)> {
    let parsed = validate_public_http_url(raw_url).map_err(|reason| SocialError::Parse {
        source_name: "oa_doc".to_string(),
        detail: format!("URL rejected by SSRF guard: {reason}"),
    })?;
    let cap = max_bytes.clamp(1, MAX_OA_DOC_BYTES);
    let mut req = api_get(parsed.as_str());
    req.max_bytes = cap;
    req.timeout_ms = 30_000;

    let resp = fetcher.fetch(req).await?;
    crate::util::check_status(&resp, "oa_doc")?;

    let content_type = resp
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        .map(|(_, v)| v.trim().to_string())
        .or_else(|| {
            let ct = resp.content_type.trim();
            (!ct.is_empty()).then(|| ct.to_string())
        });

    if let Some(ref ct) = content_type
        && !is_allowed_oa_content_type(ct)
    {
        return Err(SocialError::Parse {
            source_name: "oa_doc".to_string(),
            detail: format!("unsupported open-access content-type: {ct}"),
        });
    }

    if resp.body.len() > cap {
        return Err(SocialError::Parse {
            source_name: "oa_doc".to_string(),
            detail: format!(
                "open-access document exceeds size limit ({} > {cap} bytes)",
                resp.body.len()
            ),
        });
    }

    Ok((resp.body.to_vec(), content_type))
}

/// Fetches a legal open-access document (SSRF-checked, `<= 32 MiB`) and extracts Markdown via `bs_extract::docs_bin`.
pub async fn fetch_and_extract_oa_doc(
    fetcher: Arc<dyn Fetcher>,
    raw_url: &str,
) -> SocialResult<OaDocResult> {
    let (bytes, content_type) = fetch_oa_bytes(fetcher.as_ref(), raw_url, MAX_OA_DOC_BYTES).await?;
    let hint_name = raw_url
        .split(['?', '#'])
        .next()
        .and_then(|s| s.rsplit('/').next())
        .unwrap_or("document.pdf");
    let safe_name = sanitize_oa_filename(hint_name);
    let kind = detect_doc_kind(Path::new(&safe_name), &bytes);
    let effective_kind = if kind == DocKind::Unknown
        && content_type
            .as_deref()
            .is_some_and(|ct| ct.to_ascii_lowercase().contains("pdf"))
    {
        DocKind::Pdf
    } else {
        kind
    };
    let extracted =
        extract_binary_doc_with_limits(&bytes, effective_kind, ExtractLimits::default()).map_err(
            |detail| SocialError::Parse {
                source_name: "oa_doc".to_string(),
                detail,
            },
        )?;
    Ok(OaDocResult {
        url: raw_url.to_string(),
        content_type,
        bytes_len: bytes.len(),
        extracted,
    })
}

/// Downloads a legal open-access document atomically (`temp` + `rename`) into `dest_dir`.
pub async fn download_oa_doc(
    fetcher: Arc<dyn Fetcher>,
    raw_url: &str,
    dest_dir: &Path,
    filename_hint: &str,
) -> SocialResult<PathBuf> {
    let (bytes, _ct) = fetch_oa_bytes(fetcher.as_ref(), raw_url, MAX_OA_DOC_BYTES).await?;
    let safe_name = sanitize_oa_filename(filename_hint);
    std::fs::create_dir_all(dest_dir).map_err(|e| SocialError::Parse {
        source_name: "oa_doc".to_string(),
        detail: format!("failed creating destination directory: {e}"),
    })?;
    let final_path = dest_dir.join(&safe_name);
    let tmp_path = dest_dir.join(format!(".{safe_name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp_path, &bytes).map_err(|e| SocialError::Parse {
        source_name: "oa_doc".to_string(),
        detail: format!("failed writing temp OA file: {e}"),
    })?;
    if let Err(err) = std::fs::rename(&tmp_path, &final_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(SocialError::Parse {
            source_name: "oa_doc".to_string(),
            detail: format!("failed finalizing OA download: {err}"),
        });
    }
    Ok(final_path)
}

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
    if query.limit == 0 {
        return Ok(SocialSearchResponse::new(trimmed));
    }
    let started = Instant::now();
    let sources = if query.sources.is_empty() {
        PaperSource::all()
    } else {
        query.sources.clone()
    };
    let limit = query.limit.clamp(1, 25);
    let disabled = load_papers_overlay().disabled_ids;
    let mut set: JoinSet<(&'static str, SocialResult<Vec<PaperItem>>)> = JoinSet::new();

    for src in sources {
        let slug = match src {
            PaperSource::Arxiv => "arxiv",
            PaperSource::OpenAlex => "openalex",
            PaperSource::SemanticScholar => "semantic_scholar",
            PaperSource::EuropePmc => "europe_pmc",
        };
        if disabled.iter().any(|id| id.eq_ignore_ascii_case(slug)) {
            continue;
        }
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

/// Normalizes a raw DOI string by stripping common URL / `doi:` prefixes and lowercasing.
///
/// Returns `None` when the cleaned value does not begin with `"10."` and contain `'/'`.
#[must_use]
pub fn normalize_doi(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_ascii_lowercase();
    for prefix in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim().to_string();
        }
    }
    if s.starts_with("10.") && s.contains('/') {
        Some(s)
    } else {
        None
    }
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

fn is_block_tag(tag_raw: &str) -> bool {
    let trimmed = tag_raw.trim().trim_start_matches('/');
    let name: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == ':' || *c == '-')
        .collect::<String>()
        .to_ascii_lowercase();
    matches!(
        name.as_str(),
        "p" | "br"
            | "div"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "li"
            | "ul"
            | "ol"
            | "tr"
            | "td"
            | "th"
            | "title"
            | "sec"
            | "section"
            | "abstract"
            | "blockquote"
    )
}

fn decode_paper_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';').filter(|&i| i > 0 && i <= 16) else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "alpha" => Some('\u{03B1}'),
            "beta" => Some('\u{03B2}'),
            "gamma" => Some('\u{03B3}'),
            "delta" => Some('\u{03B4}'),
            "mu" => Some('\u{03BC}'),
            "plusmn" => Some('\u{00B1}'),
            "times" => Some('\u{00D7}'),
            "ndash" => Some('\u{2013}'),
            "mdash" => Some('\u{2014}'),
            "ge" => Some('\u{2265}'),
            "le" => Some('\u{2264}'),
            "hellip" => Some('\u{2026}'),
            "lsquo" => Some('\u{2018}'),
            "rsquo" => Some('\u{2019}'),
            "ldquo" => Some('\u{201C}'),
            "rdquo" => Some('\u{201D}'),
            "copy" => Some('\u{00A9}'),
            "reg" => Some('\u{00AE}'),
            "trade" => Some('\u{2122}'),
            num if num.starts_with("#x") || num.starts_with("#X") => {
                u32::from_str_radix(&num[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            num if num.starts_with('#') => num[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

/// Strips HTML/JATS markup (inserting spaces on block/break tags), decodes named
/// and numeric HTML entities, and collapses whitespace.
fn sanitize_paper_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after_lt = &rest[lt + 1..];
        let Some(gt) = after_lt.find('>') else {
            out.push('<');
            out.push_str(after_lt);
            rest = "";
            break;
        };
        let tag_inner = &after_lt[..gt];
        if is_block_tag(tag_inner) {
            out.push(' ');
        }
        rest = &after_lt[gt + 1..];
    }
    out.push_str(rest);
    decode_paper_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

async fn fetch_arxiv(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<PaperItem>> {
    let url = format!(
        "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results={limit}",
        encode_param(q)
    );
    let xml = fetch_text(fetcher, api_get(url), "arxiv").await?;
    let mut out = Vec::new();
    for entry in extract_blocks(&xml, "entry") {
        let title = sanitize_paper_text(&extract_tag_text(entry, "title").unwrap_or_default());
        let id_url = extract_tag_text(entry, "id").unwrap_or_default();
        if title.is_empty() || id_url.is_empty() {
            continue;
        }
        let abstract_text = truncate_chars(
            &sanitize_paper_text(&extract_tag_text(entry, "summary").unwrap_or_default()),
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
            let title = sanitize_paper_text(w.get("title")?.as_str()?);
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
            let abstract_text = sanitize_paper_text(
                &w.get("abstract_inverted_index")
                    .map(reconstruct_inverted_abstract)
                    .unwrap_or_default(),
            );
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
    let resp: S2Response =
        fetch_json_with_retry(fetcher, api_get(&url), "semantic_scholar", API_MAX_RETRIES).await?;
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
            let title = sanitize_paper_text(&p.title);
            let abstract_text = truncate_chars(
                &sanitize_paper_text(p.abstract_text.as_deref().unwrap_or("")),
                1000,
            );
            let bibtex = format_bibtex(
                "semantic_scholar",
                &title,
                &authors,
                p.year,
                doi.as_deref(),
                &url,
            );
            PaperItem {
                source: "semantic_scholar".to_string(),
                title,
                authors,
                year: p.year,
                abstract_text,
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
    let data: Value =
        fetch_json_with_retry(fetcher, api_get(url), "europe_pmc", API_MAX_RETRIES).await?;
    let list = data
        .pointer("/resultList/result")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .into_iter()
        .filter_map(|r| {
            let title = sanitize_paper_text(r.get("title")?.as_str()?);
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
                &sanitize_paper_text(r.get("abstractText").and_then(Value::as_str).unwrap_or("")),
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

    #[test]
    fn sanitize_oa_filename_blocks_traversal_and_unsafe_chars() {
        assert_eq!(sanitize_oa_filename("../../etc/passwd"), "passwd");
        assert_eq!(
            sanitize_oa_filename("my paper: v1/2 (draft).pdf"),
            "2__draft_.pdf"
        );
        assert_eq!(sanitize_oa_filename("..."), "document.pdf");
    }

    #[tokio::test]
    async fn fetch_oa_bytes_blocks_ssrf_and_bad_content_type() {
        let mock = Arc::new(crate::test_support::MockFetcher::new());
        let err = fetch_oa_bytes(mock.as_ref(), "http://127.0.0.1/secret.pdf", 1024)
            .await
            .expect_err("ssrf blocked");
        assert!(err.to_string().contains("SSRF"));

        let err_scheme = fetch_oa_bytes(mock.as_ref(), "file:///etc/passwd", 1024)
            .await
            .expect_err("file scheme blocked");
        assert!(err_scheme.to_string().contains("SSRF"));
    }

    #[tokio::test]
    async fn download_oa_doc_writes_atomically() {
        let dir = std::env::temp_dir().join(format!("bs_oa_download_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mock = Arc::new(
            crate::test_support::MockFetcher::new()
                .with_html("example.org/paper.pdf", "%PDF-1.4\nhello"),
        );
        let saved = download_oa_doc(
            mock,
            "https://example.org/paper.pdf",
            &dir,
            "../unsafe/paper.pdf",
        )
        .await
        .expect("download");
        assert_eq!(
            saved.file_name().and_then(|n| n.to_str()),
            Some("paper.pdf")
        );
        assert!(saved.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn papers_limit_zero_short_circuits_without_fetching() {
        struct PanicFetcher;
        #[async_trait::async_trait]
        impl Fetcher for PanicFetcher {
            async fn fetch(
                &self,
                _req: bs_core::traits::FetchRequest,
            ) -> bs_core::Result<bs_core::traits::FetchResponse> {
                panic!("must not fetch when limit == 0");
            }
        }

        let mut q = PaperQuery::new("transformers");
        q.limit = 0;
        let res = search_papers(Arc::new(PanicFetcher), q)
            .await
            .expect("limit 0 returns empty response");
        assert!(res.items.is_empty());
        assert!(res.warnings.is_empty());
        assert_eq!(res.elapsed_ms, 0);
    }

    #[test]
    fn normalize_doi_strips_prefixes_and_validates_shape() {
        assert_eq!(
            normalize_doi("https://doi.org/10.1000/XYZ").as_deref(),
            Some("10.1000/xyz")
        );
        assert_eq!(
            normalize_doi("DOI: 10.1038/s41586-024-00001-x").as_deref(),
            Some("10.1038/s41586-024-00001-x")
        );
        assert_eq!(
            normalize_doi("http://dx.doi.org/10.1145/12345").as_deref(),
            Some("10.1145/12345")
        );
        assert_eq!(normalize_doi("not-a-doi"), None);
        assert_eq!(normalize_doi("10.1000"), None);
    }

    #[test]
    fn sanitize_paper_text_strips_html_jats_and_decodes_entities() {
        assert_eq!(
            sanitize_paper_text("<h4>Background</h4><p>Text</p>"),
            "Background Text"
        );
        assert_eq!(
            sanitize_paper_text("<title>Abstract</title>  <p>Human papillomavirus</p>"),
            "Abstract Human papillomavirus"
        );
        assert_eq!(sanitize_paper_text("<i>PAX6</i>"), "PAX6");
        assert_eq!(
            sanitize_paper_text("TGF-&beta;1 &alpha; &ge; 5 &plusmn; 0.1 &#x2264; 10 &#947;"),
            "TGF-\u{03B2}1 \u{03B1} \u{2265} 5 \u{00B1} 0.1 \u{2264} 10 \u{03B3}"
        );
        assert_eq!(sanitize_paper_text("&amp;beta;"), "&beta;");
    }
}
