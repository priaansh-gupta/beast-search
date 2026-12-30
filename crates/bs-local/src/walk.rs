//! `.gitignore`-aware parallel filesystem traversal using `ignore`.

use crate::error::{LocalError, Result};
use crate::intel::detect_magic_bytes;
use crate::security::is_sensitive_path;
use ignore::{WalkBuilder, WalkState};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

/// Schema version for serialized offline volume snapshots.
pub const VOLUME_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// Non-breaking file filter criteria for `--ext`, `--min-size`, `--max-size`, and `--mime`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFilter {
    /// Allowed lowercase file extensions without leading dots (e.g. `["rs", "md"]`).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Minimum inclusive file size in bytes.
    #[serde(default)]
    pub min_size: Option<u64>,
    /// Maximum inclusive file size in bytes.
    #[serde(default)]
    pub max_size: Option<u64>,
    /// Allowed lowercase MIME types or prefixes (e.g. `["image/", "application/pdf"]`).
    #[serde(default)]
    pub mime_prefixes: Vec<String>,
}

impl FileFilter {
    /// Returns `true` when no filter constraints are configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
            && self.min_size.is_none()
            && self.max_size.is_none()
            && self.mime_prefixes.is_empty()
    }

    /// Return a normalized copy (trimmed, lowercase, leading `.` stripped from extensions).
    #[must_use]
    pub fn normalized(&self) -> Self {
        let extensions = self
            .extensions
            .iter()
            .map(|e| {
                e.trim()
                    .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
                    .to_ascii_lowercase()
            })
            .filter(|e| !e.is_empty())
            .collect();
        let mime_prefixes = self
            .mime_prefixes
            .iter()
            .map(|m| m.trim().to_ascii_lowercase())
            .filter(|m| !m.is_empty())
            .collect();
        Self {
            extensions,
            min_size: self.min_size,
            max_size: self.max_size,
            mime_prefixes,
        }
    }

    /// Check whether `path`'s extension matches `self.extensions` (empty matches all).
    #[must_use]
    pub fn matches_path_ext(&self, path: &Path) -> bool {
        if self.extensions.is_empty() {
            return true;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        let lower = ext.to_ascii_lowercase();
        self.extensions.iter().any(|allowed| {
            let norm = allowed.trim().trim_start_matches('.');
            norm.eq_ignore_ascii_case(&lower)
        })
    }

    /// Check whether `size_bytes` falls within `[min_size, max_size]`.
    #[must_use]
    pub fn matches_size(&self, size_bytes: u64) -> bool {
        if let Some(min) = self.min_size
            && size_bytes < min
        {
            return false;
        }
        if let Some(max) = self.max_size
            && size_bytes > max
        {
            return false;
        }
        true
    }

    /// Check whether `mime` matches any configured MIME type or prefix.
    #[must_use]
    pub fn matches_mime(&self, mime: &str) -> bool {
        if self.mime_prefixes.is_empty() {
            return true;
        }
        let lower = mime.to_ascii_lowercase();
        self.mime_prefixes.iter().any(|prefix| {
            let p = prefix.trim().to_ascii_lowercase();
            !p.is_empty() && (lower == p || lower.starts_with(&p))
        })
    }

    /// Evaluate all active filter constraints against an on-disk path.
    ///
    /// Sensitive paths are always rejected. Avoids opening the file unless
    /// `mime_prefixes` is non-empty.
    #[must_use]
    #[optimize(speed)]
    pub fn matches_path(&self, path: &Path) -> bool {
        if is_sensitive_path(path) {
            return false;
        }
        if self.is_empty() {
            return true;
        }
        if !self.matches_path_ext(path) {
            return false;
        }
        if self.min_size.is_some() || self.max_size.is_some() {
            let Ok(meta) = std::fs::metadata(path) else {
                return false;
            };
            if !self.matches_size(meta.len()) {
                return false;
            }
        }
        if !self.mime_prefixes.is_empty() {
            let detected = detect_file_mime(path);
            let Some(mime) = detected else {
                return false;
            };
            if !self.matches_mime(mime) {
                return false;
            }
        }
        true
    }
}

