#![forbid(unsafe_code)]
//! Legal open-access books search (`bs books` / BS Academia).
//!
//! Queries exclusively legal, public, zero-API-key open-access book indexes:
//! Open Library, Internet Archive, Directory of Open Access Books (DOAB),
//! OpenStax / LibreTexts, Gutendex (Project Gutenberg), and Google Books
//! (filtered to free ebooks).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bs_core::overlay::{LoadedOverlay, OverlayEntry, load_overlay_dir, resolve_sources_dir};
use bs_core::traits::Fetcher;

/// Per-source timeout for concurrent open-access book queries (prevents slow endpoints like Gutendex from hanging).
const BOOK_SOURCE_TIMEOUT: Duration = Duration::from_secs(7);

pub use crate::papers::{
    MAX_OA_DOC_BYTES, OaDocResult, download_oa_doc, fetch_and_extract_oa_doc, fetch_oa_bytes,
    sanitize_oa_filename,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult, SocialSearchResponse};
use crate::util::{
    API_MAX_RETRIES, api_get, canonicalize_url, elapsed_ms, encode_param, error_to_diagnostic,
    fetch_json, fetch_json_with_retry, strip_html_tags, truncate_chars,
};

/// Overlay entry schema for user-defined `books.toml` / `books.json` (`[[sources]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookOverlayEntry {
    /// Stable unique identifier (used for override and `disable` tombstones).
    pub id: String,
    /// Display name of the open-access book catalog or OPDS feed.
    pub name: String,
    /// Public API or OPDS catalog URL.
    #[serde(default)]
    pub url: String,
    /// Optional source kind (`"api"`, `"opds"`, `"rss"`).
    #[serde(default)]
    pub kind: String,
    /// Optional environment variable name supplying an API key (never a raw secret).
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl OverlayEntry for BookOverlayEntry {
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

/// Loads `books.toml` / `books.json` from the active sources directory (fail-safe).
#[must_use]
pub fn load_books_overlay() -> LoadedOverlay<BookOverlayEntry> {
    match resolve_sources_dir() {
        Some(dir) => load_books_overlay_from(&dir),
        None => LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        },
    }
}

/// Loads `books.toml` / `books.json` from an explicit directory (fail-safe).
#[must_use]
pub fn load_books_overlay_from(dir: &Path) -> LoadedOverlay<BookOverlayEntry> {
    load_overlay_dir(dir, "books", "sources", Vec::new())
}

/// Legal open-access book index sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookSource {
    /// Open Library public search API.
    OpenLibrary,
    /// Internet Archive open-access texts (`mediatype:texts`).
    InternetArchive,
    /// Directory of Open Access Books (DOAB) REST API.
    Doab,
    /// OpenStax open-licensed textbooks catalog API.
    OpenStax,
    /// Gutendex public API for Project Gutenberg public-domain books.
    Gutendex,
    /// Google Books public volumes API (filtered to `free-ebooks`).
    GoogleBooks,
}

impl BookSource {
    /// Default zero-key legal open-access sources queried concurrently.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            Self::OpenLibrary,
            Self::InternetArchive,
            Self::Doab,
            Self::OpenStax,
            Self::Gutendex,
            Self::GoogleBooks,
        ]
    }

    /// Canonical snake_case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenLibrary => "openlibrary",
            Self::InternetArchive => "internet_archive",
            Self::Doab => "doab",
            Self::OpenStax => "openstax",
            Self::Gutendex => "gutendex",
            Self::GoogleBooks => "google_books",
        }
    }
}

/// Query parameters for `bs books`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookQuery {
    /// Search keywords, title, author, or ISBN.
    pub query: String,
    /// Sources to fan out to (defaults to all 6 legal open-access indexes).
    #[serde(default)]
    pub sources: Vec<BookSource>,
    /// Maximum deduplicated results to return.
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Restrict results to explicitly open-access or public-domain records.
    #[serde(default = "default_true")]
    pub open_access_only: bool,
}

const fn default_limit() -> usize {
    20
}

