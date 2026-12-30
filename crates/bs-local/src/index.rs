//! BM25 full-text content indexing and search powered by `tantivy`
//! via `tokio::task::spawn_blocking`.

use crate::error::{LocalError, Result};
use crate::security::is_sensitive_path;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::sinks::UTF8;
use grep_searcher::{
    BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkContextKind, SinkMatch,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, STORED, STRING, Schema, TEXT, TantivyDocument, Value};
use tantivy::{Index, IndexWriter, Term, doc};

/// Default maximum file size (2 MiB) indexed into Tantivy.
pub const DEFAULT_MAX_INDEX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum bytes read from a single winning hit file when generating a snippet on demand.
const MAX_SNIPPET_READ_BYTES: u64 = 64 * 1024;

/// Maximum query character length forwarded to Tantivy's lenient query parser.
const MAX_QUERY_CHARS: usize = 2_048;

/// Schema version suffix for persistent on-disk Tantivy index directories.
const INDEX_SCHEMA_VERSION: &str = "v2";

/// Sidecar manifest filename storing `(mtime_unix_secs, size_bytes)` per indexed path.
const MANIFEST_FILENAME: &str = "manifest.json";

/// Binary extensions always skipped before `File::open`.
const SKIP_BINARY_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "ico", "bmp", "tif", "tiff", "psd", "avif", "svg", "mp3",
    "mp4", "mov", "avi", "mkv", "wav", "flac", "ogg", "webm", "m4a", "aac", "exe", "dll", "so",
    "dylib", "lib", "obj", "o", "a", "pdb", "wasm", "bin", "class", "pyc", "pyo", "woff", "woff2",
    "ttf", "otf", "eot", "tar", "gz", "bz2", "xz", "7z", "rar", "sqlite", "sqlite3", "db", "iso",
    "dmg", "lock",
];

/// Heavy document/archive container extensions skipped during bulk workspace indexing
/// so `bs local search` stays fast without opening binary containers.
const SKIP_HEAVY_CONTAINER_EXTS: &[&str] =
    &["pdf", "zip", "docx", "pptx", "xlsx", "odt", "ods", "epub"];

/// Summary statistics from an indexing pass.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStats {
    /// Number of text files indexed.
    pub indexed_files: usize,
    /// Number of files skipped (binary, oversized, unreadable, unchanged, or sensitive).
    pub skipped_files: usize,
}

/// A BM25 content search hit returned by Tantivy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentHit {
    /// File path.
    pub path: PathBuf,
    /// BM25 relevance score.
    pub score: f32,
    /// Matching snippet extracted from the file body.
    pub snippet: String,
    /// Last modification timestamp in seconds since the Unix epoch, if available.
    pub modified_unix: Option<u64>,
}

/// Options for streaming literal/regex content search backed by `grep-searcher` and `grep-regex`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrepSearchOptions {
    /// Treat `pattern` as a literal string rather than a regular expression.
    pub literal: bool,
    /// Force case-insensitive matching.
    pub case_insensitive: bool,
    /// Enable ripgrep-style smart-case matching (insensitive unless pattern has uppercase).
    pub smart_case: bool,
    /// Number of surrounding context lines before and after each match (`-C`).
    pub context_lines: usize,
    /// Maximum matches collected per file (`None` means unlimited).
    pub max_matches_per_file: Option<usize>,
    /// Maximum total matches returned across all files (`None` means unlimited).
    pub max_total_matches: Option<usize>,
}

impl Default for GrepSearchOptions {
    fn default() -> Self {
        Self {
            literal: false,
            case_insensitive: false,
            smart_case: true,
            context_lines: 0,
            max_matches_per_file: Some(20),
            max_total_matches: Some(100),
        }
    }
}

/// A single context line captured before or after a [`GrepMatch`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrepContextLine {
    /// 1-based line number, if available.
    pub line_number: Option<u64>,
    /// Trimmed-newline line text.
    pub text: String,
}

/// A streaming content match emitted by [`grep_search_paths`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrepMatch {
    /// File path containing the match.
    pub path: PathBuf,
    /// 1-based line number of the matching line.
    pub line_number: u64,
    /// Matching line text (without trailing CR/LF).
    pub line: String,
    /// Context lines preceding the match (`-C` / before-context).
    pub before_context: Vec<GrepContextLine>,
    /// Context lines following the match (`-C` / after-context).
    pub after_context: Vec<GrepContextLine>,
}

struct CollectingSink<'a> {
    path: &'a Path,
    remaining_total: usize,
    matches: &'a mut Vec<GrepMatch>,
    pending_before: Vec<GrepContextLine>,
    last_match_idx: Option<usize>,
    max_context: usize,
}

impl Sink for CollectingSink<'_> {
    type Error = std::io::Error;

    fn matched(
        &mut self,
        _searcher: &Searcher,
        mat: &SinkMatch<'_>,
    ) -> std::result::Result<bool, Self::Error> {
        if self.remaining_total == 0 {
            return Ok(false);
        }
        let line = String::from_utf8_lossy(mat.bytes())
            .trim_end_matches(['\r', '\n'])
            .to_string();
        let before_context = std::mem::take(&mut self.pending_before);
        self.matches.push(GrepMatch {
            path: self.path.to_path_buf(),
            line_number: mat.line_number().unwrap_or(0),
            line,
            before_context,
            after_context: Vec::new(),
        });
        self.last_match_idx = Some(self.matches.len() - 1);
        self.remaining_total -= 1;
        Ok(self.remaining_total > 0)
    }

    fn context(
        &mut self,
        _searcher: &Searcher,
        ctx: &SinkContext<'_>,
    ) -> std::result::Result<bool, Self::Error> {
        let text = String::from_utf8_lossy(ctx.bytes())
            .trim_end_matches(['\r', '\n'])
            .to_string();
        let entry = GrepContextLine {
            line_number: ctx.line_number(),
            text,
        };
        match ctx.kind() {
            SinkContextKind::Before => {
                if self.max_context > 0 {
                    if self.pending_before.len() >= self.max_context {
                        self.pending_before.remove(0);
                    }
                    self.pending_before.push(entry);
                }
            }
            SinkContextKind::After => {
                if let Some(idx) = self.last_match_idx
                    && self.matches[idx].after_context.len() < self.max_context
                {
                    self.matches[idx].after_context.push(entry);
                }
            }
            SinkContextKind::Other => {}
        }
        Ok(true)
    }

    fn context_break(&mut self, _searcher: &Searcher) -> std::result::Result<bool, Self::Error> {
        self.pending_before.clear();
        self.last_match_idx = None;
        Ok(true)
    }
}

