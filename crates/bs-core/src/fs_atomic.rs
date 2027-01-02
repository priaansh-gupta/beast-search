#![forbid(unsafe_code)]
//! Atomic UTF-8 file writes with Windows retry backoff and `.bak` backups.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::Result;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Atomically writes UTF-8 content without BOM to `path` via a sibling temporary file,
/// first preserving any existing destination file as `<filename>.bak`.
///
/// # Errors
///
/// Returns an I/O error if creating the parent directory, writing/syncing the temporary
/// file, or renaming it into place fails after retries.
pub fn atomic_write_with_backup(path: &Path, content: &str) -> Result<()> {
    if path.is_file() {
        let bak_name = format!(
            "{}.bak",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("config")
        );
        let bak_path = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join(bak_name);
        let _ = std::fs::copy(path, bak_path);
    }
    atomic_write_utf8(path, content)
}

pub(crate) fn next_temp_nonce() -> u64 {
    TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// Atomically writes raw bytes to `path` via a sibling PID+nonce temporary file.
///
/// Retries transient Windows `PermissionDenied` rename failures with bounded backoff
/// and always removes the temporary file on error without touching the destination.
///
/// # Errors
///
/// Returns an I/O error if creating the parent directory, writing/syncing the temporary
/// file, or renaming it into place fails after retries.
pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let seq = next_temp_nonce();
    let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

    let write_res = (|| -> Result<()> {
        let mut file = std::fs::File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        rename_with_retry(&tmp_path, path)
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    write_res
}

/// Atomically writes UTF-8 content without BOM to `path` via a sibling temporary file.
///
/// Retries transient Windows `PermissionDenied` rename failures (e.g. antivirus or indexer
/// locks) with bounded backoff (`10, 20, 50, 100, 200ms`) and always cleans up the temp file
/// on failure without deleting the existing destination file.
///
/// # Errors
///
/// Returns an I/O error if creating the parent directory, writing/syncing the temporary
/// file, or renaming it into place fails after retries.
pub fn atomic_write_utf8(path: &Path, content: &str) -> Result<()> {
    atomic_write_bytes(path, content.as_bytes())
}

/// Returns `true` for transient Windows file/lock errors during atomic replace:
/// `ErrorKind::PermissionDenied` or raw OS errors
/// `ERROR_ACCESS_DENIED (5) | ERROR_SHARING_VIOLATION (32) | ERROR_LOCK_VIOLATION (33)`.
#[must_use]
pub fn is_transient_windows_lock(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

pub(crate) fn rename_with_retry(src: &Path, dst: &Path) -> Result<()> {
    const BACKOFFS_MS: [u64; 5] = [10, 20, 50, 100, 200];
    let mut last_err = None;
    for delay_ms in BACKOFFS_MS {
        match std::fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(err) if is_transient_windows_lock(&err) => {
                last_err = Some(err);
                std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            }
            Err(err) => return Err(err.into()),
        }
    }
    if let Err(err) = std::fs::rename(src, dst) {
        return Err(last_err.unwrap_or(err).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bs_core_fs_atomic_{label}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn atomic_write_creates_parents_and_backup() {
        let dir = unique_temp_dir("backup");
        let target = dir.join("nested").join("config.toml");

        atomic_write_with_backup(&target, "v = 1\n").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "v = 1\n");
        assert!(!target.with_file_name("config.toml.bak").exists());

        atomic_write_with_backup(&target, "v = 2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "v = 2\n");
        assert_eq!(
            std::fs::read_to_string(target.with_file_name("config.toml.bak")).unwrap(),
            "v = 1\n"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transient_windows_lock_matches_expected_codes() {
        for code in [5, 32, 33] {
            let err = std::io::Error::from_raw_os_error(code);
            assert!(
                is_transient_windows_lock(&err),
                "raw OS error {code} should be treated as transient Windows lock"
            );
        }
        let perm = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        assert!(is_transient_windows_lock(&perm));
        let not_found = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        assert!(!is_transient_windows_lock(&not_found));
    }
}