/// Detect a file's MIME type via leading magic bytes, falling back to extension mapping.
#[must_use]
pub fn detect_file_mime(path: &Path) -> Option<&'static str> {
    if let Ok(mut file) = File::open(path) {
        let mut header = [0u8; 64];
        let n = file.read(&mut header).unwrap_or(0);
        if let Some(magic) = detect_magic_bytes(&header[..n]) {
            return Some(leak_free_static_mime(&magic.mime));
        }
    }
    guess_mime_from_extension(path)
}

fn leak_free_static_mime(mime: &str) -> &'static str {
    match mime {
        "application/x-elf" => "application/x-elf",
        "application/vnd.microsoft.portable-executable" => {
            "application/vnd.microsoft.portable-executable"
        }
        "application/x-mach-binary" => "application/x-mach-binary",
        "application/wasm" => "application/wasm",
        "application/pdf" => "application/pdf",
        "image/png" => "image/png",
        "image/jpeg" => "image/jpeg",
        "image/gif" => "image/gif",
        "image/webp" => "image/webp",
        "image/svg+xml" => "image/svg+xml",
        "application/zip" => "application/zip",
        "application/gzip" => "application/gzip",
        "application/vnd.rar" => "application/vnd.rar",
        "application/x-7z-compressed" => "application/x-7z-compressed",
        "application/vnd.sqlite3" => "application/vnd.sqlite3",
        "application/xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

/// Pure extension-based MIME fallback (no filesystem reads required).
#[must_use]
pub fn guess_mime_from_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "go" | "java" | "c" | "cpp" | "h" | "hpp"
        | "cs" | "rb" | "sh" | "ps1" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "txt" | "log"
        | "sql" => Some("text/plain"),
        "md" | "markdown" => Some("text/markdown"),
        "html" | "htm" => Some("text/html"),
        "css" => Some("text/css"),
        "csv" => Some("text/csv"),
        "json" => Some("application/json"),
        "xml" => Some("application/xml"),
        "pdf" => Some("application/pdf"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" | "jpe" | "jfif" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "bmp" => Some("image/bmp"),
        "tif" | "tiff" => Some("image/tiff"),
        "zip" => Some("application/zip"),
        "gz" | "tgz" => Some("application/gzip"),
        "tar" => Some("application/x-tar"),
        "7z" => Some("application/x-7z-compressed"),
        "rar" => Some("application/vnd.rar"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "flac" => Some("audio/flac"),
        "ogg" => Some("audio/ogg"),
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mkv" => Some("video/x-matroska"),
        "wasm" => Some("application/wasm"),
        "exe" | "dll" | "sys" => Some("application/vnd.microsoft.portable-executable"),
        "sqlite" | "sqlite3" | "db" => Some("application/vnd.sqlite3"),
        _ => None,
    }
}

/// Lightweight entry recorded in an offline [`VolumeSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    /// Absolute or root-relative file path.
    pub path: PathBuf,
    /// File size in bytes at snapshot capture time.
    pub size_bytes: u64,
    /// Last modification timestamp in Unix epoch seconds, if available.
    pub modified_unix: Option<u64>,
}

/// Offline JSON snapshot of one or more walked roots/volumes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeSnapshot {
    /// Snapshot format version (`VOLUME_SNAPSHOT_SCHEMA_VERSION`).
    pub schema_version: u32,
    /// Capture timestamp in Unix epoch seconds.
    pub created_unix: u64,
    /// Roots included when building the snapshot.
    pub roots: Vec<PathBuf>,
    /// Non-sensitive discovered file entries.
    pub entries: Vec<SnapshotEntry>,
}

/// Build an in-memory [`VolumeSnapshot`] by walking `roots` with `options`.
#[must_use]
pub fn build_volume_snapshot(roots: &[PathBuf], options: &WalkOptions) -> VolumeSnapshot {
    let walk = walk_parallel(roots, options);
    let mut entries = Vec::with_capacity(walk.files.len());
    for path in walk.files {
        if is_sensitive_path(&path) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        let modified_unix = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        entries.push(SnapshotEntry {
            path,
            size_bytes: meta.len(),
            modified_unix,
        });
    }
    let created_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    VolumeSnapshot {
        schema_version: VOLUME_SNAPSHOT_SCHEMA_VERSION,
        created_unix,
        roots: roots.to_vec(),
        entries,
    }
}

