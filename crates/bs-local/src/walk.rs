//! `.gitignore`-aware parallel filesystem traversal using `ignore`.

use crate::security::is_sensitive_path;
use ignore::{WalkBuilder, WalkState};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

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
}
