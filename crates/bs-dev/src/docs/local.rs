//! Offline local directory/file documentation indexer (zero network calls).

use std::{
    fs,
    path::{Path, PathBuf},
};

use bs_core::{BeastError, Result};

use super::ingest::{DocChunk, chunk_markdown, ingest_document, rank_chunks_bm25};

const MAX_WALK_DEPTH: usize = 6;
const MAX_LOCAL_FILES: usize = 200;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".venv",
    "__pycache__",
    ".next",
    ".cache",
];

/// Returns `true` when `target` refers to a local filesystem path rather than a package or URL.
#[must_use]
pub fn is_local_docs_target(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return false;
    }
    if trimmed.starts_with("file://")
        || trimmed.starts_with("./")
        || trimmed.starts_with("../")
        || trimmed.starts_with(".\\")
        || trimmed.starts_with("..\\")
        || trimmed.starts_with('/')
        || is_windows_drive_path(trimmed)
    {
        return true;
    }
    Path::new(trimmed).exists()
}

/// Resolves a local path string (including `file://` URIs) into a [`PathBuf`].
#[must_use]
pub fn normalize_local_path(target: &str) -> PathBuf {
    let trimmed = target.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let cleaned = if cfg!(windows) {
            rest.strip_prefix('/').unwrap_or(rest)
        } else {
            rest
        };
        return PathBuf::from(cleaned);
    }
    PathBuf::from(trimmed)
}

/// Indexes documentation files under a local directory or single file (100% offline).
///
/// Enforces canonical root containment so symlinks cannot escape `target_path`.
pub fn index_local_docs(
    target_path: &Path,
    query: &str,
    max_chunk_chars: usize,
    max_chunks: usize,
) -> Result<Vec<DocChunk>> {
    let canonical_root = fs::canonicalize(target_path).map_err(|e| {
        BeastError::ExtractionFailed(format!(
            "cannot access local docs path '{}': {e}",
            target_path.display()
        ))
    })?;

    if max_chunks == 0 {
        return Ok(Vec::new());
    }

    let mut files = Vec::new();
    if canonical_root.is_file() {
        files.push(canonical_root.clone());
    } else if canonical_root.is_dir() {
        collect_doc_files(&canonical_root, &canonical_root, 0, &mut files);
    } else {
        return Err(BeastError::ExtractionFailed(format!(
            "local docs path is neither file nor directory: '{}'",
            target_path.display()
        )));
    }

    let mut chunks = Vec::new();
    for file in files {
        let Ok(meta) = fs::metadata(&file) else {
            continue;
        };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        let label = file.to_string_lossy().into_owned();
        let (_fmt, md) = ingest_document(&bytes, &label, "");
        chunks.extend(chunk_markdown(&md, &label, max_chunk_chars, query));
    }

    rank_chunks_bm25(&mut chunks, query);
    chunks.truncate(max_chunks);
    Ok(chunks)
}

fn collect_doc_files(root: &Path, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_WALK_DEPTH || out.len() >= MAX_LOCAL_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if out.len() >= MAX_LOCAL_FILES {
            break;
        }
        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };
        if !canonical.starts_with(root) {
            continue;
        }
        if canonical.is_dir() {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            collect_doc_files(root, &canonical, depth + 1, out);
        } else if canonical.is_file() && is_supported_doc_file(&canonical) {
            out.push(canonical);
        }
    }
}

fn is_supported_doc_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(
        ext.as_deref(),
        Some("md" | "mdx" | "rst" | "txt" | "json" | "yaml" | "yml")
    )
}

fn is_windows_drive_path(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_local_directory_offline_and_skips_ignored_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let docs_dir = dir.path().join("docs");
        let ignored_dir = dir.path().join("node_modules");
        fs::create_dir_all(&docs_dir).unwrap();
        fs::create_dir_all(&ignored_dir).unwrap();

        fs::write(
            dir.path().join("README.md"),
            "# MyLib\nOffline quickstart guide.\n",
        )
        .unwrap();
        fs::write(
            docs_dir.join("auth.md"),
            "# Auth\nUse `verify_token(token: &str)` to validate JWT claims.\n",
        )
        .unwrap();
        fs::write(
            ignored_dir.join("noise.md"),
            "# Auth\nIgnored dependency readme.\n",
        )
        .unwrap();

        assert!(is_local_docs_target(&dir.path().to_string_lossy()));
        assert!(!is_local_docs_target("https://example.com/docs"));
        assert!(!is_local_docs_target("tokio@1.40.0"));

        let chunks = index_local_docs(dir.path(), "verify_token jwt", 1_600, 10).unwrap();
        assert!(!chunks.is_empty());
        assert!(chunks[0].content.contains("verify_token"));
        assert!(
            chunks
                .iter()
                .all(|c| !c.source_url.contains("node_modules"))
        );
    }
}