/// Stream-search `paths` for literal or regex `pattern` using `grep-searcher` and `grep-regex`.
///
/// Enforces sensitive-path exclusion, binary NUL-byte skip (`BinaryDetection::quit`),
/// optional `-C` context lines, and per-file / total match caps.
#[optimize(speed)]
pub fn grep_search_paths(
    pattern: &str,
    paths: &[PathBuf],
    options: &GrepSearchOptions,
) -> Result<Vec<GrepMatch>> {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return Err(LocalError::EmptyQuery);
    }

    let mut matcher_builder = RegexMatcherBuilder::new();
    matcher_builder
        .case_insensitive(options.case_insensitive)
        .case_smart(!options.case_insensitive && options.smart_case);

    let matcher = if options.literal {
        matcher_builder.fixed_strings(true).build(trimmed)
    } else {
        matcher_builder.build(trimmed)
    }
    .map_err(|e| LocalError::IndexError(format!("invalid search pattern: {e}")))?;

    let mut searcher_builder = SearcherBuilder::new();
    searcher_builder
        .binary_detection(BinaryDetection::quit(b'\x00'))
        .line_number(true)
        .before_context(options.context_lines)
        .after_context(options.context_lines)
        .max_matches(options.max_matches_per_file.map(|n| n as u64));
    let mut searcher = searcher_builder.build();

    let total_cap = options.max_total_matches.unwrap_or(usize::MAX);
    let mut matches = Vec::new();

    for path in paths {
        if matches.len() >= total_cap {
            break;
        }
        if is_sensitive_path(path) || is_skipped_binary_extension(path, true) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            continue;
        }

        let remaining_total = total_cap.saturating_sub(matches.len());
        let mut sink = CollectingSink {
            path,
            remaining_total,
            matches: &mut matches,
            pending_before: Vec::new(),
            last_match_idx: None,
            max_context: options.context_lines,
        };
        // Non-fatal per-file I/O errors are skipped so one unreadable file does not abort the scan.
        let _ = searcher.search_path(&matcher, path, &mut sink);
    }

    Ok(matches)
}

/// Returns `true` when `path` has a known binary extension that should be skipped before `File::open`.
#[must_use]
pub fn is_skipped_binary_extension(path: &Path, skip_heavy_containers: bool) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SKIP_BINARY_EXTS.contains(&lower.as_str())
        || (skip_heavy_containers && SKIP_HEAVY_CONTAINER_EXTS.contains(&lower.as_str()))
}

/// Computes the deterministic persistent index directory for `roots`.
#[must_use]
pub fn persistent_index_dir(roots: &[PathBuf]) -> PathBuf {
    let mut normalized: Vec<String> = roots
        .iter()
        .map(|r| {
            r.canonicalize()
                .unwrap_or_else(|_| r.clone())
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    normalized.sort();
    normalized.dedup();

    let mut hasher = Sha256::new();
    hasher.update(INDEX_SCHEMA_VERSION.as_bytes());
    for root in &normalized {
        hasher.update(b"\0");
        hasher.update(root.as_bytes());
    }
    let digest = hasher.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();

    cache_base_dir()
        .join("beast-search")
        .join("local-index")
        .join(format!("{INDEX_SCHEMA_VERSION}-{hex}"))
}

fn cache_base_dir() -> PathBuf {
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local);
        }
    } else if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(xdg);
    } else if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache");
    }
    std::env::temp_dir()
}

/// Thread-safe Tantivy BM25 index wrapper for local files.
#[derive(Clone)]
pub struct LocalContentIndex {
    index: Arc<Index>,
    index_dir: Option<PathBuf>,
    path_field: Field,
    file_name_field: Field,
    body_field: Field,
    modified_field: Field,
}

impl LocalContentIndex {
    /// Create an ephemeral in-RAM Tantivy index.
    pub fn in_ram() -> Result<Self> {
        let (schema, path_field, file_name_field, body_field, modified_field) = build_schema();
        let index = Index::create_in_ram(schema);
        Ok(Self {
            index: Arc::new(index),
            index_dir: None,
            path_field,
            file_name_field,
            body_field,
            modified_field,
        })
    }

    /// Open an existing Tantivy index in `dir`, or create a new one if missing.
    pub fn open_or_create(dir: &Path) -> Result<Self> {
        let (schema, path_field, file_name_field, body_field, modified_field) = build_schema();
        std::fs::create_dir_all(dir)?;
        let index = if dir.join("meta.json").exists() {
            Index::open_in_dir(dir)
        } else {
            Index::create_in_dir(dir, schema)
        }
        .map_err(|e| LocalError::IndexError(e.to_string()))?;

        Ok(Self {
            index: Arc::new(index),
            index_dir: Some(dir.to_path_buf()),
            path_field,
            file_name_field,
            body_field,
            modified_field,
        })
    }

    /// Index `files` on a blocking worker thread via `tokio::task::spawn_blocking`.
    pub async fn index_files(
        &self,
        files: Vec<PathBuf>,
        max_file_bytes: usize,
    ) -> Result<IndexStats> {
        self.index_files_incremental(files, max_file_bytes, false)
            .await
    }

