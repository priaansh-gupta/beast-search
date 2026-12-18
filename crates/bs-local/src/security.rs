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
    pub fn validate_path(&self, path: &Path) -> Result<PathBuf> {
        if self.allow_local_roots.is_empty() {
            return Err(LocalError::RootNotAllowed(path.to_path_buf()));
        }

        if is_sensitive_path(path) {
            return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
        }

        let canonical = normalize_existing_or_lexical(path);
        if is_sensitive_path(&canonical) {
            return Err(LocalError::SensitivePathDenied(canonical));
        }

        let allowed = self
            .allow_local_roots
            .iter()
            .any(|root| canonical.starts_with(root));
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
    for component in path.components() {
        if let Component::Normal(os_str) = component {
            let name = os_str.to_string_lossy();
            let lower = name.to_ascii_lowercase();
            if DENIED_DIR_COMPONENTS.iter().any(|d| lower == *d) {
                return true;
            }
        }
    }

    if let Some(file_name) = path.file_name() {
        let name = file_name.to_string_lossy();
        let lower = name.to_ascii_lowercase();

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
    }

    if let Some(ext) = path.extension() {
        let ext_lower = ext.to_string_lossy().to_ascii_lowercase();
        if DENIED_EXTENSIONS.iter().any(|d| ext_lower == *d) {
            return true;
        }
    }

    false
}

/// Canonicalize `path` when it exists on disk, or lexically normalize `.` / `..`.
#[must_use]
pub fn normalize_existing_or_lexical(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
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
}