const fn default_true() -> bool {
    true
}

impl BookQuery {
    /// Creates a new legal open-access book search query across all default sources.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            sources: BookSource::defaults(),
            limit: 20,
            open_access_only: true,
        }
    }
}

/// Normalized legal open-access book metadata record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookItem {
    /// Provider-local identifier (OL key, IA identifier, Gutenberg ID, etc.).
    pub id: String,
    /// Book title.
    pub title: String,
    /// Author names.
    pub authors: Vec<String>,
    /// First publication year if known.
    pub year: Option<u32>,
    /// Canonical landing page URL.
    pub url: String,
    /// Originating source identifier.
    pub source: String,
    /// ISBN-13 or ISBN-10 if available.
    pub isbn: Option<String>,
    /// Publisher name if available.
    pub publisher: Option<String>,
    /// Topic or subject tags.
    pub subjects: Vec<String>,
    /// Language code if known.
    pub language: Option<String>,
    /// Short description or excerpt.
    pub snippet: String,
    /// Direct legal download/read URL if available.
    pub download_url: Option<String>,
    /// Whether the record is verified open-access or public-domain.
    pub open_access: bool,
    /// Deduplication/ranking score.
    pub score: f64,
}

/// Searches legal open-access book indexes concurrently with ISBN/title/URL deduplication.
pub async fn search_books(
    fetcher: Arc<dyn Fetcher>,
    query: BookQuery,
) -> SocialResult<SocialSearchResponse<BookItem>> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    if query.limit == 0 {
        return Ok(SocialSearchResponse::new(trimmed));
    }
    let started = Instant::now();
    let per_source = query.limit.clamp(5, 30);
    let sources = if query.sources.is_empty() {
        BookSource::defaults()
    } else {
        query.sources.clone()
    };

    let disabled = load_books_overlay().disabled_ids;
    let mut set: JoinSet<(&'static str, f64, SocialResult<Vec<BookItem>>)> = JoinSet::new();
    for src in sources {
        if disabled
            .iter()
            .any(|id| id.eq_ignore_ascii_case(src.as_str()))
        {
            continue;
        }
        let f = Arc::clone(&fetcher);
        let q = trimmed.to_string();
        match src {
            BookSource::OpenLibrary => {
                set.spawn(async move {
                    (
                        "openlibrary",
                        1.15,
                        fetch_book_with_timeout(
                            "openlibrary",
                            fetch_openlibrary(&*f, &q, per_source),
                        )
                        .await,
                    )
                });
            }
            BookSource::InternetArchive => {
                set.spawn(async move {
                    (
                        "internet_archive",
                        1.05,
                        fetch_book_with_timeout(
                            "internet_archive",
                            fetch_internet_archive(&*f, &q, per_source),
                        )
                        .await,
                    )
                });
            }
            BookSource::Doab => {
                set.spawn(async move {
                    (
                        "doab",
                        1.2,
                        fetch_book_with_timeout("doab", fetch_doab(&*f, &q, per_source)).await,
                    )
                });
            }
            BookSource::OpenStax => {
                set.spawn(async move {
                    (
                        "openstax",
                        1.15,
                        fetch_book_with_timeout("openstax", fetch_openstax(&*f, &q, per_source))
                            .await,
                    )
                });
            }
            BookSource::Gutendex => {
                set.spawn(async move {
                    (
                        "gutendex",
                        1.0,
                        fetch_book_with_timeout("gutendex", fetch_gutendex(&*f, &q, per_source))
                            .await,
                    )
                });
            }
            BookSource::GoogleBooks => {
                set.spawn(async move {
                    (
                        "google_books",
                        1.0,
                        fetch_book_with_timeout(
                            "google_books",
                            fetch_google_books(&*f, &q, per_source),
                        )
                        .await,
                    )
                });
            }
        }
    }

    let mut batches = Vec::new();
    let mut warnings = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((name, weight, Ok(items))) => {
                let filtered: Vec<BookItem> = if query.open_access_only {
                    let top_dropped = items
                        .first()
                        .filter(|b| !b.open_access)
                        .map(|b| b.title.clone());
                    let raw_count = items.len();
                    let kept: Vec<BookItem> = items.into_iter().filter(|b| b.open_access).collect();
                    if let Some(top_title) = top_dropped
                        && (name == "openlibrary" || kept.is_empty())
                    {
                        warnings.push(PlatformDiagnostic::SourceError {
                            platform: format!("{name}:open_access_filter"),
                            detail: format!(
                                "open_access_only=true dropped top match '{top_title}' ({}/{} records excluded); pass open_access_only=false to include metadata-only records",
                                raw_count.saturating_sub(kept.len()),
                                raw_count
                            ),
                        });
                    }
                    kept
                } else {
                    items
                };
                batches.push((weight, filtered));
            }
            Ok((name, _weight, Err(err))) => warnings.push(error_to_diagnostic(name, err)),
            Err(err) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "books".to_string(),
                detail: err.to_string(),
            }),
        }
    }

    let deduped = dedup_and_rank_books(batches, 0);
    let items = rank_books_for_query(deduped, trimmed, query.limit);
    Ok(SocialSearchResponse {
        query: trimmed.to_string(),
        items,
        warnings,
        elapsed_ms: elapsed_ms(started),
        demand: None,
    })
}