    /// Incrementally index `files` on blocking worker threads, comparing `(path, mtime, size)`
    /// against the persisted sidecar manifest so unchanged warm trees avoid opening any files
    /// or committing an `IndexWriter`.
    pub async fn index_files_incremental(
        &self,
        files: Vec<PathBuf>,
        max_file_bytes: usize,
        skip_heavy_containers: bool,
    ) -> Result<IndexStats> {
        let index = Arc::clone(&self.index);
        let index_dir = self.index_dir.clone();
        let path_field = self.path_field;
        let file_name_field = self.file_name_field;
        let body_field = self.body_field;
        let modified_field = self.modified_field;

        tokio::task::spawn_blocking(move || {
            let mut manifest = index_dir.as_deref().map(load_manifest).unwrap_or_default();

            let mut stats = IndexStats::default();
            let mut seen_paths: HashSet<String> = HashSet::with_capacity(files.len());
            let mut to_index: Vec<(PathBuf, String, u64, u64)> = Vec::new();

            for path in files {
                if is_sensitive_path(&path)
                    || is_skipped_binary_extension(&path, skip_heavy_containers)
                {
                    stats.skipped_files += 1;
                    continue;
                }

                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    stats.skipped_files += 1;
                    continue;
                };
                if meta.file_type().is_symlink()
                    || !meta.is_file()
                    || meta.len() > max_file_bytes as u64
                {
                    stats.skipped_files += 1;
                    continue;
                }

                let path_str = path.to_string_lossy().into_owned();
                let modified_unix = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let size_bytes = meta.len();

                seen_paths.insert(path_str.clone());
                if manifest.get(&path_str) == Some(&(modified_unix, size_bytes)) {
                    stats.skipped_files += 1;
                    continue;
                }
                to_index.push((path, path_str, modified_unix, size_bytes));
            }

            let deleted_paths: Vec<String> = if index_dir.is_some() {
                manifest
                    .keys()
                    .filter(|p| !seen_paths.contains(*p))
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            };

            if to_index.is_empty() && deleted_paths.is_empty() {
                return Ok(stats);
            }

            let extracted = read_and_extract_parallel(&to_index, max_file_bytes);

            let mut writer: IndexWriter = index
                .writer(50_000_000)
                .map_err(|e| LocalError::IndexError(e.to_string()))?;

            for old_path in &deleted_paths {
                writer.delete_term(Term::from_field_text(path_field, old_path));
                manifest.remove(old_path);
            }

            for item in extracted {
                match item {
                    Some((path_str, file_name, body, modified_unix, size_bytes)) => {
                        if manifest.contains_key(&path_str) {
                            writer.delete_term(Term::from_field_text(path_field, &path_str));
                        }
                        writer
                            .add_document(doc!(
                                path_field => path_str.clone(),
                                file_name_field => file_name,
                                body_field => body,
                                modified_field => modified_unix,
                            ))
                            .map_err(|e| LocalError::IndexError(e.to_string()))?;
                        manifest.insert(path_str, (modified_unix, size_bytes));
                        stats.indexed_files += 1;
                    }
                    None => {
                        stats.skipped_files += 1;
                    }
                }
            }

            writer
                .commit()
                .map_err(|e| LocalError::IndexError(e.to_string()))?;

            if let Some(dir) = index_dir.as_deref() {
                save_manifest(dir, &manifest);
            }

            Ok(stats)
        })
        .await
        .map_err(|e| LocalError::IndexError(format!("blocking index task failed: {e}")))?
    }

    /// Execute a BM25 content query on a blocking worker thread via `tokio::task::spawn_blocking`.
    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<ContentHit>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(LocalError::EmptyQuery);
        }
        if limit == 0 {
            return Ok(Vec::new());
        }
        let capped_query = cap_query_chars(trimmed, MAX_QUERY_CHARS);

        let index = Arc::clone(&self.index);
        let path_field = self.path_field;
        let file_name_field = self.file_name_field;
        let body_field = self.body_field;
        let modified_field = self.modified_field;

        tokio::task::spawn_blocking(move || {
            let reader = index
                .reader()
                .map_err(|e| LocalError::IndexError(e.to_string()))?;
            let searcher = reader.searcher();
            let query_parser = QueryParser::for_index(&index, vec![file_name_field, body_field]);
            let (parsed_query, _) = query_parser.parse_query_lenient(&capped_query);

            let top_docs = searcher
                .search(&parsed_query, &TopDocs::with_limit(limit).order_by_score())
                .map_err(|e| LocalError::IndexError(e.to_string()))?;

            let mut hits = Vec::with_capacity(top_docs.len());
            for (score, doc_addr) in top_docs {
                let doc: TantivyDocument = searcher
                    .doc(doc_addr)
                    .map_err(|e| LocalError::IndexError(e.to_string()))?;

                let Some(path_str) = doc.get_first(path_field).and_then(|v| v.as_str()) else {
                    continue;
                };
                let path = PathBuf::from(path_str);
                if is_sensitive_path(&path) {
                    continue;
                }

                let snippet = read_snippet_from_disk(&path, &capped_query);
                let modified_unix = doc.get_first(modified_field).and_then(|v| v.as_u64());

                hits.push(ContentHit {
                    path,
                    score,
                    snippet,
                    modified_unix,
                });
            }

            Ok(hits)
        })
        .await
        .map_err(|e| LocalError::IndexError(format!("blocking search task failed: {e}")))?
    }
}

type ExtractedDoc = (String, String, String, u64, u64);

fn read_and_extract_parallel(
    candidates: &[(PathBuf, String, u64, u64)],
    max_file_bytes: usize,
) -> Vec<Option<ExtractedDoc>> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
        .min(candidates.len());

    if workers <= 1 || candidates.len() < 16 {
        return candidates
            .iter()
            .map(|(path, path_str, modified_unix, size_bytes)| {
                read_and_extract_one(path, path_str, *modified_unix, *size_bytes, max_file_bytes)
            })
            .collect();
    }

    let chunk_size = candidates.len().div_ceil(workers);
    let mut results: Vec<Option<ExtractedDoc>> = Vec::with_capacity(candidates.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for chunk in candidates.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .map(|(path, path_str, modified_unix, size_bytes)| {
                        read_and_extract_one(
                            path,
                            path_str,
                            *modified_unix,
                            *size_bytes,
                            max_file_bytes,
                        )
                    })
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            if let Ok(part) = handle.join() {
                results.extend(part);
            }
        }
    });
    results
}

fn read_and_extract_one(
    path: &Path,
    path_str: &str,
    modified_unix: u64,
    size_bytes: u64,
    max_file_bytes: usize,
) -> Option<ExtractedDoc> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    let limit_plus_one = (max_file_bytes as u64).saturating_add(1);
    file.take(limit_plus_one).read_to_end(&mut bytes).ok()?;
    if bytes.len() > max_file_bytes {
        return None;
    }
    let body = extract_indexable_text(path, &bytes)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Some((
        path_str.to_string(),
        file_name,
        body,
        modified_unix,
        size_bytes,
    ))
}