/// Persist a [`VolumeSnapshot`] as JSON to `out_path`.
pub fn save_volume_snapshot(snapshot: &VolumeSnapshot, out_path: &Path) -> Result<()> {
    if is_sensitive_path(out_path) {
        return Err(LocalError::SensitivePathDenied(out_path.to_path_buf()));
    }
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|e| LocalError::IndexError(format!("failed to serialize snapshot: {e}")))?;
    std::fs::write(out_path, json)?;
    Ok(())
}

/// Load a [`VolumeSnapshot`] from JSON, enforcing schema version and filtering sensitive paths.
pub fn load_volume_snapshot(path: &Path) -> Result<VolumeSnapshot> {
    if is_sensitive_path(path) {
        return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
    }
    let raw = std::fs::read_to_string(path)?;
    let mut snapshot: VolumeSnapshot = serde_json::from_str(&raw)
        .map_err(|e| LocalError::IndexError(format!("invalid volume snapshot JSON: {e}")))?;
    if snapshot.schema_version != VOLUME_SNAPSHOT_SCHEMA_VERSION {
        return Err(LocalError::IndexError(format!(
            "unsupported snapshot schema_version {}; expected {VOLUME_SNAPSHOT_SCHEMA_VERSION}",
            snapshot.schema_version
        )));
    }
    snapshot.entries.retain(|e| !is_sensitive_path(&e.path));
    Ok(snapshot)
}

/// Filter paths from an offline [`VolumeSnapshot`] without touching the filesystem.
#[must_use]
pub fn snapshot_paths_filtered(snapshot: &VolumeSnapshot, filter: &FileFilter) -> Vec<PathBuf> {
    let norm = filter.normalized();
    snapshot
        .entries
        .iter()
        .filter(|entry| {
            if is_sensitive_path(&entry.path) {
                return false;
            }
            if !norm.matches_path_ext(&entry.path) || !norm.matches_size(entry.size_bytes) {
                return false;
            }
            if !norm.mime_prefixes.is_empty() {
                let Some(mime) = guess_mime_from_extension(&entry.path) else {
                    return false;
                };
                if !norm.matches_mime(mime) {
                    return false;
                }
            }
            true
        })
        .map(|entry| entry.path.clone())
        .collect()
}

/// Options controlling parallel directory traversal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalkOptions {
    /// Whether `.gitignore`, `.git/info/exclude`, and global gitignore rules apply.
    pub respect_gitignore: bool,
    /// Whether hidden files and directories (leading `.`) are visited.
    ///
    /// Sensitive paths (`.git`, `.ssh`, `.env*`, credentials) are ALWAYS excluded
    /// regardless of this setting.
    pub include_hidden: bool,
    /// Optional maximum traversal depth relative to each root.
    pub max_depth: Option<usize>,
    /// Maximum number of files to collect across all roots.
    pub max_files: usize,
    /// Whether to sort collected paths deterministically.
    pub deterministic_sort: bool,
}

impl Default for WalkOptions {
    fn default() -> Self {
        Self {
            respect_gitignore: true,
            include_hidden: false,
            max_depth: None,
            max_files: 100_000,
            deterministic_sort: true,
        }
    }
}

/// Output of a parallel directory walk.
#[derive(Debug, Clone, Default)]
pub struct WalkResult {
    /// Discovered non-sensitive files.
    pub files: Vec<PathBuf>,
    /// Non-fatal traversal warnings.
    pub warnings: Vec<String>,
}

/// Maximum traversal warnings retained to keep memory bounded on hostile trees.
const MAX_WARNINGS: usize = 1_000;

/// Fallback directory names skipped even when no `.gitignore` is present.
const DEFAULT_SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "build",
    ".venv",
    "__pycache__",
];