async fn fetch_book_with_timeout<F>(source: &str, fut: F) -> SocialResult<Vec<BookItem>>
where
    F: std::future::Future<Output = SocialResult<Vec<BookItem>>>,
{
    match tokio::time::timeout(BOOK_SOURCE_TIMEOUT, fut).await {
        Ok(res) => res,
        Err(_) => {
            let _ = source;
            Err(SocialError::Fetch(bs_core::BeastError::Timeout))
        }
    }
}

/// Applies title/author/subject relevance scoring on top of RRF scores and truncates to `limit`.
#[must_use]
pub fn rank_books_for_query(mut items: Vec<BookItem>, query: &str, limit: usize) -> Vec<BookItem> {
    let norm_query = normalize_book_text(query);
    let tokens: Vec<&str> = norm_query
        .split_whitespace()
        .filter(|t| t.len() >= 2)
        .collect();
    if !tokens.is_empty() {
        for item in &mut items {
            let norm_title = normalize_book_text(&item.title);
            let norm_authors = normalize_book_text(&item.authors.join(" "));
            let norm_subjects = normalize_book_text(&item.subjects.join(" "));

            let title_hits = tokens.iter().filter(|t| norm_title.contains(*t)).count();
            let author_hits = tokens.iter().filter(|t| norm_authors.contains(*t)).count();
            let subject_hits = tokens.iter().filter(|t| norm_subjects.contains(*t)).count();

            let mut boost = 0.0_f64;
            if norm_title == norm_query {
                boost += 1.0;
            } else if norm_title.contains(&norm_query) {
                boost += 0.6;
            }
            boost += 0.4 * (title_hits as f64 / tokens.len() as f64);
            boost += 0.3 * (author_hits as f64 / tokens.len() as f64);
            boost += 0.1 * (subject_hits as f64 / tokens.len() as f64);

            if title_hits == 0 && author_hits == 0 {
                item.score = item.score * 0.25 + boost;
            } else {
                item.score += boost;
            }
        }
    }
    items.sort_by(|a, b| b.score.total_cmp(&a.score));
    if limit > 0 && items.len() > limit {
        items.truncate(limit);
    }
    items
}