fn read_snippet_from_disk(path: &Path, query: &str) -> String {
    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_SNIPPET_READ_BYTES)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return String::new();
    }
    let Some(body) = extract_indexable_text(path, &bytes) else {
        return String::new();
    };
    extract_snippet(&body, query)
}

fn load_manifest(dir: &Path) -> HashMap<String, (u64, u64)> {
    let path = dir.join(MANIFEST_FILENAME);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_manifest(dir: &Path, manifest: &HashMap<String, (u64, u64)>) {
    let path = dir.join(MANIFEST_FILENAME);
    if let Ok(json) = serde_json::to_string(manifest) {
        let _ = std::fs::write(path, json);
    }
}

fn build_schema() -> (Schema, Field, Field, Field, Field) {
    let mut builder = Schema::builder();
    let path_field = builder.add_text_field("path", STRING | STORED);
    let file_name_field = builder.add_text_field("file_name", TEXT | STORED);
    // Index body for BM25 without storing full raw file bytes inside Tantivy's doc store.
    let body_field = builder.add_text_field("body", TEXT);
    let modified_field = builder.add_u64_field("modified_unix", STORED);
    (
        builder.build(),
        path_field,
        file_name_field,
        body_field,
        modified_field,
    )
}

fn cap_query_chars(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((cutoff, _)) => s[..cutoff].to_string(),
        None => s.to_string(),
    }
}

#[optimize(speed)]
fn extract_snippet(body: &str, query: &str) -> String {
    let terms: Vec<&str> = query.split_whitespace().filter(|t| !t.is_empty()).collect();

    if !terms.is_empty()
        && let Ok(matcher) = RegexMatcherBuilder::new()
            .case_insensitive(true)
            .build_literals(&terms)
    {
        let mut searcher = SearcherBuilder::new()
            .binary_detection(BinaryDetection::quit(b'\x00'))
            .line_number(true)
            .max_matches(Some(1))
            .build();
        let mut found: Option<String> = None;
        let _ = searcher.search_slice(
            &matcher,
            body.as_bytes(),
            UTF8(|_, line| {
                found = Some(line.trim().to_string());
                Ok(false)
            }),
        );
        if let Some(matched) = found {
            return truncate_owned_chars(matched, 200);
        }
    }

    truncate_chars(body.trim(), 200)
}

fn truncate_owned_chars(s: String, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s;
    }
    let mut out: String = s.into_chars().take(max_chars).collect();
    out.push_str("...");
    out
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if let Some((cutoff, _)) = s.char_indices().nth(max_chars) {
        let mut out = String::with_capacity(cutoff + 3);
        out.push_str(&s[..cutoff]);
        out.push_str("...");
        out
    } else {
        s.to_string()
    }
}

/// Extract indexable UTF-8 text from plain text files or supported binary
/// documents (`.pdf`, `.docx`, `.pptx`, `.xlsx`, `.odt`, `.ods`, `.epub`, `.zip`).
///
/// NOTE: `bs-local` does not currently depend on `bs-extract` in `Cargo.toml`,
/// so this module provides a zero-dependency local fallback mirroring
/// `bs_extract::docs_bin` until the crate dependency is added.
fn extract_indexable_text(path: &Path, bytes: &[u8]) -> Option<String> {
    if bin_doc::is_supported_binary_doc(path, bytes) {
        let extracted = bin_doc::extract(path, bytes)?;
        let trimmed = extracted.trim();
        return if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
    }

    if bytes.contains(&0) {
        return None;
    }

    Some(String::from_utf8_lossy(bytes).into_owned())
}

mod bin_doc {
    use std::path::Path;

    const MAX_ZIP_ENTRIES: usize = 2_048;
    const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
    const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;

    pub(super) fn is_supported_binary_doc(path: &Path, bytes: &[u8]) -> bool {
        if is_pdf_magic(bytes) {
            return true;
        }
        if is_zip_magic(bytes) {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            return matches!(
                ext.as_deref(),
                Some("docx" | "pptx" | "xlsx" | "odt" | "ods" | "epub" | "zip")
            );
        }
        false
    }

