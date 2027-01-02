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
    extract_attr, extract_blocks, extract_tag_text, fetch_json, fetch_json_with_retry,
    fetch_text_with_retry, truncate_chars,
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
            | "application/xml"
            | "text/xml"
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

/// Downloads a legal open-access document atomically (`temp` + retried `rename`) into `dest_dir`.
pub async fn download_oa_doc(
    fetcher: Arc<dyn Fetcher>,
    raw_url: &str,
    dest_dir: &Path,
    filename_hint: &str,
) -> SocialResult<PathBuf> {
    let (bytes, _ct) = fetch_oa_bytes(fetcher.as_ref(), raw_url, MAX_OA_DOC_BYTES).await?;
    let safe_name = sanitize_oa_filename(filename_hint);
    let final_path = dest_dir.join(&safe_name);
    bs_core::fs_atomic::atomic_write_bytes(&final_path, &bytes).map_err(|e| {
        SocialError::Parse {
            source_name: "oa_doc".to_string(),
            detail: format!("failed finalizing OA download: {e}"),
        }
    })?;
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
    /// PubMed E-utilities API (optional `NCBI_API_KEY` raises rate limit).
    PubMed,
    /// bioRxiv preprint API (`api.biorxiv.org`, DOI or `<= 31d` date range).
    BioRxiv,
    /// medRxiv preprint API (`api.biorxiv.org`, DOI or `<= 31d` date range).
    MedRxiv,
    /// ClinicalTrials.gov APIv2 (`clinicaltrials.gov/api/v2/studies`).
    ClinicalTrials,
}

impl PaperSource {
    /// Default 4 built-in academic sources queried when `sources` is empty.
    #[must_use]
    pub fn all() -> Vec<Self> {
        vec![
            Self::Arxiv,
            Self::OpenAlex,
            Self::SemanticScholar,
            Self::EuropePmc,
        ]
    }

    /// Biomedical & clinical trial sources added in v0.5.5.
    #[must_use]
    pub fn biomedical() -> Vec<Self> {
        vec![
            Self::PubMed,
            Self::BioRxiv,
            Self::MedRxiv,
            Self::ClinicalTrials,
            Self::EuropePmc,
        ]
    }

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Arxiv => "arxiv",
            Self::OpenAlex => "openalex",
            Self::SemanticScholar => "semantic_scholar",
            Self::EuropePmc => "europe_pmc",
            Self::PubMed => "pubmed",
            Self::BioRxiv => "biorxiv",
            Self::MedRxiv => "medrxiv",
            Self::ClinicalTrials => "clinical_trials",
        }
    }

    /// Parses a source slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['-', ' '], "_");
        match norm.as_str() {
            "arxiv" => Some(Self::Arxiv),
            "openalex" => Some(Self::OpenAlex),
            "semantic_scholar" | "s2" => Some(Self::SemanticScholar),
            "europe_pmc" | "epmc" | "europepmc" => Some(Self::EuropePmc),
            "pubmed" | "pmid" | "ncbi" => Some(Self::PubMed),
            "biorxiv" => Some(Self::BioRxiv),
            "medrxiv" => Some(Self::MedRxiv),
            "clinical_trials" | "clinicaltrials" | "ctgov" | "nct" => Some(Self::ClinicalTrials),
            _ => None,
        }
    }
}

impl std::fmt::Display for PaperSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for PaperSource {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown paper source '{s}'; expected one of: arxiv, openalex, semantic_scholar, europe_pmc, pubmed, biorxiv, medrxiv, clinical_trials"
            ))
        })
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
        let slug = src.as_str();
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
            PaperSource::PubMed => {
                set.spawn(async move { ("pubmed", fetch_pubmed(&*f, &q, limit).await) });
            }
            PaperSource::BioRxiv => {
                set.spawn(async move {
                    (
                        "biorxiv",
                        fetch_biorxiv_or_medrxiv(&*f, "biorxiv", &q, limit).await,
                    )
                });
            }
            PaperSource::MedRxiv => {
                set.spawn(async move {
                    (
                        "medrxiv",
                        fetch_biorxiv_or_medrxiv(&*f, "medrxiv", &q, limit).await,
                    )
                });
            }
            PaperSource::ClinicalTrials => {
                set.spawn(async move {
                    (
                        "clinical_trials",
                        fetch_clinical_trials(&*f, &q, limit).await,
                    )
                });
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

    let items = dedup_and_rank_papers_for_query(items, trimmed);

    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

/// Normalizes a bare arXiv ID (e.g. `1706.03762`, `1706.03762v7`, `hep-th/9901001`)
/// or full arXiv URL (`https://arxiv.org/abs/2612.00023`, `http://arxiv.org/pdf/2612.00023.pdf`)
/// into a bare arXiv identifier without scheme/prefix.
#[must_use]
pub fn normalize_arxiv_id(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://arxiv.org/abs/",
        "http://arxiv.org/abs/",
        "https://arxiv.org/pdf/",
        "http://arxiv.org/pdf/",
        "https://export.arxiv.org/abs/",
        "http://export.arxiv.org/abs/",
        "arxiv:",
        "arXiv:",
        "ARXIV:",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
            break;
        }
    }
    if let Some(rest) = s.strip_suffix(".pdf") {
        s = rest;
    }
    // Modern ID: YYMM.NNNNN or YYMM.NNNN (optional vN)
    let without_ver = s
        .rsplit_once('v')
        .and_then(|(base, ver)| {
            if !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit()) {
                Some(base)
            } else {
                None
            }
        })
        .unwrap_or(s);
    if let Some((ym, num)) = without_ver.split_once('.') {
        let valid_ym = ym.len() == 4 && ym.bytes().all(|b| b.is_ascii_digit());
        let valid_num = (4..=5).contains(&num.len()) && num.bytes().all(|b| b.is_ascii_digit());
        if valid_ym && valid_num {
            return Some(s.to_string());
        }
    }
    // Legacy ID: category/YYMMNNN (optional vN)
    if let Some((cat, num)) = without_ver.split_once('/') {
        let valid_cat = !cat.is_empty()
            && cat
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b == b'-' || b == b'.');
        let valid_num = num.len() == 7 && num.bytes().all(|b| b.is_ascii_digit());
        if valid_cat && valid_num {
            return Some(s.to_string());
        }
    }
    None
}