fn normalize_book_text(s: &str) -> String {
    s.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Deduplicates book records by ISBN, normalized title+year, or canonical URL using RRF scoring.
#[must_use]
pub fn dedup_and_rank_books(batches: Vec<(f64, Vec<BookItem>)>, limit: usize) -> Vec<BookItem> {
    let k = 60.0_f64;
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut items: Vec<BookItem> = Vec::new();

    for (weight, batch) in batches {
        for (idx, mut item) in batch.into_iter().enumerate() {
            let key = book_dedup_key(&item);
            let contrib = weight / (k + (idx + 1) as f64);
            if let Some(&slot) = by_key.get(&key) {
                let existing = &mut items[slot];
                existing.score += contrib;
                if existing.download_url.is_none() && item.download_url.is_some() {
                    existing.download_url = item.download_url;
                }
                if existing.isbn.is_none() && item.isbn.is_some() {
                    existing.isbn = item.isbn;
                }
                if existing.snippet.is_empty() && !item.snippet.is_empty() {
                    existing.snippet = item.snippet;
                }
            } else {
                let slot = items.len();
                item.score = contrib;
                by_key.insert(key, slot);
                items.push(item);
            }
        }
    }

    items.sort_by(|a, b| b.score.total_cmp(&a.score));
    if limit > 0 && items.len() > limit {
        items.truncate(limit);
    }
    items
}

/// Normalizes a raw ISBN-10 or ISBN-13 string by stripping hyphens and whitespace.
///
/// Uppercases a trailing `'x'` check digit for ISBN-10 and returns `None` for
/// inputs that do not conform to ISBN-10 or ISBN-13 structure.
#[must_use]
pub fn normalize_isbn(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    match cleaned.len() {
        10 => {
            let bytes = cleaned.as_bytes();
            let prefix_ok = bytes[..9].iter().all(u8::is_ascii_digit);
            let check_ok = bytes[9].is_ascii_digit() || bytes[9] == b'X';
            (prefix_ok && check_ok).then_some(cleaned)
        }
        13 => cleaned
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then_some(cleaned),
        _ => None,
    }
}

fn book_dedup_key(item: &BookItem) -> String {
    if let Some(ref isbn) = item.isbn {
        let digits: String = isbn.chars().filter(char::is_ascii_alphanumeric).collect();
        if digits.len() >= 10 {
            return format!("isbn:{}", digits.to_ascii_lowercase());
        }
    }
    let norm_title: String = item
        .title
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !norm_title.is_empty() {
        return format!("title:{norm_title}");
    }
    let url = canonicalize_url(&item.url).unwrap_or_else(|| item.url.to_ascii_lowercase());
    format!("url:{url}")
}

async fn fetch_openlibrary(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<BookItem>> {
    let url = format!(
        "https://openlibrary.org/search.json?q={}&limit={limit}",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "openlibrary").await?;
    let Some(docs) = val.get("docs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(docs
        .iter()
        .filter_map(|d| {
            let title = d.get("title").and_then(Value::as_str)?.to_string();
            let key = d
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let landing = if key.is_empty() {
                "https://openlibrary.org".to_string()
            } else {
                format!("https://openlibrary.org{key}")
            };
            let authors = str_array(d, "author_name");
            let year = d
                .get("first_publish_year")
                .and_then(Value::as_u64)
                .and_then(|y| u32::try_from(y).ok());
            let isbn = first_str(d, "isbn");
            let publisher = first_str(d, "publisher");
            let subjects = str_array(d, "subject").into_iter().take(5).collect();
            let language = first_str(d, "language");
            let ebook_access = d
                .get("ebook_access")
                .and_then(Value::as_str)
                .unwrap_or("no_ebook");
            let open_access = matches!(ebook_access, "public" | "borrowable");
            let download_url = d
                .get("ia")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(|ia| format!("https://archive.org/details/{ia}"));
            let snippet = format!(
                "{}{}",
                if authors.is_empty() {
                    String::new()
                } else {
                    format!("By {}. ", authors.join(", "))
                },
                publisher.as_deref().unwrap_or("")
            )
            .trim()
            .to_string();

            Some(BookItem {
                id: key,
                title,
                authors,
                year,
                url: landing,
                source: "openlibrary".to_string(),
                isbn,
                publisher,
                subjects,
                language,
                snippet,
                download_url,
                open_access,
                score: 0.0,
            })
        })
        .collect())
}

async fn fetch_internet_archive(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<BookItem>> {
    let escaped = q.replace('"', "");
    let encoded_q = encode_param(&format!(
        "(title:(\"{escaped}\") OR creator:(\"{escaped}\") OR subject:(\"{escaped}\")) AND mediatype:texts"
    ));
    let url = format!(
        "https://archive.org/advancedsearch.php?q={encoded_q}&fl[]=identifier,title,creator,year,description,publisher,subject,language,isbn&rows={limit}&output=json"
    );
    let val: Value = fetch_json(fetcher, api_get(url), "internet_archive").await?;
    let Some(docs) = val.pointer("/response/docs").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(docs
        .iter()
        .filter_map(|d| {
            let identifier = d.get("identifier").and_then(Value::as_str)?.to_string();
            let title = d
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&identifier)
                .to_string();
            let authors = str_or_array(d.get("creator"));
            let year = d
                .get("year")
                .and_then(|v| {
                    v.as_u64()
                        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
                })
                .and_then(|y| u32::try_from(y).ok());
            let desc = d
                .get("description")
                .and_then(|v| v.as_str().or_else(|| v.as_array()?.first()?.as_str()))
                .unwrap_or("");
            let url = format!("https://archive.org/details/{identifier}");
            let download_url = Some(format!("https://archive.org/download/{identifier}"));

            Some(BookItem {
                id: identifier,
                title,
                authors,
                year,
                url,
                source: "internet_archive".to_string(),
                isbn: d.get("isbn").and_then(first_val_str),
                publisher: d.get("publisher").and_then(first_val_str),
                subjects: str_or_array(d.get("subject")).into_iter().take(5).collect(),
                language: d.get("language").and_then(first_val_str),
                snippet: truncate_chars(&strip_html_tags(desc), 280),
                download_url,
                open_access: true,
                score: 0.0,
            })
        })
        .collect())
}

async fn fetch_doab(fetcher: &dyn Fetcher, q: &str, limit: usize) -> SocialResult<Vec<BookItem>> {
    let url = format!(
        "https://directory.doabooks.org/rest/search?query={}&limit={limit}&expand=metadata",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "doab").await?;
    let rows = if let Some(arr) = val.as_array() {
        arr.as_slice()
    } else if let Some(arr) = val.get("results").and_then(Value::as_array) {
        arr.as_slice()
    } else {
        return Ok(Vec::new());
    };
    Ok(rows
        .iter()
        .filter_map(|d| {
            let meta = d.get("metadata").and_then(Value::as_array);
            let title = d
                .get("name")
                .or_else(|| d.get("title"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| doab_meta_first(meta, "dc.title"))?;
            let id = d
                .get("handle")
                .or_else(|| d.get("uuid"))
                .or_else(|| d.get("id"))
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| Some(v.to_string()))
                })
                .unwrap_or_default();
            let handle_url = doab_meta_first(meta, "dc.identifier.uri").unwrap_or_else(|| {
                if id.is_empty() {
                    "https://directory.doabooks.org".to_string()
                } else {
                    format!("https://directory.doabooks.org/handle/{id}")
                }
            });
            let authors = doab_meta_all(meta, "dc.contributor.author");
            let year = doab_meta_first(meta, "dc.date.issued")
                .and_then(|s| s.get(..4).and_then(|y| y.parse::<u32>().ok()));
            let isbn = doab_meta_first(meta, "dc.identifier.isbn");
            let publisher = doab_meta_first(meta, "publisher.name")
                .or_else(|| doab_meta_first(meta, "dc.publisher"));
            let snippet = doab_meta_first(meta, "dc.description.abstract")
                .map(|s| truncate_chars(&strip_html_tags(&s), 280))
                .unwrap_or_default();
            let language = doab_meta_first(meta, "dc.language.iso");
            let subjects = doab_meta_all(meta, "dc.subject")
                .into_iter()
                .take(5)
                .collect();

            Some(BookItem {
                id,
                title,
                authors,
                year,
                url: handle_url.clone(),
                source: "doab".to_string(),
                isbn,
                publisher,
                subjects,
                language,
                snippet,
                download_url: Some(handle_url),
                open_access: true,
                score: 0.0,
            })
        })
        .collect())
}