    pub(super) fn extract(path: &Path, bytes: &[u8]) -> Option<String> {
        if is_pdf_magic(bytes) {
            return extract_pdf(bytes);
        }
        if !is_zip_magic(bytes) {
            return None;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        match ext.as_deref() {
            Some("docx") => extract_single_xml(bytes, "word/document.xml"),
            Some("odt" | "ods") => extract_single_xml(bytes, "content.xml"),
            Some("pptx") => extract_multi_xml(bytes, "ppt/slides/slide", ".xml"),
            Some("xlsx") => extract_xlsx(bytes),
            Some("epub") => extract_epub(bytes),
            Some("zip") => extract_zip_text(bytes),
            _ => None,
        }
    }

    fn is_pdf_magic(bytes: &[u8]) -> bool {
        let head = &bytes[..bytes.len().min(1024)];
        head.windows(5).any(|w| w == b"%PDF-")
    }

    fn is_zip_magic(bytes: &[u8]) -> bool {
        bytes.starts_with(b"PK\x03\x04")
            || bytes.starts_with(b"PK\x05\x06")
            || bytes.starts_with(b"PK\x07\x08")
    }

    fn extract_pdf(bytes: &[u8]) -> Option<String> {
        let mut out = String::new();
        let mut total = 0usize;
        let mut pos = 0usize;

        while let Some(rel) = find_subslice(&bytes[pos..], b"stream") {
            let kw = pos + rel;
            let dict = &bytes[kw.saturating_sub(512)..kw];
            let prev_ok = kw == 0 || is_pdf_delim_or_ws(bytes[kw - 1]);
            let after = kw + 6;
            let start =
                if after + 1 < bytes.len() && bytes[after] == b'\r' && bytes[after + 1] == b'\n' {
                    after + 2
                } else if after < bytes.len() && matches!(bytes[after], b'\n' | b'\r') {
                    after + 1
                } else {
                    pos = after;
                    continue;
                };
            if !prev_ok {
                pos = after;
                continue;
            }
            let Some(end_rel) = find_subslice(&bytes[start..], b"endstream") else {
                break;
            };
            let mut end = start + end_rel;
            while end > start && matches!(bytes[end - 1], b'\n' | b'\r') {
                end -= 1;
            }
            pos = start + end_rel + 9;
            if contains_subslice(dict, b"/DCTDecode")
                || contains_subslice(dict, b"/JPXDecode")
                || contains_subslice(dict, b"/CCITTFaxDecode")
                || contains_subslice(dict, b"/Subtype /Image")
                || contains_subslice(dict, b"/Subtype/Image")
            {
                continue;
            }
            let rem = MAX_TOTAL_BYTES.saturating_sub(total);
            if rem == 0 {
                break;
            }
            let cap = MAX_ENTRY_BYTES.min(rem);
            let raw = &bytes[start..end];
            let decoded = if contains_subslice(dict, b"/FlateDecode") {
                match zlib_decompress(raw, cap).or_else(|_| deflate_decompress(raw, cap)) {
                    Ok(v) => v,
                    Err(_) => continue,
                }
            } else {
                raw[..raw.len().min(cap)].to_vec()
            };
            total = total.saturating_add(decoded.len());
            let chunk = extract_pdf_text_ops(&decoded);
            if !chunk.trim().is_empty() {
                out.push_str(&chunk);
                out.push('\n');
            }
        }
        if out.trim().is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn extract_pdf_text_ops(stream: &[u8]) -> String {
        let mut out = String::new();
        let mut in_bt = false;
        let mut i = 0usize;
        let mut pending = Vec::new();
        let mut in_arr = false;
        while i < stream.len() {
            let b = stream[i];
            if b.is_ascii_whitespace() {
                i += 1;
                continue;
            }
            if b == b'(' {
                let (s, next) = read_pdf_lit(stream, i + 1);
                pending.push(s);
                i = next;
                continue;
            }
            if b == b'[' {
                in_arr = true;
                pending.clear();
                i += 1;
                continue;
            }
            if b == b']' {
                in_arr = false;
                i += 1;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'\'' || b == b'"' {
                let start = i;
                i += 1;
                while i < stream.len()
                    && !stream[i].is_ascii_whitespace()
                    && !is_pdf_delim_or_ws(stream[i])
                {
                    i += 1;
                }
                match &stream[start..i] {
                    b"BT" => {
                        in_bt = true;
                        pending.clear();
                    }
                    b"ET" => {
                        if in_bt && !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        in_bt = false;
                        pending.clear();
                    }
                    b"Tj" | b"'" | b"\"" if in_bt => {
                        if let Some(last) = pending.pop() {
                            out.push_str(&last);
                            out.push(' ');
                        }
                        pending.clear();
                    }
                    b"TJ" if in_bt => {
                        for s in pending.drain(..) {
                            out.push_str(&s);
                        }
                        out.push(' ');
                    }
                    _ => {
                        if !in_arr {
                            pending.clear();
                        }
                    }
                }
                continue;
            }
            i += 1;
        }
        out
    }

    fn read_pdf_lit(stream: &[u8], start: usize) -> (String, usize) {
        let mut out = String::new();
        let mut depth = 1usize;
        let mut i = start;
        while i < stream.len() && depth > 0 {
            let b = stream[i];
            if b == b'\\' && i + 1 < stream.len() {
                i += 1;
                match stream[i] {
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'(' => out.push('('),
                    b')' => out.push(')'),
                    b'\\' => out.push('\\'),
                    other => out.push(other as char),
                }
            } else if b == b'(' {
                depth += 1;
                out.push('(');
            } else if b == b')' {
                depth -= 1;
                if depth > 0 {
                    out.push(')');
                }
            } else if b >= 0x20 || matches!(b, b'\t' | b'\n' | b'\r') {
                out.push(b as char);
            }
            i += 1;
        }
        (out, i)
    }

    fn is_pdf_delim_or_ws(b: u8) -> bool {
        b.is_ascii_whitespace()
            || matches!(
                b,
                b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
            )
    }

    fn extract_single_xml(bytes: &[u8], target: &str) -> Option<String> {
        let entries = parse_zip_directory(bytes, MAX_ZIP_ENTRIES).ok()?;
        let entry = entries.iter().find(|e| e.name == target)?;
        let xml = read_zip_entry(bytes, entry, MAX_ENTRY_BYTES).ok()?;
        Some(strip_xml(&xml))
    }

    fn extract_multi_xml(bytes: &[u8], prefix: &str, suffix: &str) -> Option<String> {
        let entries = parse_zip_directory(bytes, MAX_ZIP_ENTRIES).ok()?;
        let mut matched: Vec<&ZipEntry> = entries
            .iter()
            .filter(|e| e.name.starts_with(prefix) && e.name.ends_with(suffix))
            .collect();
        matched.sort_by(|a, b| a.name.cmp(&b.name));
        let mut out = String::new();
        let mut total = 0usize;
        for entry in matched {
            let cap = MAX_ENTRY_BYTES.min(MAX_TOTAL_BYTES.saturating_sub(total));
            if cap == 0 {
                break;
            }
            if let Ok(xml) = read_zip_entry(bytes, entry, cap) {
                total = total.saturating_add(xml.len());
                out.push_str(&strip_xml(&xml));
                out.push('\n');
            }
        }
        Some(out)
    }

    fn extract_xlsx(bytes: &[u8]) -> Option<String> {
        let mut out = String::new();
        if let Some(ss) = extract_single_xml(bytes, "xl/sharedStrings.xml") {
            out.push_str(&ss);
            out.push('\n');
        }
        if let Some(sheets) = extract_multi_xml(bytes, "xl/worksheets/sheet", ".xml") {
            out.push_str(&sheets);
        }
        Some(out)
    }

    fn extract_epub(bytes: &[u8]) -> Option<String> {
        let entries = parse_zip_directory(bytes, MAX_ZIP_ENTRIES).ok()?;
        let mut chapters: Vec<&ZipEntry> = entries
            .iter()
            .filter(|e| {
                let lower = e.name.to_ascii_lowercase();
                lower.ends_with(".xhtml") || lower.ends_with(".html") || lower.ends_with(".htm")
            })
            .collect();
        chapters.sort_by(|a, b| a.name.cmp(&b.name));
        let mut out = String::new();
        let mut total = 0usize;
        for entry in chapters {
            let cap = MAX_ENTRY_BYTES.min(MAX_TOTAL_BYTES.saturating_sub(total));
            if cap == 0 {
                break;
            }
            if let Ok(html) = read_zip_entry(bytes, entry, cap) {
                total = total.saturating_add(html.len());
                out.push_str(&strip_xml(&html));
                out.push('\n');
            }
        }
        Some(out)
    }

    fn extract_zip_text(bytes: &[u8]) -> Option<String> {
        let entries = parse_zip_directory(bytes, MAX_ZIP_ENTRIES).ok()?;
        let mut out = String::new();
        let mut total = 0usize;
        for entry in &entries {
            if entry.name.ends_with('/') {
                continue;
            }
            let cap = MAX_ENTRY_BYTES.min(MAX_TOTAL_BYTES.saturating_sub(total));
            if cap == 0 {
                break;
            }
            let Ok(data) = read_zip_entry(bytes, entry, cap) else {
                continue;
            };
            total = total.saturating_add(data.len());
            if data.contains(&0) {
                continue;
            }
            out.push_str(&String::from_utf8_lossy(&data));
            out.push('\n');
        }
        Some(out)
    }

    struct ZipEntry {
        name: String,
        method: u16,
        comp_size: u64,
        lh_offset: u64,
        encrypted: bool,
    }

    fn parse_zip_directory(
        bytes: &[u8],
        max_entries: usize,
    ) -> std::result::Result<Vec<ZipEntry>, ()> {
        if bytes.len() < 22 {
            return Err(());
        }
        let search_start = bytes.len().saturating_sub(22 + 65_535);
        let eocd = (search_start..=bytes.len() - 22)
            .rev()
            .find(|&i| &bytes[i..i + 4] == b"PK\x05\x06")
            .ok_or(())?;
        let count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
        if count > max_entries {
            return Err(());
        }
        let mut pos = read_u32(bytes, eocd + 16)? as usize;
        let mut entries = Vec::with_capacity(count.min(128));
        for _ in 0..count {
            if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
                return Err(());
            }
            let flags = read_u16(bytes, pos + 8)?;
            let method = read_u16(bytes, pos + 10)?;
            let comp_size = read_u32(bytes, pos + 20)? as u64;
            let name_len = read_u16(bytes, pos + 28)? as usize;
            let extra_len = read_u16(bytes, pos + 30)? as usize;
            let comment_len = read_u16(bytes, pos + 32)? as usize;
            let lh_offset = read_u32(bytes, pos + 42)? as u64;
            let name_end = pos + 46 + name_len;
            if name_end > bytes.len() {
                return Err(());
            }
            let name = String::from_utf8_lossy(&bytes[pos + 46..name_end]).into_owned();
            let next = name_end
                .checked_add(extra_len)
                .and_then(|v| v.checked_add(comment_len))
                .ok_or(())?;
            if next > bytes.len() {
                return Err(());
            }
            if !name.contains("..") && !name.starts_with('/') && !name.starts_with('\\') {
                entries.push(ZipEntry {
                    name,
                    method,
                    comp_size,
                    lh_offset,
                    encrypted: (flags & 1) != 0,
                });
            }
            pos = next;
        }
        Ok(entries)
    }

    fn read_zip_entry(
        bytes: &[u8],
        entry: &ZipEntry,
        max_out: usize,
    ) -> std::result::Result<Vec<u8>, ()> {
        if entry.encrypted {
            return Err(());
        }
        let lh = usize::try_from(entry.lh_offset).map_err(|_| ())?;
        if lh + 30 > bytes.len() || &bytes[lh..lh + 4] != b"PK\x03\x04" {
            return Err(());
        }
        let name_len = read_u16(bytes, lh + 26)? as usize;
        let extra_len = read_u16(bytes, lh + 28)? as usize;
        let start = lh
            .checked_add(30)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .ok_or(())?;
        let comp_len = usize::try_from(entry.comp_size).map_err(|_| ())?;
        let end = start.checked_add(comp_len).ok_or(())?;
        if end > bytes.len() {
            return Err(());
        }
        let payload = &bytes[start..end];
        match entry.method {
            0 if payload.len() <= max_out => Ok(payload.to_vec()),
            8 => deflate_decompress(payload, max_out),
            _ => Err(()),
        }
    }

    fn read_u16(bytes: &[u8], off: usize) -> std::result::Result<u16, ()> {
        let s = bytes.get(off..off + 2).ok_or(())?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn read_u32(bytes: &[u8], off: usize) -> std::result::Result<u32, ()> {
        let s = bytes.get(off..off + 4).ok_or(())?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn strip_xml(xml: &[u8]) -> String {
        let input = String::from_utf8_lossy(xml);
        let bytes = input.as_bytes();
        let mut out = String::with_capacity(input.len() / 2);
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                let Some(gt_rel) = find_subslice(&bytes[i + 1..], b">") else {
                    break;
                };
                if !out.is_empty() && !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
                i += 1 + gt_rel + 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && bytes[i] != b'<' {
                i += 1;
            }
            out.push_str(
                &input[start..i]
                    .replace("&amp;", "&")
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&quot;", "\"")
                    .replace("&apos;", "'"),
            );
        }
        out
    }

    fn zlib_decompress(input: &[u8], max_out: usize) -> std::result::Result<Vec<u8>, ()> {
        if input.len() < 6 || (input[0] & 0x0F) != 8 {
            return Err(());
        }
        let header = if (input[1] & 0x20) != 0 { 6 } else { 2 };
        deflate_decompress(input.get(header..).ok_or(())?, max_out)
    }

    fn deflate_decompress(input: &[u8], max_out: usize) -> std::result::Result<Vec<u8>, ()> {
        let mut r = Bits {
            data: input,
            pos: 0,
            buf: 0,
            cnt: 0,
        };
        let mut out = Vec::new();
        loop {
            let bfinal = r.read(1)?;
            let btype = r.read(2)?;
            match btype {
                0 => {
                    r.align();
                    let h = r.bytes(4)?;
                    let len = u16::from_le_bytes([h[0], h[1]]) as usize;
                    let nlen = u16::from_le_bytes([h[2], h[3]]);
                    if (len as u16) != !nlen || out.len().saturating_add(len) > max_out {
                        return Err(());
                    }
                    out.extend_from_slice(&r.bytes(len)?);
                }
                1 | 2 => {
                    let (lt, dt) = if btype == 1 {
                        let mut ll = [0u8; 288];
                        ll[..=143].fill(8);
                        ll[144..=255].fill(9);
                        ll[256..=279].fill(7);
                        ll[280..=287].fill(8);
                        (Huff::new(&ll)?, Huff::new(&[5u8; 32])?)
                    } else {
                        dyn_tables(&mut r)?
                    };
                    loop {
                        let sym = lt.dec(&mut r)?;
                        if sym < 256 {
                            if out.len() >= max_out {
                                return Err(());
                            }
                            out.push(sym as u8);
                        } else if sym == 256 {
                            break;
                        } else {
                            let li = (sym - 257) as usize;
                            let cl = *LB.get(li).ok_or(())? as usize
                                + r.read(u32::from(LE[li]))? as usize;
                            let ds = dt.dec(&mut r)? as usize;
                            let dist = *DB.get(ds).ok_or(())? as usize
                                + r.read(u32::from(DE[ds]))? as usize;
                            if dist == 0
                                || dist > out.len()
                                || out.len().saturating_add(cl) > max_out
                            {
                                return Err(());
                            }
                            for _ in 0..cl {
                                let b = out[out.len() - dist];
                                out.push(b);
                            }
                        }
                    }
                }
                _ => return Err(()),
            }
            if bfinal == 1 {
                break;
            }
        }
        Ok(out)
    }

    struct Bits<'a> {
        data: &'a [u8],
        pos: usize,
        buf: u64,
        cnt: u32,
    }
    impl Bits<'_> {
        fn read(&mut self, n: u32) -> std::result::Result<u32, ()> {
            while self.cnt < n && self.pos < self.data.len() {
                self.buf |= u64::from(self.data[self.pos]) << self.cnt;
                self.pos += 1;
                self.cnt += 8;
            }
            if self.cnt < n {
                return Err(());
            }
            let v = (self.buf & ((1u64 << n) - 1)) as u32;
            self.buf >>= n;
            self.cnt -= n;
            Ok(v)
        }
        fn align(&mut self) {
            let d = self.cnt % 8;
            self.buf >>= d;
            self.cnt -= d;
        }
        fn bytes(&mut self, n: usize) -> std::result::Result<Vec<u8>, ()> {
            let mut out = Vec::with_capacity(n.min(65_536));
            let mut rem = n;
            while rem > 0 && self.cnt >= 8 {
                out.push((self.buf & 0xFF) as u8);
                self.buf >>= 8;
                self.cnt -= 8;
                rem -= 1;
            }
            if self.pos + rem > self.data.len() {
                return Err(());
            }
            out.extend_from_slice(&self.data[self.pos..self.pos + rem]);
            self.pos += rem;
            Ok(out)
        }
    }

