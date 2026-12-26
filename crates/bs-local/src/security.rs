//! Security policy: `--allow-local-roots` enforcement and sensitive-path denylist.

use crate::error::{LocalError, Result};
use std::path::{Component, Path, PathBuf};

/// Directory component names that are unconditionally denied.
const DENIED_DIR_COMPONENTS: &[&str] = &[".git", ".ssh", ".gnupg", ".aws", ".kube", ".azure"];

/// Exact file names that are unconditionally denied (case-insensitive).
const DENIED_EXACT_FILENAMES: &[&str] = &[
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".htpasswd",
    "credentials",
    "credentials.json",
    "secrets.json",
    "secrets.yaml",
    "secrets.yml",
    "id_rsa",
    "id_ed25519",
    "id_ecdsa",
    "id_dsa",
    "authorized_keys",
    "known_hosts",
];

/// File extensions that are unconditionally denied (case-insensitive).
const DENIED_EXTENSIONS: &[&str] = &["pem", "key", "p12", "pfx", "kdbx"];

/// Security policy governing local filesystem access.
#[derive(Debug, Clone, Default)]
pub struct SecurityPolicy {
    /// Canonicalized (or normalized) list of explicitly allowed local roots.
    allow_local_roots: Vec<PathBuf>,
}

impl SecurityPolicy {
    /// Create a policy from `--allow-local-roots`.
    ///
    /// An empty root list fails closed for general local search.
    #[must_use]
    pub fn new(allow_local_roots: Vec<PathBuf>) -> Self {
        let normalized = allow_local_roots
            .into_iter()
            .map(|p| normalize_existing_or_lexical(&p))
            .collect();
        Self {
            allow_local_roots: normalized,
        }
    }

    /// Return the configured allowed roots.
    #[must_use]
    pub fn allowed_roots(&self) -> &[PathBuf] {
        &self.allow_local_roots
    }

    /// Validate that `root` exists as a directory, is inside `--allow-local-roots`,
    /// and is not a sensitive path.
    pub fn validate_root(&self, root: &Path) -> Result<PathBuf> {
        let canonical = self.validate_path(root)?;
        if !canonical.is_dir() {
            return Err(LocalError::InvalidRoot(canonical));
        }
        Ok(canonical)
    }

    /// Validate that `path` is inside `--allow-local-roots` and not sensitive.
    ///
    /// Canonicalizes existing paths (and existing ancestor prefixes for non-existent
    /// targets), blocks symlink escapes and symlink loops, and normalizes Windows
    /// drive-letter casing / verbatim (`\\?\`) / UNC prefixes during containment checks.
    pub fn validate_path(&self, path: &Path) -> Result<PathBuf> {
        if self.allow_local_roots.is_empty() {
            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
        }

        if is_sensitive_path(path) {
            return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
        }

        let canonical = resolve_path_checked(path)?;
        if is_sensitive_path(&canonical) {
            return Err(LocalError::SensitivePathDenied(canonical));
        }

        let allowed = self
            .allow_local_roots
            .iter()
            .any(|root| path_within_root(&canonical, root));
        if !allowed {
            return Err(LocalError::RootNotAllowed(canonical));
        }

        Ok(canonical)
    }
}

/// Returns `true` if `path` matches the strict sensitive-path denylist
/// (`.git`, `.ssh`, `.env*`, credentials, private keys, etc.).
#[must_use]
pub fn is_sensitive_path(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    let trimmed_raw = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\"))
        .unwrap_or(&raw);
    let mut last_segment: Option<String> = None;
    for (idx, raw_segment) in trimmed_raw.split(['/', '\\']).enumerate() {
        if raw_segment.is_empty() {
            continue;
        }
        // Strip NTFS alternate data streams (e.g. `.env::$DATA`) without touching drive letters like `C:`.
        let without_ads = if idx == 0
            && raw_segment.len() == 2
            && raw_segment.as_bytes()[0].is_ascii_alphabetic()
            && raw_segment.as_bytes()[1] == b':'
        {
            raw_segment
        } else {
            raw_segment.split(':').next().unwrap_or(raw_segment)
        };
        // Strip trailing dots/spaces that Windows ignores when opening filenames.
        let segment = without_ads.trim_end_matches(['.', ' ']);
        if segment.is_empty() {
            continue;
        }
        let lower = segment.to_ascii_lowercase();
        if DENIED_DIR_COMPONENTS.iter().any(|d| lower == *d) {
            return true;
        }
        last_segment = Some(lower);
    }

    if let Some(lower) = last_segment {
        // `.env`, `.env.local`, `.env.production`, `.envrc`, etc.
        if lower == ".env" || lower.starts_with(".env.") || lower == ".envrc" {
            return true;
        }

        if DENIED_EXACT_FILENAMES.iter().any(|d| lower == *d) {
            return true;
        }

        if lower.contains("credential") && (lower.ends_with(".json") || lower.ends_with(".toml")) {
            return true;
        }

        if let Some((_, ext)) = lower.rsplit_once('.')
            && DENIED_EXTENSIONS.contains(&ext)
        {
            return true;
        }
    }

    false
}