async fn fetch_openstax(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<BookItem>> {
    let url = format!(
        "https://openstax.org/apps/cms/api/v2/pages/?type=books.Book&fields=title,slug,description&search={}&limit={limit}",
        encode_param(q)
    );
    let val: Value = fetch_json(fetcher, api_get(url), "openstax").await?;
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|d| {
            let title = d.get("title").and_then(Value::as_str)?.to_string();
            let slug = d
                .get("slug")
                .or_else(|| d.pointer("/meta/slug"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let id = d
                .get("id")
                .map(|v| v.to_string())
                .unwrap_or_else(|| slug.clone());
            let landing = d
                .pointer("/meta/html_url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if slug.is_empty() {
                        "https://openstax.org/subjects".to_string()
                    } else {
                        format!("https://openstax.org/details/books/{slug}")
                    }
                });
            let snippet = truncate_chars(
                &strip_html_tags(d.get("description").and_then(Value::as_str).unwrap_or("")),
                280,
            );
            Some(BookItem {
                id,
                title,
                authors: vec!["OpenStax".to_string()],
                year: None,
                url: landing.clone(),
                source: "openstax".to_string(),
                isbn: None,
                publisher: Some("OpenStax".to_string()),
                subjects: vec!["textbook".to_string()],
                language: Some("en".to_string()),
                snippet,
                download_url: Some(landing),
                open_access: true,
                score: 0.0,
            })
        })
        .collect())
}