fn is_default_skipped_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| DEFAULT_SKIP_DIRS.contains(&name))
}

/// Traverse `roots` in parallel using `ignore`, enforcing the sensitive-path denylist.
#[must_use]
pub fn walk_parallel(roots: &[PathBuf], options: &WalkOptions) -> WalkResult {
    if roots.is_empty() || options.max_files == 0 {
        return WalkResult::default();
    }

    let (file_tx, file_rx) = mpsc::channel::<PathBuf>();
    let (warn_tx, warn_rx) = mpsc::channel::<String>();
    let count = Arc::new(AtomicUsize::new(0));
    let warn_count = Arc::new(AtomicUsize::new(0));

    for root in roots {
        if !root.exists() || is_sensitive_path(root) {
            continue;
        }
        if count.load(Ordering::Relaxed) >= options.max_files {
            break;
        }

        let mut builder = WalkBuilder::new(root);
        builder
            .hidden(!options.include_hidden)
            .follow_links(false)
            .git_ignore(options.respect_gitignore)
            .git_global(options.respect_gitignore)
            .git_exclude(options.respect_gitignore)
            .ignore(options.respect_gitignore)
            .parents(options.respect_gitignore)
            .max_depth(options.max_depth)
            .filter_entry(|entry| {
                let path = entry.path();
                if is_sensitive_path(path) {
                    return false;
                }
                if entry.depth() > 0
                    && entry.file_type().is_some_and(|ft| ft.is_dir())
                    && is_default_skipped_dir(path)
                {
                    return false;
                }
                true
            });

        let max_files = options.max_files;
        let count_ref = Arc::clone(&count);
        let warn_count_ref = Arc::clone(&warn_count);
        let f_tx = file_tx.clone();
        let w_tx = warn_tx.clone();

        builder.build_parallel().run(|| {
            let f_tx = f_tx.clone();
            let w_tx = w_tx.clone();
            let count_ref = Arc::clone(&count_ref);
            let warn_count_ref = Arc::clone(&warn_count_ref);

            Box::new(move |entry_res| {
                if count_ref.load(Ordering::Relaxed) >= max_files {
                    return WalkState::Quit;
                }

                match entry_res {
                    Ok(entry) => {
                        let path = entry.path();
                        if is_sensitive_path(path) {
                            return WalkState::Skip;
                        }
                        if entry.file_type().is_some_and(|ft| ft.is_file()) {
                            let prev = count_ref.fetch_add(1, Ordering::Relaxed);
                            if prev >= max_files {
                                return WalkState::Quit;
                            }
                            let _ = f_tx.send(path.to_path_buf());
                        }
                        WalkState::Continue
                    }
                    Err(err) => {
                        if warn_count_ref.fetch_add(1, Ordering::Relaxed) < MAX_WARNINGS {
                            let _ = w_tx.send(err.to_string());
                        }
                        WalkState::Continue
                    }
                }
            })
        });
    }

    drop(file_tx);
    drop(warn_tx);

    let mut files: Vec<PathBuf> = file_rx.into_iter().collect();
    let warnings: Vec<String> = warn_rx.into_iter().collect();

    if options.deterministic_sort {
        files.sort();
        files.dedup();
    }

    WalkResult { files, warnings }
}

/// Convenience helper for walking a single root with default options.
#[must_use]
pub fn walk_root(root: &Path, options: &WalkOptions) -> WalkResult {
    walk_parallel(&[root.to_path_buf()], options)
}

/// Traverse `roots` in parallel and retain only entries matching `filter`.
#[must_use]
pub fn walk_parallel_filtered(
    roots: &[PathBuf],
    options: &WalkOptions,
    filter: &FileFilter,
) -> WalkResult {
    let mut res = walk_parallel(roots, options);
    let norm = filter.normalized();
    if !norm.is_empty() {
        res.files.retain(|path| norm.matches_path(path));
    }
    res
}