/// Resolves `path` strictly for security containment, rejecting symlink loops and
/// canonicalizing the longest existing ancestor when the leaf does not yet exist.
/// Strips Windows verbatim (`\\?\`, `\\?\UNC\`) prefixes from the returned path.
fn resolve_path_checked(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(LocalError::InvalidRoot(path.to_path_buf()));
    }
    match std::fs::canonicalize(path) {
        Ok(c) => return Ok(strip_windows_verbatim_prefix(&c)),
        Err(err) if is_symlink_loop_error(&err) => {
            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
        }
        Err(_) => {}
    }

    // Component-by-component resolution handles symlinks followed by `..` or missing children.
    let mut resolved = PathBuf::new();
    let mut tail_missing = false;
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !tail_missing {
                    match std::fs::canonicalize(&resolved) {
                        Ok(c) => resolved = c,
                        Err(err) if is_symlink_loop_error(&err) => {
                            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
                        }
                        Err(_) => {}
                    }
                }
                if !resolved.pop() {
                    return Err(LocalError::RootNotAllowed(path.to_path_buf()));
                }
                if tail_missing && resolved.exists() {
                    match std::fs::canonicalize(&resolved) {
                        Ok(c) => {
                            resolved = c;
                            tail_missing = false;
                        }
                        Err(err) if is_symlink_loop_error(&err) => {
                            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
                        }
                        Err(_) => {}
                    }
                }
            }
            other => {
                resolved.push(other.as_os_str());
                if !tail_missing {
                    match std::fs::canonicalize(&resolved) {
                        Ok(c) => resolved = c,
                        Err(err) if is_symlink_loop_error(&err) => {
                            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                            tail_missing = true;
                        }
                        Err(_) => {
                            tail_missing = true;
                        }
                    }
                }
            }
        }
    }
    Ok(strip_windows_verbatim_prefix(&resolved))
}

/// Strips Windows extended-length verbatim prefixes (`\\?\` and `\\?\UNC\`).
fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn is_symlink_loop_error(err: &std::io::Error) -> bool {
    // Stable cross-platform check without nightly `io_error_more` (`ErrorKind::FilesystemLoop`).
    #[cfg(windows)]
    {
        // ERROR_CANT_RESOLVE_FILENAME (1921) for symlink / junction loops.
        err.raw_os_error() == Some(1921)
    }
    #[cfg(unix)]
    {
        // ELOOP is 40 on Linux/Android and 62 on macOS/BSD.
        matches!(err.raw_os_error(), Some(40 | 62))
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = err;
        false
    }
}

/// Checks whether `candidate` is contained inside `root`, normalizing Windows verbatim
/// (`\\?\`, `\\?\UNC\`) prefixes and case-folding on Windows while matching whole components.
fn path_within_root(candidate: &Path, root: &Path) -> bool {
    let cand_str = normalize_for_compare(candidate);
    let root_str = normalize_for_compare(root);
    let cand_parts: Vec<&str> = cand_str
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .collect();
    let root_parts: Vec<&str> = root_str
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .collect();
    if root_parts.is_empty() || cand_parts.len() < root_parts.len() {
        return false;
    }
    // Preserve UNC vs local distinction (`\\server\share` must not match `server\share`).
    let cand_is_unc = cand_str.starts_with(r"\\");
    let root_is_unc = root_str.starts_with(r"\\");
    if cand_is_unc != root_is_unc {
        return false;
    }
    cand_parts
        .iter()
        .zip(root_parts.iter())
        .all(|(c, r)| c == r)
}

fn normalize_for_compare(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.into_owned()
    };
    #[cfg(windows)]
    {
        stripped.replace('/', r"\").to_lowercase()
    }
    #[cfg(not(windows))]
    {
        stripped
    }
}