    struct Huff {
        counts: [u16; 16],
        syms: Vec<u16>,
    }
    impl Huff {
        fn new(lens: &[u8]) -> std::result::Result<Self, ()> {
            let mut counts = [0u16; 16];
            for &l in lens {
                if l > 15 {
                    return Err(());
                }
                if l > 0 {
                    counts[l as usize] += 1;
                }
            }
            let mut offs = [0usize; 16];
            let mut total = 0usize;
            for b in 1..=15 {
                offs[b] = total;
                total += counts[b] as usize;
            }
            let mut syms = vec![0u16; total];
            for (s, &l) in lens.iter().enumerate() {
                if l > 0 {
                    syms[offs[l as usize]] = s as u16;
                    offs[l as usize] += 1;
                }
            }
            Ok(Self { counts, syms })
        }
        fn dec(&self, r: &mut Bits<'_>) -> std::result::Result<u16, ()> {
            let (mut code, mut first, mut idx) = (0i32, 0i32, 0usize);
            for l in 1..=15 {
                code |= r.read(1)? as i32;
                let c = self.counts[l] as i32;
                if code - c < first {
                    return Ok(self.syms[idx + (code - first) as usize]);
                }
                idx += c as usize;
                first = (first + c) << 1;
                code <<= 1;
            }
            Err(())
        }
    }

