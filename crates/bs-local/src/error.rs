//! Error types for `bs-local`.

use std::path::PathBuf;
use thiserror::Error;

/// Result alias for local search operations.
pub type Result<T> = std::result::Result<T, LocalError>;

/// Errors produced by local filesystem indexing, watching, and search.
#[derive(Debug, Error)]
pub enum LocalError {
    /// Query was empty or whitespace-only.
    #[error("search query must not be empty")]
    EmptyQuery,

    /// Requested root is outside `--allow-local-roots` or no roots were allowed.
    #[error("local root is not allowed by policy: {0}")]
    RootNotAllowed(PathBuf),

    /// Requested path matched the strict sensitive-path denylist.
    #[error("access to sensitive path is denied: {0}")]
    SensitivePathDenied(PathBuf),

    /// Target root does not exist or is not a directory.
    #[error("invalid search root: {0}")]
    InvalidRoot(PathBuf),

    /// Filesystem watcher failed to initialize or watch a path.
    #[error("filesystem watch error: {0}")]
    WatchError(String),

    /// Tantivy indexing or query execution failed.
    #[error("local index error: {0}")]
    IndexError(String),

    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