fn strip_arxiv_version(id: &str) -> &str {
    id.rsplit_once('v')
        .and_then(|(base, ver)| {
            if !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit()) {
                Some(base)
            } else {
                None
            }
        })
        .unwrap_or(id)
}

fn normalize_arxiv_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("http://arxiv.org/") {
        format!("https://arxiv.org/{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("http://export.arxiv.org/") {
        format!("https://arxiv.org/{rest}")
    } else {
        trimmed.to_string()
    }
}

/// Deduplicates papers by normalized DOI (when present) or normalized lowercase title,
/// retaining the richer metadata record, and sorts by recency (`year` desc) then citations.
#[must_use]
pub fn dedup_and_rank_papers(raw: Vec<PaperItem>) -> Vec<PaperItem> {
    dedup_and_rank_papers_for_query(raw, "")
}

/// Query-aware variant of [`dedup_and_rank_papers`] that boosts exact arXiv ID,
/// exact DOI, and exact/substring title matches ahead of recency sort, and
/// disambiguates colliding BibTeX citation keys.
#[must_use]
pub fn dedup_and_rank_papers_for_query(raw: Vec<PaperItem>, query: &str) -> Vec<PaperItem> {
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

    let q_arxiv = normalize_arxiv_id(query).map(|id| strip_arxiv_version(&id).to_ascii_lowercase());
    let q_doi = normalize_doi(query);
    let q_title_norm: String = query
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    let match_tier = |p: &PaperItem| -> u8 {
        if let Some(ref target_id) = q_arxiv {
            let url_id =
                normalize_arxiv_id(&p.url).map(|id| strip_arxiv_version(&id).to_ascii_lowercase());
            let pdf_id = p
                .pdf_url
                .as_deref()
                .and_then(normalize_arxiv_id)
                .map(|id| strip_arxiv_version(&id).to_ascii_lowercase());
            if url_id.as_deref() == Some(target_id.as_str())
                || pdf_id.as_deref() == Some(target_id.as_str())
                || p.url.to_ascii_lowercase().contains(target_id.as_str())
            {
                return 0;
            }
        }
        if let Some(ref target_doi) = q_doi
            && p.doi.as_deref().and_then(normalize_doi).as_deref() == Some(target_doi.as_str())
        {
            return 0;
        }
        if !q_title_norm.is_empty() {
            let p_title_norm: String = p
                .title
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if p_title_norm == q_title_norm {
                return 1;
            }
            if p_title_norm.contains(&q_title_norm) {
                return 2;
            }
        }
        3
    };

    out.sort_by(|a, b| {
        match_tier(a)
            .cmp(&match_tier(b))
            .then_with(|| b.year.unwrap_or(0).cmp(&a.year.unwrap_or(0)))
            .then_with(|| b.citations.unwrap_or(0).cmp(&a.citations.unwrap_or(0)))
            .then_with(|| a.title.cmp(&b.title))
    });

    // Disambiguate colliding BibTeX citation keys (e.g. smith2024, smith2024b, smith2024c).
    let mut seen_keys: HashMap<String, usize> = HashMap::new();
    for item in &mut out {
        if let Some(rest) = item.bibtex.strip_prefix("@article{")
            && let Some(comma_idx) = rest.find(',')
        {
            let base_key = rest[..comma_idx].to_string();
            let count = seen_keys.entry(base_key.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                let suffix = char::from_u32(u32::from(b'a') + ((*count - 1) as u32 % 26))
                    .map_or_else(|| count.to_string(), |c| c.to_string());
                let new_key = format!("{base_key}{suffix}");
                item.bibtex = format!("@article{{{new_key}{}", &rest[comma_idx..]);
            }
        }
    }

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
    if let Some(clean) = p.doi.as_deref().and_then(normalize_doi) {
        return format!("doi:{clean}");
    }
    if let Some(raw_doi) = p.doi.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        return format!("doi:{}", raw_doi.to_ascii_lowercase());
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

/// Escapes BibTeX-special characters (`\`, `{`, `}`, `%`, `&`, `$`, `#`) in text fields.
#[must_use]
pub fn escape_bibtex(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '%' => out.push_str("\\%"),
            '&' => out.push_str("\\&"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            other => out.push(other),
        }
    }
    out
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
        authors
            .iter()
            .map(|a| escape_bibtex(a))
            .collect::<Vec<_>>()
            .join(" and ")
    };
    let escaped_title = escape_bibtex(title);
    let escaped_source = escape_bibtex(source);
    let norm_url = if source.eq_ignore_ascii_case("arxiv") {
        normalize_arxiv_url(url)
    } else {
        url.to_string()
    };
    let mut bib = format!(
        "@article{{{key},\n  title = {{{escaped_title}}},\n  author = {{{author_str}}},\n  year = {{{yr}}},\n  url = {{{norm_url}}},\n  note = {{Source: {escaped_source}}}"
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
    let url = if let Some(arxiv_id) = normalize_arxiv_id(q) {
        format!(
            "https://export.arxiv.org/api/query?id_list={}&max_results={limit}",
            encode_param(&arxiv_id)
        )
    } else {
        format!(
            "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results={limit}",
            encode_param(q)
        )
    };
    let xml = fetch_text_with_retry(fetcher, api_get(url), "arxiv", API_MAX_RETRIES).await?;
    let mut out = Vec::new();
    for entry in extract_blocks(&xml, "entry") {
        let title = sanitize_paper_text(&extract_tag_text(entry, "title").unwrap_or_default());
        let raw_id_url = extract_tag_text(entry, "id").unwrap_or_default();
        if title.is_empty() || raw_id_url.is_empty() {
            continue;
        }
        let id_url = normalize_arxiv_url(&raw_id_url);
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
        let doi = extract_tag_text(entry, "arxiv:doi").and_then(|d| {
            normalize_doi(&d).or_else(|| {
                let t = d.trim();
                (!t.is_empty()).then(|| t.to_string())
            })
        });
        let pdf_url = extract_arxiv_pdf(entry)
            .map(|u| normalize_arxiv_url(&u))
            .or_else(|| {
                id_url
                    .contains("/abs/")
                    .then(|| format!("{}.pdf", id_url.replace("/abs/", "/pdf/")))
            });
        let bibtex = format_bibtex("arxiv", &title, &authors, year, doi.as_deref(), &id_url);
        out.push(PaperItem {
            source: "arxiv".to_string(),
            title,
            authors,
            year,
            abstract_text,
            url: id_url,
            pdf_url,
            doi,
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
    let url = if let Some(doi) = normalize_doi(q) {
        format!(
            "https://api.openalex.org/works?filter=doi:{}&per-page={limit}",
            encode_param(&doi)
        )
    } else {
        format!(
            "https://api.openalex.org/works?search={}&per-page={limit}",
            encode_param(q)
        )
    };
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
            let pdf_url = select_europe_pmc_oa_url(&r);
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

/// Scans all `fullTextUrlList.fullTextUrl` entries in a Europe PMC record and returns
/// the best open-access PDF or XML link.
fn select_europe_pmc_oa_url(record: &Value) -> Option<String> {
    let entries = record
        .pointer("/fullTextUrlList/fullTextUrl")
        .and_then(Value::as_array)?;
    let mut best_pdf: Option<(u8, String)> = None;
    let mut best_xml: Option<(u8, String)> = None;
    let mut fallback: Option<String> = None;

    for entry in entries {
        let Some(url) = entry
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if fallback.is_none() {
            fallback = Some(url.to_string());
        }
        let doc_style = entry
            .get("documentStyle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let avail_code = entry
            .get("availabilityCode")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_uppercase();
        let is_oa = avail_code == "OA"
            || entry
                .get("availability")
                .and_then(Value::as_str)
                .is_some_and(|a| a.to_ascii_lowercase().contains("open access"));
        let rank = if is_oa { 0u8 } else { 1u8 };
        let lower_url = url.to_ascii_lowercase();
        if doc_style == "pdf" || lower_url.ends_with(".pdf") || lower_url.contains("render=pdf") {
            if best_pdf.as_ref().is_none_or(|(r, _)| rank < *r) {
                best_pdf = Some((rank, url.to_string()));
            }
        } else if (doc_style == "xml"
            || lower_url.ends_with(".xml")
            || lower_url.contains("fulltextxml"))
            && best_xml.as_ref().is_none_or(|(r, _)| rank < *r)
        {
            best_xml = Some((rank, url.to_string()));
        }
    }

    best_pdf
        .map(|(_, u)| u)
        .or_else(|| best_xml.map(|(_, u)| u))
        .or(fallback)
}

/// Returns the optional `NCBI_API_KEY` from the environment (raises PubMed limit from 3 to 10 req/s).
#[must_use]
pub fn ncbi_api_key() -> Option<String> {
    std::env::var("NCBI_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Builds a [`bs_core::HostRateLimiter`] tuned for NCBI E-utilities (3 req/s keyless, 10 req/s with key).
#[must_use]
pub fn ncbi_rate_limiter(has_api_key: bool) -> bs_core::HostRateLimiter {
    if has_api_key {
        bs_core::HostRateLimiter::new(10.0, 10.0)
    } else {
        bs_core::HostRateLimiter::new(3.0, 3.0)
    }
}

/// Maximum date-range span (days) allowed for bioRxiv / medRxiv browse calls to avoid timeouts.
pub const BIORXIV_MAX_WINDOW_DAYS: u32 = 31;

/// Validates a `YYYY-MM-DD` start/end date range for bioRxiv/medRxiv (`<= 31` days).
pub fn validate_biorxiv_date_range(start: &str, end: &str) -> SocialResult<u32> {
    let parse_days = |s: &str| -> SocialResult<i64> {
        let bytes = s.trim().as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(SocialError::InvalidInput(format!(
                "invalid date '{s}'; expected YYYY-MM-DD"
            )));
        }
        let y: i64 = s[0..4].parse().map_err(|_| {
            SocialError::InvalidInput(format!("invalid year in date '{s}'; expected YYYY-MM-DD"))
        })?;
        let m: i64 = s[5..7].parse().map_err(|_| {
            SocialError::InvalidInput(format!("invalid month in date '{s}'; expected YYYY-MM-DD"))
        })?;
        let d: i64 = s[8..10].parse().map_err(|_| {
            SocialError::InvalidInput(format!("invalid day in date '{s}'; expected YYYY-MM-DD"))
        })?;
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return Err(SocialError::InvalidInput(format!(
                "out-of-range calendar date '{s}'"
            )));
        }
        let y_adj = y - i64::from(m <= 2);
        let era = y_adj.div_euclid(400);
        let yoe = y_adj - era * 400;
        let m_adj = m + if m > 2 { -3 } else { 9 };
        let doy = (153 * m_adj + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Ok(era * 146_097 + doe - 719_468)
    };

    let s_days = parse_days(start)?;
    let e_days = parse_days(end)?;
    if e_days < s_days {
        return Err(SocialError::InvalidInput(format!(
            "invalid date range '{start}..{end}': end date precedes start date"
        )));
    }
    let span = u32::try_from(e_days - s_days).unwrap_or(u32::MAX);
    if span > BIORXIV_MAX_WINDOW_DAYS {
        return Err(SocialError::InvalidInput(format!(
            "bioRxiv/medRxiv date window of {span} days exceeds maximum {BIORXIV_MAX_WINDOW_DAYS} days; narrow the range to avoid timeouts"
        )));
    }
    Ok(span)
}

/// Parses PubMed E-utilities `efetch.fcgi` XML into normalized [`PaperItem`] records.
#[must_use]
pub fn parse_pubmed_efetch_xml(xml: &str) -> Vec<PaperItem> {
    let mut out = Vec::new();
    for article in extract_blocks(xml, "PubmedArticle") {
        let pmid = extract_tag_text(article, "PMID")
            .unwrap_or_default()
            .trim()
            .to_string();
        let raw_title = extract_tag_text(article, "ArticleTitle").unwrap_or_default();
        let title = sanitize_paper_text(&raw_title);
        if title.is_empty() && pmid.is_empty() {
            continue;
        }
        let url = format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/");

        let abstract_parts: Vec<String> = extract_blocks(article, "AbstractText")
            .into_iter()
            .filter_map(|blk| {
                let gt = blk.find('>')?;
                let inner = &blk[gt + 1..];
                let end = inner.rfind("</AbstractText>")?;
                let text = sanitize_paper_text(&inner[..end]);
                if text.is_empty() {
                    return None;
                }
                let label = extract_attr(&blk[..gt], "Label");
                if let Some(lbl) = label.filter(|s| !s.trim().is_empty()) {
                    Some(format!("{}: {text}", lbl.trim()))
                } else {
                    Some(text)
                }
            })
            .collect();
        let abstract_text = truncate_chars(&abstract_parts.join(" "), 1000);

        let authors: Vec<String> = extract_blocks(article, "Author")
            .into_iter()
            .filter_map(|a| {
                if let Some(collective) =
                    extract_tag_text(a, "CollectiveName").filter(|s| !s.trim().is_empty())
                {
                    return Some(collective.trim().to_string());
                }
                let last = extract_tag_text(a, "LastName")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let fore = extract_tag_text(a, "ForeName")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                match (fore.is_empty(), last.is_empty()) {
                    (false, false) => Some(format!("{fore} {last}")),
                    (true, false) => Some(last),
                    (false, true) => Some(fore),
                    (true, true) => None,
                }
            })
            .collect();

        let year = extract_blocks(article, "PubDate")
            .into_iter()
            .find_map(|pd| {
                extract_tag_text(pd, "Year")
                    .and_then(|y| y.trim().parse::<u16>().ok())
                    .or_else(|| {
                        extract_tag_text(pd, "MedlineDate")
                            .and_then(|md| md.get(0..4).and_then(|y| y.parse::<u16>().ok()))
                    })
            });

        let mut doi: Option<String> = None;
        let mut pmcid: Option<String> = None;
        for id_list in extract_blocks(article, "ArticleIdList") {
            let mut rest = id_list;
            while let Some(idx) = rest.find("<ArticleId") {
                let after = &rest[idx + "<ArticleId".len()..];
                let Some(next) = after.chars().next() else {
                    break;
                };
                if next != '>' && !next.is_whitespace() {
                    rest = after;
                    continue;
                }
                let Some(gt) = after.find('>') else { break };
                let tag = &after[..gt];
                let inner_start = &after[gt + 1..];
                let Some(end) = inner_start.find("</ArticleId>") else {
                    break;
                };
                let val = inner_start[..end].trim();
                if !val.is_empty() {
                    match extract_attr(tag, "IdType").as_deref() {
                        Some("doi") if doi.is_none() => doi = Some(val.to_string()),
                        Some("pmc") if pmcid.is_none() => pmcid = Some(val.to_string()),
                        _ => {}
                    }
                }
                rest = &inner_start[end + "</ArticleId>".len()..];
            }
        }
        let pdf_url = pmcid.map(|id| format!("https://pmc.ncbi.nlm.nih.gov/articles/{id}/pdf/"));
        let bibtex = format_bibtex("pubmed", &title, &authors, year, doi.as_deref(), &url);
        out.push(PaperItem {
            source: "pubmed".to_string(),
            title,
            authors,
            year,
            abstract_text,
            url,
            pdf_url,
            doi,
            citations: None,
            bibtex,
        });
    }
    out
}

async fn fetch_pubmed(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    let key_param = ncbi_api_key()
        .map(|k| format!("&api_key={}", encode_param(&k)))
        .unwrap_or_default();
    let esearch_url = format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi?db=pubmed&term={}&retmax={limit}&retmode=json{key_param}",
        encode_param(q)
    );
    let esearch: Value =
        fetch_json_with_retry(fetcher, api_get(esearch_url), "pubmed", API_MAX_RETRIES).await?;
    let ids: Vec<String> = esearch
        .pointer("/esearchresult/idlist")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .take(limit)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let efetch_url = format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi?db=pubmed&id={}&retmode=xml{key_param}",
        encode_param(&ids.join(","))
    );
    let xml =
        fetch_text_with_retry(fetcher, api_get(efetch_url), "pubmed", API_MAX_RETRIES).await?;
    Ok(parse_pubmed_efetch_xml(&xml))
}

/// Parses a bioRxiv or medRxiv JSON API response into [`PaperItem`] records.
pub fn parse_biorxiv_json(json: &str, server: &str, limit: usize) -> SocialResult<Vec<PaperItem>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: server.to_string(),
        detail: e.to_string(),
    })?;
    let collection = val
        .get("collection")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in collection.iter().take(limit.clamp(1, 25)) {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .map(sanitize_paper_text)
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
        let version = item.get("version").and_then(Value::as_str).unwrap_or("1");
        let url = doi
            .as_deref()
            .map(|d| format!("https://www.{server}.org/content/{d}v{version}"))
            .unwrap_or_else(|| format!("https://www.{server}.org/"));
        let pdf_url = doi
            .as_deref()
            .map(|d| format!("https://www.{server}.org/content/{d}v{version}.full.pdf"));
        let authors: Vec<String> = item
            .get("authors")
            .and_then(Value::as_str)
            .map(|s| {
                s.split(';')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let year = item
            .get("date")
            .and_then(Value::as_str)
            .and_then(|d| d.get(0..4).and_then(|y| y.parse::<u16>().ok()));
        let abstract_text = truncate_chars(
            &sanitize_paper_text(item.get("abstract").and_then(Value::as_str).unwrap_or("")),
            1000,
        );
        let bibtex = format_bibtex(server, &title, &authors, year, doi.as_deref(), &url);
        out.push(PaperItem {
            source: server.to_string(),
            title,
            authors,
            year,
            abstract_text,
            url,
            pdf_url,
            doi,
            citations: None,
            bibtex,
        });
    }
    Ok(out)
}

async fn fetch_biorxiv_or_medrxiv(
    fetcher: &dyn Fetcher,
    server: &str,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    let trimmed = q.trim();
    if let Some(doi) = normalize_doi(trimmed) {
        let url = format!("https://api.biorxiv.org/details/{server}/{doi}/na/json");
        let raw = fetch_text_with_retry(fetcher, api_get(url), server, API_MAX_RETRIES).await?;
        return parse_biorxiv_json(&raw, server, limit);
    }
    if let Some((start, end)) = trimmed.split_once("..") {
        let start = start.trim();
        let end = end.trim();
        validate_biorxiv_date_range(start, end)?;
        let url = format!("https://api.biorxiv.org/details/{server}/{start}/{end}/0/json");
        let raw = fetch_text_with_retry(fetcher, api_get(url), server, API_MAX_RETRIES).await?;
        return parse_biorxiv_json(&raw, server, limit);
    }
    Err(SocialError::InvalidInput(format!(
        "{server} requires a DOI or a narrow date range YYYY-MM-DD..YYYY-MM-DD (max {BIORXIV_MAX_WINDOW_DAYS} days)"
    )))
}

/// Returns `Some("NCT...")` when `raw` looks like a ClinicalTrials.gov NCT identifier.
#[must_use]
pub fn normalize_nct_id(raw: &str) -> Option<String> {
    let s = raw.trim().to_ascii_uppercase();
    if s.len() == 11 && s.starts_with("NCT") && s[3..].bytes().all(|b| b.is_ascii_digit()) {
        Some(s)
    } else {
        None
    }
}

/// Parses a ClinicalTrials.gov APIv2 JSON response (single study or `studies` search payload).
pub fn parse_clinical_trials_json(json: &str, limit: usize) -> SocialResult<Vec<PaperItem>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "clinical_trials".to_string(),
        detail: e.to_string(),
    })?;
    let studies: Vec<&Value> = if let Some(arr) = val.get("studies").and_then(Value::as_array) {
        arr.iter().take(limit.clamp(1, 25)).collect()
    } else if val.get("protocolSection").is_some() {
        vec![&val]
    } else {
        Vec::new()
    };

    let mut out = Vec::new();
    for study in studies {
        let Some(proto) = study.get("protocolSection") else {
            continue;
        };
        let nct_id = proto
            .pointer("/identificationModule/nctId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let title = proto
            .pointer("/identificationModule/briefTitle")
            .or_else(|| proto.pointer("/identificationModule/officialTitle"))
            .and_then(Value::as_str)
            .map(sanitize_paper_text)
            .unwrap_or_default();
        if title.is_empty() && nct_id.is_empty() {
            continue;
        }
        let url = format!("https://clinicaltrials.gov/study/{nct_id}");
        let status = proto
            .pointer("/statusModule/overallStatus")
            .and_then(Value::as_str)
            .unwrap_or("");
        let phases: Vec<&str> = proto
            .pointer("/designModule/phases")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let conditions: Vec<&str> = proto
            .pointer("/conditionsModule/conditions")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let sponsor = proto
            .pointer("/sponsorCollaboratorsModule/leadSponsor/name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let year = proto
            .pointer("/statusModule/startDateStruct/date")
            .and_then(Value::as_str)
            .and_then(|d| d.get(0..4).and_then(|y| y.parse::<u16>().ok()));
        let brief_summary = proto
            .pointer("/descriptionModule/briefSummary")
            .and_then(Value::as_str)
            .map(sanitize_paper_text)
            .unwrap_or_default();
        let mut meta_parts = Vec::new();
        if !status.is_empty() {
            meta_parts.push(format!("Status: {status}"));
        }
        if !phases.is_empty() {
            meta_parts.push(format!("Phase: {}", phases.join(", ")));
        }
        if !conditions.is_empty() {
            meta_parts.push(format!("Conditions: {}", conditions.join(", ")));
        }
        let combined = if meta_parts.is_empty() {
            brief_summary
        } else if brief_summary.is_empty() {
            meta_parts.join(" | ")
        } else {
            format!("{} — {brief_summary}", meta_parts.join(" | "))
        };
        let abstract_text = truncate_chars(&combined, 1000);
        let authors: Vec<String> = sponsor.into_iter().collect();
        let bibtex = format_bibtex("clinical_trials", &title, &authors, year, None, &url);
        out.push(PaperItem {
            source: "clinical_trials".to_string(),
            title,
            authors,
            year,
            abstract_text,
            url,
            pdf_url: None,
            doi: None,
            citations: None,
            bibtex,
        });
    }
    Ok(out)
}

async fn fetch_clinical_trials(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<PaperItem>> {
    const FIELDS: &str = "NCTId,BriefTitle,OfficialTitle,BriefSummary,OverallStatus,Phase,StartDate,LeadSponsorName,Condition";
    let url = if let Some(nct) = normalize_nct_id(q) {
        format!("https://clinicaltrials.gov/api/v2/studies/{nct}?fields={FIELDS}")
    } else {
        format!(
            "https://clinicaltrials.gov/api/v2/studies?query.term={}&pageSize={limit}&fields={FIELDS}",
            encode_param(q)
        )
    };
    let raw =
        fetch_text_with_retry(fetcher, api_get(url), "clinical_trials", API_MAX_RETRIES).await?;
    parse_clinical_trials_json(&raw, limit)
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

    #[test]
    fn arxiv_id_normalization_and_exact_ranking_work() {
        assert_eq!(
            normalize_arxiv_id("1706.03762").as_deref(),
            Some("1706.03762")
        );
        assert_eq!(
            normalize_arxiv_id("https://arxiv.org/abs/2612.00023").as_deref(),
            Some("2612.00023")
        );
        assert_eq!(
            normalize_arxiv_id("http://arxiv.org/pdf/1706.03762v7.pdf").as_deref(),
            Some("1706.03762v7")
        );
        assert_eq!(normalize_arxiv_id("attention is all you need"), None);

        let mk = |src: &str, title: &str, year: u16, url: &str, doi: Option<&str>| PaperItem {
            source: src.to_string(),
            title: title.to_string(),
            authors: vec!["Ashish Vaswani".to_string()],
            year: Some(year),
            abstract_text: String::new(),
            url: url.to_string(),
            pdf_url: None,
            doi: doi.map(str::to_string),
            citations: None,
            bibtex: format_bibtex(
                src,
                title,
                &["Ashish Vaswani".to_string()],
                Some(year),
                doi,
                url,
            ),
        };
        let papers = vec![
            mk(
                "arxiv",
                "Recent Survey",
                2026,
                "https://arxiv.org/abs/2601.00001",
                None,
            ),
            mk(
                "arxiv",
                "Attention Is All You Need",
                2017,
                "http://arxiv.org/abs/1706.03762v7",
                None,
            ),
        ];
        let by_id = dedup_and_rank_papers_for_query(papers.clone(), "1706.03762");
        assert_eq!(by_id[0].title, "Attention Is All You Need");
        let by_title = dedup_and_rank_papers_for_query(papers, "attention is all you need");
        assert_eq!(by_title[0].title, "Attention Is All You Need");
    }

    #[test]
    fn bibtex_escapes_special_chars_and_disambiguates_keys() {
        let bib = format_bibtex(
            "arxiv",
            "100% Fast {Rust} & C++",
            &["Jane Doe".to_string()],
            Some(2025),
            None,
            "http://arxiv.org/abs/2501.00001",
        );
        assert!(bib.contains(r"100\% Fast \{Rust\} \& C++"));
        assert!(bib.contains("https://arxiv.org/abs/2501.00001"));

        let mk = |title: &str| PaperItem {
            source: "arxiv".to_string(),
            title: title.to_string(),
            authors: vec!["Jane Doe".to_string()],
            year: Some(2025),
            abstract_text: String::new(),
            url: "https://arxiv.org/abs/2501.00001".to_string(),
            pdf_url: None,
            doi: None,
            citations: None,
            bibtex: format_bibtex(
                "arxiv",
                title,
                &["Jane Doe".to_string()],
                Some(2025),
                None,
                "https://arxiv.org/abs/2501.00001",
            ),
        };
        let ranked = dedup_and_rank_papers_for_query(vec![mk("Alpha"), mk("Beta")], "");
        assert_ne!(
            ranked[0].bibtex.lines().next(),
            ranked[1].bibtex.lines().next()
        );
    }

    #[test]
    fn dedup_key_merges_dx_doi_org_prefix() {
        let mk = |doi: &str, cit: u64| PaperItem {
            source: "arxiv".to_string(),
            title: "Same Paper".to_string(),
            authors: vec![],
            year: Some(2024),
            abstract_text: String::new(),
            url: "https://example.org".to_string(),
            pdf_url: None,
            doi: Some(doi.to_string()),
            citations: Some(cit),
            bibtex: String::new(),
        };
        let ranked = dedup_and_rank_papers(vec![
            mk("http://dx.doi.org/10.1038/nature14539", 10),
            mk("https://doi.org/10.1038/NATURE14539", 99),
        ]);
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].citations, Some(99));
    }

    #[tokio::test]
    async fn fetch_arxiv_parses_doi_and_normalizes_https_urls() {
        let mock = Arc::new(MockFetcher::new().with_xml(
            "export.arxiv.org",
            r#"<feed><entry><id>http://arxiv.org/abs/1706.03762v7</id><title>Attention Is All You Need</title><summary>Transformers</summary><published>2017-06-12T00:00:00Z</published><author><name>Ashish Vaswani</name></author><arxiv:doi>10.48550/arXiv.1706.03762</arxiv:doi><link title="pdf" href="http://arxiv.org/pdf/1706.03762v7"/></entry></feed>"#,
        ));
        let mut q = PaperQuery::new("https://arxiv.org/abs/1706.03762");
        q.sources = vec![PaperSource::Arxiv];
        let res = search_papers(mock, q).await.expect("arxiv lookup");
        assert_eq!(res.items.len(), 1);
        let p = &res.items[0];
        assert_eq!(p.url, "https://arxiv.org/abs/1706.03762v7");
        assert_eq!(
            p.pdf_url.as_deref(),
            Some("https://arxiv.org/pdf/1706.03762v7")
        );
        assert_eq!(p.doi.as_deref(), Some("10.48550/arxiv.1706.03762"));
        assert!(p.bibtex.contains("doi = {10.48550/arxiv.1706.03762}"));
    }

    #[test]
    fn oa_content_type_allows_xml_and_europe_pmc_selects_oa_pdf_or_xml() {
        assert!(is_allowed_oa_content_type("application/xml"));
        assert!(is_allowed_oa_content_type("text/xml; charset=utf-8"));
        assert!(is_allowed_oa_content_type("application/pdf"));
        assert!(!is_allowed_oa_content_type("application/javascript"));

        let record_pdf: Value = serde_json::from_str(
            r#"{"fullTextUrlList":{"fullTextUrl":[
                {"availabilityCode":"S","documentStyle":"html","url":"https://example.org/html"},
                {"availabilityCode":"OA","documentStyle":"xml","url":"https://example.org/article.xml"},
                {"availabilityCode":"OA","documentStyle":"pdf","url":"https://example.org/article.pdf"}
            ]}}"#,
        )
        .expect("json");
        assert_eq!(
            select_europe_pmc_oa_url(&record_pdf).as_deref(),
            Some("https://example.org/article.pdf")
        );

        let record_xml: Value = serde_json::from_str(
            r#"{"fullTextUrlList":{"fullTextUrl":[
                {"availabilityCode":"S","documentStyle":"html","url":"https://example.org/html"},
                {"availabilityCode":"OA","documentStyle":"xml","url":"https://example.org/article.xml"}
            ]}}"#,
        )
        .expect("json");
        assert_eq!(
            select_europe_pmc_oa_url(&record_xml).as_deref(),
            Some("https://example.org/article.xml")
        );
    }

    #[tokio::test]
    async fn pubmed_esearch_and_efetch_xml_parse_correctly() {
        let efetch_xml = r#"<PubmedArticleSet>
          <PubmedArticle>
            <MedlineCitation>
              <PMID Version="1">39123456</PMID>
              <Article>
                <ArticleTitle>CRISPR <i>in vivo</i> editing outcomes.</ArticleTitle>
                <Abstract>
                  <AbstractText Label="BACKGROUND">Gene editing background.</AbstractText>
                  <AbstractText Label="RESULTS">High precision observed.</AbstractText>
                </Abstract>
                <AuthorList>
                  <Author><LastName>Doudna</LastName><ForeName>Jennifer</ForeName></Author>
                  <Author><CollectiveName>Consortium Group</CollectiveName></Author>
                </AuthorList>
                <Journal><JournalIssue><PubDate><Year>2025</Year></PubDate></JournalIssue></Journal>
              </Article>
            </MedlineCitation>
            <PubmedData>
              <ArticleIdList>
                <ArticleId IdType="doi">10.1038/s41586-025-00001-x</ArticleId>
                <ArticleId IdType="pmc">PMC1234567</ArticleId>
              </ArticleIdList>
            </PubmedData>
          </PubmedArticle>
        </PubmedArticleSet>"#;
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "esearch.fcgi",
                    r#"{"esearchresult":{"idlist":["39123456"]}}"#,
                )
                .with_xml("efetch.fcgi", efetch_xml),
        );
        let mut q = PaperQuery::new("CRISPR");
        q.sources = vec![PaperSource::PubMed];
        let res = search_papers(mock, q).await.expect("pubmed");
        assert_eq!(res.items.len(), 1);
        let p = &res.items[0];
        assert_eq!(p.source, "pubmed");
        assert_eq!(p.url, "https://pubmed.ncbi.nlm.nih.gov/39123456/");
        assert_eq!(p.year, Some(2025));
        assert_eq!(p.doi.as_deref(), Some("10.1038/s41586-025-00001-x"));
        assert_eq!(
            p.pdf_url.as_deref(),
            Some("https://pmc.ncbi.nlm.nih.gov/articles/PMC1234567/pdf/")
        );
        assert!(
            p.abstract_text
                .contains("BACKGROUND: Gene editing background.")
        );
        assert_eq!(p.authors, vec!["Jennifer Doudna", "Consortium Group"]);
    }

    #[tokio::test]
    async fn biorxiv_doi_lookup_and_date_window_guardrail() {
        assert_eq!(
            validate_biorxiv_date_range("2026-01-01", "2026-01-31").unwrap(),
            30
        );
        let too_wide = validate_biorxiv_date_range("2026-01-01", "2026-03-01").unwrap_err();
        assert!(too_wide.to_string().contains("31 days"));

        let fixture = r#"{"collection":[{
            "doi":"10.1101/2026.01.01.123456",
            "title":"Preprint Study",
            "authors":"Smith, J.; Doe, A.",
            "date":"2026-01-05",
            "version":"2",
            "abstract":"Summary text"
        }]}"#;
        let mock = Arc::new(MockFetcher::new().with_json("api.biorxiv.org", fixture));
        let mut q = PaperQuery::new("10.1101/2026.01.01.123456");
        q.sources = vec![PaperSource::BioRxiv];
        let res = search_papers(mock, q).await.expect("biorxiv");
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].source, "biorxiv");
        assert_eq!(res.items[0].year, Some(2026));
        assert!(
            res.items[0]
                .pdf_url
                .as_deref()
                .unwrap()
                .ends_with("v2.full.pdf")
        );
    }

    #[tokio::test]
    async fn clinical_trials_v2_search_and_nct_lookup() {
        assert_eq!(
            normalize_nct_id("nct01234567").as_deref(),
            Some("NCT01234567")
        );
        assert_eq!(normalize_nct_id("diabetes"), None);

        let fixture = r#"{"studies":[{
            "protocolSection":{
                "identificationModule":{"nctId":"NCT01234567","briefTitle":"Phase 3 mRNA Trial"},
                "statusModule":{"overallStatus":"RECRUITING","startDateStruct":{"date":"2025-04-01"}},
                "designModule":{"phases":["PHASE3"]},
                "conditionsModule":{"conditions":["Influenza"]},
                "sponsorCollaboratorsModule":{"leadSponsor":{"name":"Acme Bio"}},
                "descriptionModule":{"briefSummary":"Randomized controlled study."}
            }
        }]}"#;
        let mock = Arc::new(MockFetcher::new().with_json("clinicaltrials.gov", fixture));
        let mut q = PaperQuery::new("NCT01234567");
        q.sources = vec![PaperSource::ClinicalTrials];
        let res = search_papers(mock, q).await.expect("clinical trials");
        assert_eq!(res.items.len(), 1);
        let t = &res.items[0];
        assert_eq!(t.source, "clinical_trials");
        assert_eq!(t.url, "https://clinicaltrials.gov/study/NCT01234567");
        assert_eq!(t.year, Some(2025));
        assert!(t.abstract_text.contains("RECRUITING"));
        assert!(t.abstract_text.contains("PHASE3"));
        assert_eq!(t.authors, vec!["Acme Bio"]);
    }
}