    fn dyn_tables(r: &mut Bits<'_>) -> std::result::Result<(Huff, Huff), ()> {
        const ORDER: [usize; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        let hlit = r.read(5)? as usize + 257;
        let hdist = r.read(5)? as usize + 1;
        let hclen = r.read(4)? as usize + 4;
        if hlit > 286 || hdist > 30 {
            return Err(());
        }
        let mut cl = [0u8; 19];
        for &idx in &ORDER[..hclen] {
            cl[idx] = r.read(3)? as u8;
        }
        let ct = Huff::new(&cl)?;
        let total = hlit + hdist;
        let mut lens = Vec::with_capacity(total);
        while lens.len() < total {
            match ct.dec(r)? {
                s @ 0..=15 => lens.push(s as u8),
                16 => {
                    let prev = *lens.last().ok_or(())?;
                    let rep = r.read(2)? as usize + 3;
                    if lens.len() + rep > total {
                        return Err(());
                    }
                    lens.resize(lens.len() + rep, prev);
                }
                17 => {
                    let rep = r.read(3)? as usize + 3;
                    if lens.len() + rep > total {
                        return Err(());
                    }
                    lens.resize(lens.len() + rep, 0);
                }
                18 => {
                    let rep = r.read(7)? as usize + 11;
                    if lens.len() + rep > total {
                        return Err(());
                    }
                    lens.resize(lens.len() + rep, 0);
                }
                _ => return Err(()),
            }
        }
        Ok((Huff::new(&lens[..hlit])?, Huff::new(&lens[hlit..])?))
    }

    const LB: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LE: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DB: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DE: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        if needle.is_empty() {
            return Some(0);
        }
        haystack.windows(needle.len()).position(|w| w == needle)
    }

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        find_subslice(haystack, needle).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn tantivy_bm25_indexes_and_searches_via_spawn_blocking() {
        let dir = tempdir().unwrap();
        let file_a = dir.path().join("alpha.rs");
        let file_b = dir.path().join("beta.rs");
        let env_file = dir.path().join(".env");
        let bin_file = dir.path().join("blob.bin");

        std::fs::write(
            &file_a,
            "pub fn search_tantivy_bm25() { /* rust migration */ }",
        )
        .unwrap();
        std::fs::write(&file_b, "pub fn unrelated_helper() {}").unwrap();
        std::fs::write(&env_file, "API_KEY=rust_migration_secret").unwrap();
        std::fs::write(&bin_file, [0u8, 159, 146, 150]).unwrap();

        let index = LocalContentIndex::in_ram().unwrap();
        let stats = index
            .index_files(
                vec![file_a.clone(), file_b, env_file, bin_file],
                DEFAULT_MAX_INDEX_FILE_BYTES,
            )
            .await
            .unwrap();

        assert_eq!(stats.indexed_files, 2);
        assert_eq!(stats.skipped_files, 2);

        let hits = index.search("tantivy migration", 10).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, file_a);
        assert!(hits[0].score > 0.0);
        assert!(hits[0].snippet.contains("search_tantivy_bm25"));
    }

    #[tokio::test]
    async fn handles_unicode_and_oversized_queries_without_panic() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "Café résumé recherche").unwrap();

        let index = LocalContentIndex::in_ram().unwrap();
        let stats = index
            .index_files(vec![file], DEFAULT_MAX_INDEX_FILE_BYTES)
            .await
            .unwrap();
        assert_eq!(stats.indexed_files, 1);

        let hits = index.search("CAFÉ", 5).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert!(hits[0].snippet.contains("Café"));

        let huge_query = "🚀 ".repeat(1_500);
        let res = index.search(&huge_query, 5).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn indexes_and_searches_binary_docx_and_pdf() {
        let dir = tempdir().unwrap();
        let docx_path = dir.path().join("architecture.docx");
        let pdf_path = dir.path().join("paper.pdf");

        let xml = b"<w:document><w:body><w:p><w:t>Quantum Lattice Indexing</w:t></w:p></w:body></w:document>";
        let name = b"word/document.xml";
        let size = xml.len() as u32;
        let mut zip = Vec::new();
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&size.to_le_bytes());
        zip.extend_from_slice(&size.to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name);
        zip.extend_from_slice(xml);
        let cd_offset = zip.len() as u32;
        let mut cd = Vec::new();
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(name);
        let cd_size = cd.len() as u32;
        zip.extend_from_slice(&cd);
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&cd_size.to_le_bytes());
        zip.extend_from_slice(&cd_offset.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());

        std::fs::write(&docx_path, &zip).unwrap();
        std::fs::write(
            &pdf_path,
            b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << >> stream\nBT (Hyperbolic Retrieval) Tj ET\nendstream\n",
        )
        .unwrap();

        let index = LocalContentIndex::in_ram().unwrap();
        let stats = index
            .index_files(
                vec![docx_path.clone(), pdf_path.clone()],
                DEFAULT_MAX_INDEX_FILE_BYTES,
            )
            .await
            .unwrap();
        assert_eq!(stats.indexed_files, 2);

        let docx_hits = index.search("Quantum Lattice", 5).await.unwrap();
        assert_eq!(docx_hits.len(), 1);
        assert_eq!(docx_hits[0].path, docx_path);

        let pdf_hits = index.search("Hyperbolic Retrieval", 5).await.unwrap();
        assert_eq!(pdf_hits.len(), 1);
        assert_eq!(pdf_hits[0].path, pdf_path);
    }

    #[test]
    fn grep_search_paths_supports_regex_context_binary_skip_and_caps() {
        let dir = tempdir().unwrap();
        let code = dir.path().join("sample.rs");
        let bin = dir.path().join("binary.dat");
        let env = dir.path().join(".env");

        std::fs::write(
            &code,
            "line 1\nline 2 before\nfn match_alpha_01() {}\nline 4 after\nline 5\nfn match_beta_02() {}\nline 7\n",
        )
        .unwrap();
        std::fs::write(&bin, b"header\x00match_alpha_01\x00trailer").unwrap();
        std::fs::write(&env, "SECRET=match_alpha_01\n").unwrap();

        let opts = GrepSearchOptions {
            literal: false,
            case_insensitive: false,
            smart_case: true,
            context_lines: 1,
            max_matches_per_file: Some(1),
            max_total_matches: Some(10),
        };
        let hits =
            grep_search_paths(r"match_[a-z]+_\d+", &[code.clone(), bin, env], &opts).unwrap();

        assert_eq!(
            hits.len(),
            1,
            "per-file cap, binary skip, and .env skip must apply"
        );
        assert_eq!(hits[0].path, code);
        assert_eq!(hits[0].line_number, 3);
        assert!(hits[0].line.contains("match_alpha_01"));
        assert_eq!(hits[0].before_context.len(), 1);
        assert_eq!(hits[0].before_context[0].text, "line 2 before");
        assert_eq!(hits[0].after_context.len(), 1);
        assert_eq!(hits[0].after_context[0].text, "line 4 after");
    }

    #[test]
    fn grep_search_paths_literal_and_total_cap_and_snippet() {
        let dir = tempdir().unwrap();
        let f1 = dir.path().join("one.txt");
        let f2 = dir.path().join("two.txt");
        std::fs::write(&f1, "alpha (literal) beta\n").unwrap();
        std::fs::write(&f2, "gamma (literal) delta\n").unwrap();

        let opts = GrepSearchOptions {
            literal: true,
            case_insensitive: true,
            smart_case: false,
            context_lines: 0,
            max_matches_per_file: Some(5),
            max_total_matches: Some(1),
        };
        let hits = grep_search_paths("(LITERAL)", &[f1, f2], &opts).unwrap();
        assert_eq!(hits.len(), 1, "max_total_matches must stop scanning at 1");
        assert!(hits[0].line.contains("(literal)"));

        let snippet = extract_snippet("first line\nNeedle Match Here\nlast line", "needle");
        assert_eq!(snippet, "Needle Match Here");
    }
}
