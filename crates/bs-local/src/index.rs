//! BM25 full-text content indexing and search powered by `tantivy`
//! via `tokio::task::spawn_blocking`.

use crate::error::{LocalError, Result};
use crate::security::is_sensitive_path;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::schema::{Field, STORED, STRING, Schema, TEXT, TantivyDocument, Value};
use tantivy::{Index, IndexWriter, doc};

/// Default maximum file size (2 MiB) indexed into Tantivy.
pub const DEFAULT_MAX_INDEX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Summary statistics from an indexing pass.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexStats {
    /// Number of text files indexed.
    pub indexed_files: usize,
    /// Number of files skipped (binary, oversized, unreadable, or sensitive).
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

/// Thread-safe Tantivy BM25 index wrapper for local files.
#[derive(Clone)]
pub struct LocalContentIndex {
    index: Arc<Index>,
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
        let index = Arc::clone(&self.index);
        let path_field = self.path_field;
        let file_name_field = self.file_name_field;
        let body_field = self.body_field;
        let modified_field = self.modified_field;

        tokio::task::spawn_blocking(move || {
            let mut writer: IndexWriter = index
                .writer(50_000_000)
                .map_err(|e| LocalError::IndexError(e.to_string()))?;

            let mut stats = IndexStats::default();
            for path in files {
                if is_sensitive_path(&path) {
                    stats.skipped_files += 1;
                    continue;
                }

                let Ok(meta) = std::fs::metadata(&path) else {
                    stats.skipped_files += 1;
                    continue;
                };
                if !meta.is_file() || meta.len() as usize > max_file_bytes {
                    stats.skipped_files += 1;
                    continue;
                }

                let Ok(bytes) = std::fs::read(&path) else {
                    stats.skipped_files += 1;
                    continue;
                };

                // Skip binary files containing NUL bytes.
                if bytes.contains(&0) {
                    stats.skipped_files += 1;
                    continue;
                }

                let body = String::from_utf8_lossy(&bytes).into_owned();
                let path_str = path.to_string_lossy().into_owned();
                let file_name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let modified_unix = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);

                writer
                    .add_document(doc!(
                        path_field => path_str,
                        file_name_field => file_name,
                        body_field => body,
                        modified_field => modified_unix,
                    ))
                    .map_err(|e| LocalError::IndexError(e.to_string()))?;
                stats.indexed_files += 1;
            }

            writer
                .commit()
                .map_err(|e| LocalError::IndexError(e.to_string()))?;
            Ok(stats)
        })
        .await
        .map_err(|e| LocalError::IndexError(format!("blocking index task failed: {e}")))?
    }

    /// Execute a BM25 content query on a blocking worker thread via `tokio::task::spawn_blocking`.
    pub async fn search(&self, query: &str, limit: usize) -> Result<Vec<ContentHit>> {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return Err(LocalError::EmptyQuery);
        }
        if limit == 0 {
            return Ok(Vec::new());
        }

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
            let (parsed_query, _) = query_parser.parse_query_lenient(&trimmed);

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

                let body = doc
                    .get_first(body_field)
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let snippet = extract_snippet(body, &trimmed);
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

fn build_schema() -> (Schema, Field, Field, Field, Field) {
    let mut builder = Schema::builder();
    let path_field = builder.add_text_field("path", STRING | STORED);
    let file_name_field = builder.add_text_field("file_name", TEXT | STORED);
    let body_field = builder.add_text_field("body", TEXT | STORED);
    let modified_field = builder.add_u64_field("modified_unix", STORED);
    (
        builder.build(),
        path_field,
        file_name_field,
        body_field,
        modified_field,
    )
}

fn extract_snippet(body: &str, query: &str) -> String {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();

    for line in body.lines() {
        let lower = line.to_ascii_lowercase();
        if terms.iter().any(|t| lower.contains(t)) {
            let trimmed = line.trim();
            return truncate_chars(trimmed, 200);
        }
    }

    truncate_chars(body.trim(), 200)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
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
}