/// Convenience helper for walking a single root and filtering results.
#[must_use]
pub fn walk_root_filtered(root: &Path, options: &WalkOptions, filter: &FileFilter) -> WalkResult {
    walk_parallel_filtered(&[root.to_path_buf()], options, filter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn walk_respects_gitignore_and_denies_sensitive_paths() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        // Initialize a `.git` directory so `ignore` recognizes `.gitignore`
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/config"), "[core]\n").unwrap();
        std::fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();

        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::create_dir_all(root.join("target/debug")).unwrap();
        std::fs::write(root.join("target/debug/app.bin"), "ignored").unwrap();
        std::fs::write(root.join("debug.log"), "ignored").unwrap();
        std::fs::write(root.join(".env"), "SECRET=abc").unwrap();

        let res = walk_root(root, &WalkOptions::default());
        let names: Vec<String> = res
            .files
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();

        assert!(names.contains(&"main.rs".to_string()));
        assert!(!names.contains(&"app.bin".to_string()));
        assert!(!names.contains(&"debug.log".to_string()));
        assert!(!names.contains(&".env".to_string()));
        assert!(!names.contains(&"config".to_string()));
    }

    #[test]
    fn file_filter_applies_ext_size_and_mime_cleanly() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        let small_rs = root.join("small.rs");
        let large_rs = root.join("large.rs");
        let png = root.join("icon.png");
        let txt = root.join("notes.txt");

        std::fs::write(&small_rs, "fn a() {}").unwrap();
        std::fs::write(&large_rs, "pub fn big() { /* ".repeat(20) + "*/ }").unwrap();
        std::fs::write(&png, b"\x89PNG\r\n\x1a\nfake_png_bytes").unwrap();
        std::fs::write(&txt, "hello world").unwrap();

        let ext_size_filter = FileFilter {
            extensions: vec![".RS".to_string()],
            min_size: Some(50),
            max_size: Some(1_000),
            mime_prefixes: Vec::new(),
        };
        let rs_hits = walk_root_filtered(root, &WalkOptions::default(), &ext_size_filter);
        assert_eq!(rs_hits.files, vec![large_rs.clone()]);

        let mime_filter = FileFilter {
            mime_prefixes: vec!["image/".to_string()],
            ..Default::default()
        };
        let img_hits = walk_root_filtered(root, &WalkOptions::default(), &mime_filter);
        assert_eq!(img_hits.files, vec![png]);
    }

    #[test]
    fn volume_snapshot_round_trips_and_filters_offline() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("tree");
        std::fs::create_dir_all(&root).unwrap();
        let a = root.join("alpha.md");
        let b = root.join("beta.rs");
        std::fs::write(&a, "# Title\nbody content").unwrap();
        std::fs::write(&b, "fn b() {}").unwrap();
        std::fs::write(root.join(".env"), "SECRET=1").unwrap();

        let snap = build_volume_snapshot(std::slice::from_ref(&root), &WalkOptions::default());
        assert_eq!(snap.schema_version, VOLUME_SNAPSHOT_SCHEMA_VERSION);
        assert_eq!(snap.entries.len(), 2);

        let snap_path = dir.path().join("snaps").join("vol.json");
        save_volume_snapshot(&snap, &snap_path).unwrap();

        let loaded = load_volume_snapshot(&snap_path).unwrap();
        assert_eq!(loaded.entries.len(), 2);
        assert!(loaded.entries.iter().all(|e| !is_sensitive_path(&e.path)));

        let md_only = snapshot_paths_filtered(
            &loaded,
            &FileFilter {
                extensions: vec!["md".to_string()],
                min_size: Some(5),
                ..Default::default()
            },
        );
        assert_eq!(md_only, vec![a]);
    }

    #[test]
    fn volume_snapshot_rejects_bad_schema_version() {
        let dir = tempdir().unwrap();
        let bad_path = dir.path().join("bad.json");
        std::fs::write(
            &bad_path,
            r#"{"schema_version":999,"created_unix":0,"roots":[],"entries":[]}"#,
        )
        .unwrap();
        let err = load_volume_snapshot(&bad_path).unwrap_err();
        assert!(err.to_string().contains("schema_version"));
    }
}