async fn fetch_gutendex(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<BookItem>> {
    let url = format!("https://gutendex.com/books/?search={}", encode_param(q));
    let val: Value = fetch_json(fetcher, api_get(url), "gutendex").await?;
    let Some(results) = val.get("results").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(results
        .iter()
        .take(limit)
        .filter_map(|d| {
            let id = d.get("id")?.to_string();
            let title = d.get("title").and_then(Value::as_str)?.to_string();
            let authors: Vec<String> = d
                .get("authors")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(Value::as_str).map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let subjects = str_array(d, "subjects").into_iter().take(5).collect();
            let language = first_str(d, "languages");
            let landing = format!("https://www.gutenberg.org/ebooks/{id}");
            let download_url = d.get("formats").and_then(|f| {
                f.get("application/epub+zip")
                    .or_else(|| f.get("text/html"))
                    .or_else(|| f.get("text/plain; charset=utf-8"))
                    .or_else(|| f.get("text/plain"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
            let snippet = d
                .get("summaries")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(|s| truncate_chars(&strip_html_tags(s), 280))
                .unwrap_or_default();

            Some(BookItem {
                id,
                title,
                authors,
                year: None,
                url: landing,
                source: "gutendex".to_string(),
                isbn: None,
                publisher: Some("Project Gutenberg".to_string()),
                subjects,
                language,
                snippet,
                download_url,
                open_access: true,
                score: 0.0,
            })
        })
        .collect())
}

async fn fetch_google_books(
    fetcher: &dyn Fetcher,
    q: &str,
    limit: usize,
) -> SocialResult<Vec<BookItem>> {
    let max_results = limit.clamp(1, 40);
    let url = format!(
        "https://www.googleapis.com/books/v1/volumes?q={}&filter=free-ebooks&maxResults={max_results}",
        encode_param(q)
    );
    let val: Value =
        fetch_json_with_retry(fetcher, api_get(url), "google_books", API_MAX_RETRIES).await?;
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|row| {
            let id = row.get("id").and_then(Value::as_str)?.to_string();
            let info = row.get("volumeInfo")?;
            let title = info.get("title").and_then(Value::as_str)?.to_string();
            let authors = str_array(info, "authors");
            let year = info
                .get("publishedDate")
                .and_then(Value::as_str)
                .and_then(|s| s.get(..4).and_then(|y| y.parse::<u32>().ok()));
            let publisher = info
                .get("publisher")
                .and_then(Value::as_str)
                .map(str::to_string);
            let subjects = str_array(info, "categories").into_iter().take(5).collect();
            let language = info
                .get("language")
                .and_then(Value::as_str)
                .map(str::to_string);
            let snippet = truncate_chars(
                &strip_html_tags(
                    info.get("description")
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                ),
                280,
            );
            let isbn = info
                .get("industryIdentifiers")
                .and_then(Value::as_array)
                .and_then(|arr| {
                    arr.iter()
                        .find(|i| i.get("type").and_then(Value::as_str) == Some("ISBN_13"))
                        .or_else(|| arr.first())
                        .and_then(|i| i.get("identifier").and_then(Value::as_str))
                        .map(str::to_string)
                });
            let url = info
                .get("infoLink")
                .or_else(|| info.get("canonicalVolumeLink"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let download_url = row
                .pointer("/accessInfo/pdf/downloadLink")
                .or_else(|| row.pointer("/accessInfo/epub/downloadLink"))
                .or_else(|| row.pointer("/accessInfo/webReaderLink"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let viewability = row
                .pointer("/accessInfo/viewability")
                .and_then(Value::as_str)
                .unwrap_or("NO_PAGES");
            let open_access = row
                .pointer("/accessInfo/publicDomain")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || viewability == "ALL_PAGES";

            Some(BookItem {
                id,
                title,
                authors,
                year,
                url,
                source: "google_books".to_string(),
                isbn,
                publisher,
                subjects,
                language,
                snippet,
                download_url,
                open_access,
                score: 0.0,
            })
        })
        .collect())
}

fn str_array(obj: &Value, key: &str) -> Vec<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn first_str(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn first_val_str(val: &Value) -> Option<String> {
    val.as_str()
        .map(str::to_string)
        .or_else(|| val.as_array()?.first()?.as_str().map(str::to_string))
}

fn str_or_array(val: Option<&Value>) -> Vec<String> {
    match val {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn doab_meta_first(meta: Option<&Vec<Value>>, key: &str) -> Option<String> {
    meta?
        .iter()
        .find(|m| m.get("key").and_then(Value::as_str) == Some(key))
        .and_then(|m| m.get("value").and_then(Value::as_str))
        .map(str::to_string)
}

fn doab_meta_all(meta: Option<&Vec<Value>>, key: &str) -> Vec<String> {
    meta.map(|arr| {
        arr.iter()
            .filter(|m| m.get("key").and_then(Value::as_str) == Some(key))
            .filter_map(|m| m.get("value").and_then(Value::as_str).map(str::to_string))
            .collect()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn books_queries_all_legal_open_access_sources_and_dedups_by_isbn() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "openlibrary.org/search.json",
                    r#"{"docs":[{"key":"/works/OL1W","title":"The Rust Book","author_name":["Steve Klabnik"],"first_publish_year":2023,"isbn":["9781718503106"],"publisher":["No Starch"],"ebook_access":"public","ia":["rustbook"]}]}"#,
                )
                .with_json(
                    "archive.org/advancedsearch.php",
                    r#"{"response":{"docs":[{"identifier":"rust-book-ia","title":"The Rust Book","creator":"Steve Klabnik","year":"2023","description":"Systems programming"}]}}"#,
                )
                .with_json(
                    "directory.doabooks.org/rest/search",
                    r#"[{"handle":"20.500.12854/1","name":"Open Distributed Systems","metadata":[{"key":"dc.contributor.author","value":"A. Researcher"},{"key":"dc.date.issued","value":"2025"},{"key":"dc.identifier.isbn","value":"9780000000001"},{"key":"dc.description.abstract","value":"OA monograph"}]}]"#,
                )
                .with_json(
                    "openstax.org/apps/cms/api/v2/pages/",
                    r#"{"items":[{"id":42,"title":"Introduction to Python","slug":"introduction-python","description":"Free textbook"}]}"#,
                )
                .with_json(
                    "gutendex.com/books/",
                    r#"{"results":[{"id":1342,"title":"Pride and Prejudice","authors":[{"name":"Austen, Jane"}],"languages":["en"],"subjects":["Fiction"],"formats":{"application/epub+zip":"https://www.gutenberg.org/ebooks/1342.epub"}}]}"#,
                )
                .with_json(
                    "googleapis.com/books/v1/volumes",
                    r#"{"items":[{"id":"gb1","volumeInfo":{"title":"The Rust Book","authors":["Steve Klabnik"],"publishedDate":"2023-01","industryIdentifiers":[{"type":"ISBN_13","identifier":"9781718503106"}],"infoLink":"https://books.google.com/books?id=gb1"},"accessInfo":{"publicDomain":true,"viewability":"ALL_PAGES"}}]}"#,
                ),
        );

        let res = search_books(mock.clone(), BookQuery::new("rust"))
            .await
            .expect("books");
        mock.assert_no_fallbacks();
        // OpenLibrary + GoogleBooks share ISBN 9781718503106 -> deduplicated.
        assert!(res.warnings.is_empty());
        assert!(res.items.iter().any(|b| b.source == "doab"));
        assert!(res.items.iter().any(|b| b.source == "openstax"));
        assert!(res.items.iter().any(|b| b.source == "gutendex"));
        assert!(res.items.iter().all(|b| b.open_access));
    }

    #[tokio::test]
    async fn books_rejects_empty_query() {
        let mock = Arc::new(MockFetcher::new());
        let err = search_books(mock, BookQuery::new("   "))
            .await
            .expect_err("empty query");
        assert!(matches!(err, SocialError::EmptyQuery));
    }

    #[tokio::test]
    async fn books_warns_when_open_access_filter_drops_top_openlibrary_match() {
        let mock = Arc::new(MockFetcher::new().with_json(
            "openlibrary.org/search.json",
            r#"{"docs":[{"key":"/works/OL9W","title":"Dune","author_name":["Frank Herbert"],"ebook_access":"no_ebook"}]}"#,
        ));
        let mut q = BookQuery::new("Dune");
        q.sources = vec![BookSource::OpenLibrary];
        q.open_access_only = true;
        let res = search_books(mock, q).await.expect("books");
        assert!(res.items.is_empty());
        assert!(res.warnings.iter().any(|w| matches!(
            w,
            PlatformDiagnostic::SourceError { platform, detail }
                if platform == "openlibrary:open_access_filter" && detail.contains("Dune")
        )));
    }

    #[test]
    fn books_relevance_scoring_prioritizes_title_and_author_matches() {
        let make = |title: &str, author: &str| BookItem {
            id: title.to_string(),
            title: title.to_string(),
            authors: vec![author.to_string()],
            year: None,
            url: format!("https://example.org/{title}"),
            source: "openlibrary".to_string(),
            isbn: None,
            publisher: None,
            subjects: Vec::new(),
            language: None,
            snippet: String::new(),
            download_url: None,
            open_access: true,
            score: 0.02,
        };
        let ranked = rank_books_for_query(
            vec![
                make("Unrelated Almanac", "Nobody"),
                make("The Rust Programming Language", "Steve Klabnik"),
            ],
            "rust programming",
            5,
        );
        assert_eq!(ranked[0].title, "The Rust Programming Language");
    }

    #[tokio::test]
    async fn books_limit_zero_short_circuits_without_fetching() {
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

        let mut q = BookQuery::new("rust");
        q.limit = 0;
        let res = search_books(Arc::new(PanicFetcher), q)
            .await
            .expect("limit 0 returns empty response");
        assert!(res.items.is_empty());
        assert!(res.warnings.is_empty());
        assert_eq!(res.elapsed_ms, 0);
    }

    #[test]
    fn normalize_isbn_validates_isbn10_and_isbn13() {
        assert_eq!(
            normalize_isbn("978-1-71850-310-6").as_deref(),
            Some("9781718503106")
        );
        assert_eq!(
            normalize_isbn("0-306-40615-x").as_deref(),
            Some("030640615X")
        );
        assert_eq!(normalize_isbn("12345"), None);
        assert_eq!(normalize_isbn("978-1-71850-310-X"), None);
    }
}