/// Canonicalize `path` when it exists on disk, or resolve existing ancestor prefixes
/// and lexically normalize remaining `.` / `..` components.
#[must_use]
pub fn normalize_existing_or_lexical(path: &Path) -> PathBuf {
    if let Ok(resolved) = resolve_path_checked(path) {
        return resolved;
    }

    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sensitive_path_denylist_blocks_git_ssh_env_and_credentials() {
        assert!(is_sensitive_path(Path::new("/repo/.git/config")));
        assert!(is_sensitive_path(Path::new("C:\\Users\\dev\\.ssh\\id_rsa")));
        assert!(is_sensitive_path(Path::new("/app/.env")));
        assert!(is_sensitive_path(Path::new("/app/.env.production")));
        assert!(is_sensitive_path(Path::new("/app/.envrc")));
        assert!(is_sensitive_path(Path::new("/home/user/.aws/credentials")));
        assert!(is_sensitive_path(Path::new("/app/config/credentials.json")));
        assert!(is_sensitive_path(Path::new("/app/certs/server.pem")));
        assert!(is_sensitive_path(Path::new("/app/certs/private.key")));

        assert!(!is_sensitive_path(Path::new("/repo/src/main.rs")));
        assert!(!is_sensitive_path(Path::new("/repo/README.md")));
        assert!(is_sensitive_path(Path::new("/repo/.env.example")));
    }

    #[test]
    fn policy_enforces_allow_local_roots_and_fail_closed_default() {
        let dir = tempdir().unwrap();
        let sub = dir.path().join("project");
        std::fs::create_dir_all(&sub).unwrap();

        let empty_policy = SecurityPolicy::new(vec![]);
        assert!(matches!(
            empty_policy.validate_root(&sub),
            Err(LocalError::RootNotAllowed(_))
        ));

        let other_dir = tempdir().unwrap();
        let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
        assert!(policy.validate_root(&sub).is_ok());
        assert!(matches!(
            policy.validate_root(other_dir.path()),
            Err(LocalError::RootNotAllowed(_))
        ));
    }

    #[test]
    fn policy_blocks_sensitive_subpaths_even_inside_allowed_root() {
        let dir = tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        std::fs::create_dir_all(&git_dir).unwrap();
        let env_file = dir.path().join(".env.local");
        std::fs::write(&env_file, "SECRET=123").unwrap();

        let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
        assert!(matches!(
            policy.validate_path(&git_dir),
            Err(LocalError::SensitivePathDenied(_))
        ));
        assert!(matches!(
            policy.validate_path(&env_file),
            Err(LocalError::SensitivePathDenied(_))
        ));
    }

    #[test]
    fn blocks_traversal_sibling_prefix_and_windows_sensitive_tricks() {
        let dir = tempdir().unwrap();
        let allowed = dir.path().join("app");
        let sibling = dir.path().join("app2");
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&sibling).unwrap();

        let policy = SecurityPolicy::new(vec![allowed.clone()]);
        let escape = allowed.join("..").join("app2").join("secret.txt");
        assert!(matches!(
            policy.validate_path(&escape),
            Err(LocalError::RootNotAllowed(_))
        ));
        assert!(matches!(
            policy.validate_path(&sibling.join("data.txt")),
            Err(LocalError::RootNotAllowed(_))
        ));
        assert!(is_sensitive_path(Path::new(r"C:\app\.env.")));
        assert!(is_sensitive_path(Path::new(r"C:\app\.env::$DATA")));
        assert!(is_sensitive_path(Path::new(r"\\?\C:\app\.ssh\id_ed25519")));
        assert!(!path_within_root(
            Path::new(r"\\server\share2\file"),
            Path::new(r"\\server\share")
        ));
        assert!(!path_within_root(
            Path::new(r"\\server\share\file"),
            Path::new(r"C:\server\share")
        ));
        #[cfg(windows)]
        assert!(path_within_root(
            Path::new(r"\\?\c:\APP\sub\file.rs"),
            Path::new(r"C:\app")
        ));
    }

    #[test]
    fn strip_windows_verbatim_prefix_normalizes_verbatim_and_unc_paths() {
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\C:\Users\dev\repo")),
            PathBuf::from(r"C:\Users\dev\repo")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\UNC\server\share\file.txt")),
            PathBuf::from(r"\\server\share\file.txt")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"C:\normal\path")),
            PathBuf::from(r"C:\normal\path")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new("/unix/path")),
            PathBuf::from("/unix/path")
        );

        let dir = tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let policy = SecurityPolicy::new(vec![dir.path().to_path_buf()]);
        let validated = policy.validate_path(&sub).unwrap();
        assert!(!validated.to_string_lossy().starts_with(r"\\?\"));
    }
}
