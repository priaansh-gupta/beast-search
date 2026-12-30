#![forbid(unsafe_code)]
//! Shared SHA-256 hashing (via workspace `sha2`) and SSRF-safe download + atomic verification helper.
//!
//! Reuses [`crate::ssrf`], [`crate::traits::Fetcher`], [`crate::fs_atomic`], and [`sha2::Sha256`]:
//! - hard streaming byte cap check (plus `Content-Length` pre-check)
//! - constant-time FIPS 180-4 SHA-256 verification
//! - advisory `.fetch.lock` exclusive file lock guard with optional stale-lock recovery
//! - unique PID + monotonic nonce temporary file naming and Windows-retried atomic swap
//! - optional `If-None-Match` ETag revalidation (`304 Not Modified`) and mirror fallback

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256 as CrateSha256};
use thiserror::Error;

use crate::error::{BeastError, Result};
use crate::fs_atomic::{next_temp_nonce, rename_with_retry};
use crate::ssrf::validate_public_http_url;
use crate::traits::{FetchRequest, Fetcher, HttpMethod};

/// Default maximum download size accepted by [`download_and_verify`] (32 MiB).
pub const DEFAULT_MAX_DOWNLOAD_BYTES: usize = 32 * 1024 * 1024;

/// Default whole-request timeout for downloads (30 seconds).
pub const DEFAULT_DOWNLOAD_TIMEOUT_MS: u64 = 30_000;

/// Default stale age after which an abandoned `.fetch.lock` may be reclaimed (5 minutes).
pub const DEFAULT_LOCK_STALE_AFTER: Duration = Duration::from_secs(300);

/// Default maximum redirect hops followed during a download.
pub const DEFAULT_DOWNLOAD_MAX_REDIRECTS: usize = 5;

/// Errors produced by [`download_and_verify`] and its lock/hash helpers.
#[derive(Debug, Error)]
pub enum DownloadVerifyError {
    /// Expected SHA-256 digest was not a valid 64-character ASCII hex string.
    #[error("invalid SHA-256 hex digest: `{digest}`")]
    InvalidSha256Hex {
        /// Supplied digest string.
        digest: String,
    },

    /// Downloaded payload digest did not match the expected SHA-256 digest.
    #[error("SHA-256 mismatch: expected {expected}, got {actual}")]
    Sha256Mismatch {
        /// Normalized expected lowercase hex digest.
        expected: String,
        /// Computed lowercase hex digest.
        actual: String,
    },

    /// Response payload exceeded the configured `max_bytes` ceiling.
    #[error("download exceeded {max_bytes} byte limit (got at least {actual_bytes} bytes)")]
    TooLarge {
        /// Configured hard byte limit.
        max_bytes: usize,
        /// Observed byte count (header or streamed bytes).
        actual_bytes: usize,
    },

    /// Another process/task currently holds the sibling `.fetch.lock` guard.
    #[error("download lock is busy: {}", path.display())]
    LockBusy {
        /// Lock file path.
        path: PathBuf,
    },

    /// Neither a primary URL nor any mirror URL was supplied.
    #[error("no download URLs configured")]
    NoSources,

    /// Every configured primary/mirror URL failed.
    #[error("all download sources failed: {summary}")]
    AllSourcesFailed {
        /// Compact summary of per-source errors.
        summary: String,
    },

    /// Candidate URL failed SSRF validation before fetching.
    #[error("download URL blocked by SSRF policy: {0}")]
    Ssrf(String),

    /// HTTP fetch or transport error.
    #[error("download fetch failed: {0}")]
    Fetch(#[from] BeastError),

    /// Filesystem I/O error.
    #[error("download I/O error: {0}")]
    Io(#[from] io::Error),
}

/// Parameters controlling [`download_and_verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadSpec {
    /// Primary `http://` or `https://` download URL.
    pub url: String,
    /// Optional ordered mirror URLs tried if the primary source fails.
    pub mirrors: Vec<String>,
    /// Final destination file path updated atomically after verification.
    pub dest: PathBuf,
    /// Optional expected SHA-256 hex digest (64 ASCII hex chars, case-insensitive).
    pub expected_sha256: Option<String>,
    /// Hard maximum response size in bytes.
    pub max_bytes: usize,
    /// Per-source timeout in milliseconds.
    pub timeout_ms: u64,
    /// Optional previously stored `ETag` sent as `If-None-Match`.
    pub etag: Option<String>,
    /// Optional stale threshold for reclaiming an orphaned `.fetch.lock`.
    pub lock_stale_after: Option<Duration>,
    /// Maximum manual redirect hops followed per source.
    pub max_redirects: usize,
}

impl DownloadSpec {
    /// Constructs a [`DownloadSpec`] with conservative defaults for `url` and `dest`.
    #[must_use]
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            mirrors: Vec::new(),
            dest: dest.into(),
            expected_sha256: None,
            max_bytes: DEFAULT_MAX_DOWNLOAD_BYTES,
            timeout_ms: DEFAULT_DOWNLOAD_TIMEOUT_MS,
            etag: None,
            lock_stale_after: Some(DEFAULT_LOCK_STALE_AFTER),
            max_redirects: DEFAULT_DOWNLOAD_MAX_REDIRECTS,
        }
    }

    /// Sets the expected 64-character SHA-256 hex digest.
    #[must_use]
    pub fn with_expected_sha256(mut self, sha256: impl Into<String>) -> Self {
        self.expected_sha256 = Some(sha256.into());
        self
    }

    /// Sets ordered fallback mirror URLs.
    #[must_use]
    pub fn with_mirrors(mut self, mirrors: Vec<String>) -> Self {
        self.mirrors = mirrors;
        self
    }

    /// Sets the hard maximum payload size in bytes.
    #[must_use]
    pub fn with_max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Sets the optional `ETag` sent as `If-None-Match`.
    #[must_use]
    pub fn with_etag(mut self, etag: impl Into<String>) -> Self {
        self.etag = Some(etag.into());
        self
    }

    /// Sets the stale lock reclamation age (`None` disables stale lock removal).
    #[must_use]
    pub fn with_lock_stale_after(mut self, stale_after: Option<Duration>) -> Self {
        self.lock_stale_after = stale_after;
        self
    }
}

/// Result status returned by [`download_and_verify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    /// New payload was downloaded, verified, and atomically swapped into `dest`.
    Downloaded,
    /// Server replied `304 Not Modified` and the existing destination file was retained.
    NotModified,
}

/// Outcome metadata returned by [`download_and_verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadOutcome {
    /// Whether new bytes were written or the existing file matched `If-None-Match`.
    pub status: DownloadStatus,
    /// Winning primary or mirror URL.
    pub source_url: String,
    /// Destination path.
    pub dest: PathBuf,
    /// Bytes written on [`DownloadStatus::Downloaded`], or `0` on [`DownloadStatus::NotModified`].
    pub bytes_written: usize,
    /// Computed (lowercase) SHA-256 hex digest when downloaded or verified on disk.
    pub sha256: Option<String>,
    /// Response `ETag` header (or prior ETag on `304` when absent in response).
    pub etag: Option<String>,
    /// Number of candidate sources attempted (1-based).
    pub attempts: usize,
}

/// Advisory exclusive `.fetch.lock` file guard removed automatically on drop.
#[derive(Debug)]
pub struct FetchLockGuard {
    path: PathBuf,
}

impl FetchLockGuard {
    /// Acquires an exclusive sibling `.fetch.lock` for `dest`.
    ///
    /// Creates parent directories if missing. If the lock already exists and
    /// `stale_after` is `Some(d)` with a lock mtime strictly older than `d`,
    /// removes the stale lock and retries acquisition once.
    ///
    /// # Errors
    ///
    /// Returns [`DownloadVerifyError::LockBusy`] if held, or [`DownloadVerifyError::Io`]
    /// on unexpected filesystem errors.
    pub fn acquire(
        dest: &Path,
        stale_after: Option<Duration>,
    ) -> std::result::Result<Self, DownloadVerifyError> {
        let lock_path = lock_path_for(dest);
        let parent = parent_dir_for(&lock_path);
        fs::create_dir_all(parent)?;

        for attempt in 0..2 {
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock_path)
            {
                Ok(mut file) => {
                    let _ = writeln!(file, "pid={}", std::process::id());
                    let _ = file.flush();
                    return Ok(Self { path: lock_path });
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    if attempt == 0
                        && let Some(max_age) = stale_after
                        && is_lock_stale(&lock_path, max_age)
                    {
                        let _ = fs::remove_file(&lock_path);
                        continue;
                    }
                    return Err(DownloadVerifyError::LockBusy { path: lock_path });
                }
                Err(err) => return Err(DownloadVerifyError::Io(err)),
            }
        }

        Err(DownloadVerifyError::LockBusy { path: lock_path })
    }

    /// Returns the lock file path held by this guard.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for FetchLockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn parent_dir_for(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn is_lock_stale(path: &Path, max_age: Duration) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .is_ok_and(|age| age > max_age)
}

/// Returns the sibling `.fetch.lock` path for `dest`.
#[must_use]
pub fn lock_path_for(dest: &Path) -> PathBuf {
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download");
    parent_dir_for(dest).join(format!(".{file_name}.fetch.lock"))
}

/// Returns a unique sibling temporary path `<parent>/.<name>.<pid>.<nonce>.tmp`.
#[must_use]
pub fn temp_path_for(dest: &Path, nonce: u64) -> PathBuf {
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download");
    parent_dir_for(dest).join(format!(".{file_name}.{}.{nonce}.tmp", std::process::id()))
}

/// Normalizes and validates a 64-character ASCII hexadecimal SHA-256 digest.
///
/// # Errors
///
/// Returns [`DownloadVerifyError::InvalidSha256Hex`] when `raw` is not 64 hex chars.
pub fn normalize_sha256_hex(raw: &str) -> std::result::Result<String, DownloadVerifyError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DownloadVerifyError::InvalidSha256Hex {
            digest: raw.to_owned(),
        });
    }
    Ok(normalized)
}

/// Computes the SHA-256 hex digest (lowercase) of an in-memory byte slice.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    to_hex_lower(&hasher.finalize())
}

/// Computes the streaming SHA-256 hex digest (lowercase) of a file on disk.
///
/// # Errors
///
/// Returns [`BeastError::Io`] if opening or reading the file fails.
pub fn sha256_file_hex(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(to_hex_lower(&hasher.finalize()))
}

/// Verifies `data` against an expected 64-character SHA-256 hex digest in constant time.
///
/// # Errors
///
/// Returns [`DownloadVerifyError::InvalidSha256Hex`] or [`DownloadVerifyError::Sha256Mismatch`].
pub fn verify_bytes_sha256(
    data: &[u8],
    expected_hex: &str,
) -> std::result::Result<String, DownloadVerifyError> {
    let expected = normalize_sha256_hex(expected_hex)?;
    let actual = sha256_hex(data);
    if !constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        return Err(DownloadVerifyError::Sha256Mismatch { expected, actual });
    }
    Ok(actual)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Downloads `spec.url` (falling back through `spec.mirrors`), enforces `spec.max_bytes`,
/// optionally verifies SHA-256 and `ETag`/`304`, holds a sibling `.fetch.lock` guard,
/// writes to a PID+nonce sibling temp file, and atomically swaps into `spec.dest`.
///
/// # Errors
///
/// Returns a [`DownloadVerifyError`] if the digest syntax is invalid, the lock is busy,
/// no valid URLs are provided, or every source fails SSRF/size/HTTP/hash verification.
pub async fn download_and_verify(
    spec: &DownloadSpec,
    fetcher: &dyn Fetcher,
) -> std::result::Result<DownloadOutcome, DownloadVerifyError> {
    let expected_sha = match &spec.expected_sha256 {
        Some(raw) => Some(normalize_sha256_hex(raw)?),
        None => None,
    };

    let sources = collect_sources(&spec.url, &spec.mirrors);
    if sources.is_empty() {
        return Err(DownloadVerifyError::NoSources);
    }

    let _lock = FetchLockGuard::acquire(&spec.dest, spec.lock_stale_after)?;

    let mut errors: Vec<String> = Vec::with_capacity(sources.len());
    let mut last_err: Option<DownloadVerifyError> = None;

    for (idx, source_url) in sources.iter().enumerate() {
        let attempts = idx + 1;
        match try_download_source(spec, source_url, expected_sha.as_deref(), fetcher).await {
            Ok(mut outcome) => {
                outcome.attempts = attempts;
                return Ok(outcome);
            }
            Err(err) => {
                errors.push(format!("{source_url}: {err}"));
                last_err = Some(err);
            }
        }
    }

    if sources.len() == 1
        && let Some(err) = last_err
    {
        return Err(err);
    }
    Err(DownloadVerifyError::AllSourcesFailed {
        summary: errors.join("; "),
    })
}

async fn try_download_source(
    spec: &DownloadSpec,
    source_url: &str,
    expected_sha: Option<&str>,
    fetcher: &dyn Fetcher,
) -> std::result::Result<DownloadOutcome, DownloadVerifyError> {
    let validated = validate_public_http_url(source_url)
        .map_err(|err| DownloadVerifyError::Ssrf(err.to_string()))?;

    let mut req = FetchRequest::get(validated.as_str());
    req.method = HttpMethod::Get;
    req.allow_binary = true;
    req.allow_fallbacks = false;
    req.solve_challenges = false;
    req.stealthy_headers = false;
    req.max_redirects = spec.max_redirects;
    req.timeout_ms = spec.timeout_ms;
    // Request at most max_bytes + 1 so exact-limit payloads succeed while overflows are detected.
    req.max_bytes = spec.max_bytes.saturating_add(1);

    if let Some(etag) = spec
        .etag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        req.headers
            .push(("If-None-Match".to_string(), etag.to_string()));
    }

    let resp = fetcher.fetch(req).await?;
    let resp_etag = find_header_ci(&resp.headers, "etag");

    if resp.status == 304 {
        if !spec.dest.is_file() {
            return Err(DownloadVerifyError::Fetch(BeastError::HttpStatus(304)));
        }
        let existing_sha = if expected_sha.is_some() {
            let actual = sha256_file_hex(&spec.dest)?;
            if let Some(exp) = expected_sha
                && !constant_time_eq(actual.as_bytes(), exp.as_bytes())
            {
                return Err(DownloadVerifyError::Sha256Mismatch {
                    expected: exp.to_string(),
                    actual,
                });
            }
            Some(actual)
        } else {
            None
        };
        return Ok(DownloadOutcome {
            status: DownloadStatus::NotModified,
            source_url: source_url.to_string(),
            dest: spec.dest.clone(),
            bytes_written: 0,
            sha256: existing_sha,
            etag: resp_etag.or_else(|| spec.etag.clone()),
            attempts: 1,
        });
    }

    if resp.status >= 400 {
        return Err(DownloadVerifyError::Fetch(BeastError::HttpStatus(
            resp.status,
        )));
    }

    if let Some(declared_len) = parse_content_length(&resp.headers)
        && declared_len > spec.max_bytes
    {
        return Err(DownloadVerifyError::TooLarge {
            max_bytes: spec.max_bytes,
            actual_bytes: declared_len,
        });
    }

    if resp.body.len() > spec.max_bytes {
        return Err(DownloadVerifyError::TooLarge {
            max_bytes: spec.max_bytes,
            actual_bytes: resp.body.len(),
        });
    }

    let actual_sha = sha256_hex(&resp.body);
    if let Some(exp) = expected_sha
        && !constant_time_eq(actual_sha.as_bytes(), exp.as_bytes())
    {
        return Err(DownloadVerifyError::Sha256Mismatch {
            expected: exp.to_string(),
            actual: actual_sha,
        });
    }

    write_temp_and_swap(&spec.dest, &resp.body)?;

    Ok(DownloadOutcome {
        status: DownloadStatus::Downloaded,
        source_url: source_url.to_string(),
        dest: spec.dest.clone(),
        bytes_written: resp.body.len(),
        sha256: Some(actual_sha),
        etag: resp_etag,
        attempts: 1,
    })
}

fn write_temp_and_swap(dest: &Path, bytes: &[u8]) -> std::result::Result<(), DownloadVerifyError> {
    let parent = parent_dir_for(dest);
    fs::create_dir_all(parent)?;

    let tmp_path = temp_path_for(dest, next_temp_nonce());
    let write_res = (|| -> std::result::Result<(), DownloadVerifyError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        rename_with_retry(&tmp_path, dest)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    write_res
}

fn collect_sources(primary: &str, mirrors: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in std::iter::once(primary).chain(mirrors.iter().map(String::as_str)) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn find_header_ci(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_content_length(headers: &[(String, String)]) -> Option<usize> {
    find_header_ci(headers, "content-length")?.parse().ok()
}

pub(crate) fn to_hex_lower(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Thin wrapper around the workspace-audited [`sha2::Sha256`] implementation.
pub(crate) struct Sha256(CrateSha256);

impl Sha256 {
    pub(crate) fn new() -> Self {
        Self(CrateSha256::new())
    }

    pub(crate) fn update(&mut self, data: &[u8]) {
        self.0.update(data);
    }

    pub(crate) fn finalize(self) -> [u8; 32] {
        self.0.finalize().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bytes::Bytes;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use crate::traits::FetchResponse;

    fn make_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bs_download_verify_{label}_{}_{}",
            std::process::id(),
            next_temp_nonce()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    enum MockReply {
        Ok {
            status: u16,
            headers: Vec<(String, String)>,
            body: Vec<u8>,
        },
        ErrStatus(u16),
    }

    type RecordedHeaders = Vec<(String, Vec<(String, String)>)>;

    struct MockFetcher {
        responses: HashMap<String, MockReply>,
        seen_headers: Arc<Mutex<RecordedHeaders>>,
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            self.seen_headers
                .lock()
                .unwrap()
                .push((req.url.clone(), req.headers.clone()));
            match self.responses.get(&req.url) {
                Some(MockReply::Ok {
                    status,
                    headers,
                    body,
                }) => {
                    let capped = if body.len() > req.max_bytes {
                        body[..req.max_bytes].to_vec()
                    } else {
                        body.clone()
                    };
                    Ok(FetchResponse {
                        url: req.url,
                        status: *status,
                        content_type: "application/octet-stream".to_string(),
                        charset: None,
                        headers: headers.clone(),
                        body: Bytes::from(capped),
                        title: None,
                        text: None,
                        elapsed_ms: 1,
                    })
                }
                Some(MockReply::ErrStatus(status)) => Err(BeastError::HttpStatus(*status)),
                None => Err(BeastError::HttpStatus(404)),
            }
        }
    }

    #[test]
    fn sha256_vectors_and_constant_time_verify() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"hello world"),
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
        assert!(
            verify_bytes_sha256(
                b"abc",
                "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
            )
            .is_ok()
        );
        assert!(matches!(
            verify_bytes_sha256(b"abc", &"0".repeat(64)),
            Err(DownloadVerifyError::Sha256Mismatch { .. })
        ));
        assert!(matches!(
            verify_bytes_sha256(b"abc", "short"),
            Err(DownloadVerifyError::InvalidSha256Hex { .. })
        ));
    }

    #[test]
    fn lock_guard_prevents_concurrent_acquire_and_cleans_up_on_drop() {
        let dir = make_temp_dir("lock");
        let dest = dir.join("pack.bin");
        let lock_path = lock_path_for(&dest);

        {
            let guard = FetchLockGuard::acquire(&dest, None).expect("first lock succeeds");
            assert!(lock_path.exists());
            assert_eq!(guard.path(), lock_path.as_path());
            let busy = FetchLockGuard::acquire(&dest, None).expect_err("second lock must fail");
            assert!(matches!(busy, DownloadVerifyError::LockBusy { .. }));
        }
        assert!(!lock_path.exists(), "lock removed on drop");

        // Temp path uses PID and monotonic nonce.
        let t1 = temp_path_for(&dest, next_temp_nonce());
        let t2 = temp_path_for(&dest, next_temp_nonce());
        assert_ne!(t1, t2);
        let pid_str = format!(".{}.", std::process::id());
        assert!(t1.file_name().unwrap().to_string_lossy().contains(&pid_str));

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_verifies_sha256_swaps_atomically_and_falls_back_to_mirror() {
        let dir = make_temp_dir("mirror");
        let dest = dir.join("sub").join("data.bin");
        let payload = b"hello world".to_vec();
        let expected = sha256_hex(&payload);

        let mut responses = HashMap::new();
        responses.insert(
            "https://primary.example/data.bin".to_string(),
            MockReply::ErrStatus(503),
        );
        responses.insert(
            "https://mirror.example/data.bin".to_string(),
            MockReply::Ok {
                status: 200,
                headers: vec![("ETag".to_string(), "\"v1\"".to_string())],
                body: payload.clone(),
            },
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let fetcher = MockFetcher {
            responses,
            seen_headers: Arc::clone(&seen),
        };

        let spec = DownloadSpec::new("https://primary.example/data.bin", &dest)
            .with_mirrors(vec!["https://mirror.example/data.bin".to_string()])
            .with_expected_sha256(&expected)
            .with_max_bytes(payload.len());

        let outcome = download_and_verify(&spec, &fetcher)
            .await
            .expect("mirror succeeds");
        assert_eq!(outcome.status, DownloadStatus::Downloaded);
        assert_eq!(outcome.source_url, "https://mirror.example/data.bin");
        assert_eq!(outcome.bytes_written, payload.len());
        assert_eq!(outcome.sha256.as_deref(), Some(expected.as_str()));
        assert_eq!(outcome.etag.as_deref(), Some("\"v1\""));
        assert_eq!(outcome.attempts, 2);
        assert_eq!(fs::read(&dest).unwrap(), payload);
        assert!(!lock_path_for(&dest).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_rejects_oversized_ssrf_and_sha_mismatch_without_corrupting_dest() {
        let dir = make_temp_dir("guards");
        let dest = dir.join("keep.bin");
        fs::write(&dest, b"original").unwrap();

        let mut responses = HashMap::new();
        responses.insert(
            "https://cdn.example/big.bin".to_string(),
            MockReply::Ok {
                status: 200,
                headers: vec![],
                body: vec![b'x'; 32],
            },
        );
        responses.insert(
            "https://cdn.example/bad-sha.bin".to_string(),
            MockReply::Ok {
                status: 200,
                headers: vec![],
                body: b"tampered".to_vec(),
            },
        );
        let fetcher = MockFetcher {
            responses,
            seen_headers: Arc::new(Mutex::new(Vec::new())),
        };

        let big_spec = DownloadSpec::new("https://cdn.example/big.bin", &dest).with_max_bytes(16);
        let err = download_and_verify(&big_spec, &fetcher).await.unwrap_err();
        assert!(matches!(err, DownloadVerifyError::TooLarge { .. }));
        assert_eq!(fs::read(&dest).unwrap(), b"original");

        let bad_sha = DownloadSpec::new("https://cdn.example/bad-sha.bin", &dest)
            .with_expected_sha256(sha256_hex(b"expected"));
        let err = download_and_verify(&bad_sha, &fetcher).await.unwrap_err();
        assert!(matches!(err, DownloadVerifyError::Sha256Mismatch { .. }));
        assert_eq!(fs::read(&dest).unwrap(), b"original");

        let ssrf_spec = DownloadSpec::new("http://168.63.129.16/secret", &dest);
        let err = download_and_verify(&ssrf_spec, &fetcher).await.unwrap_err();
        assert!(matches!(err, DownloadVerifyError::Ssrf(_)));
        assert_eq!(fs::read(&dest).unwrap(), b"original");
        assert!(!lock_path_for(&dest).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_sends_etag_and_handles_304_not_modified() {
        let dir = make_temp_dir("etag");
        let dest = dir.join("pack.bin");
        let payload = b"cached-content".to_vec();
        fs::write(&dest, &payload).unwrap();

        let mut responses = HashMap::new();
        responses.insert(
            "https://cdn.example/pack.bin".to_string(),
            MockReply::Ok {
                status: 304,
                headers: vec![("ETag".to_string(), "\"v2\"".to_string())],
                body: vec![],
            },
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let fetcher = MockFetcher {
            responses,
            seen_headers: Arc::clone(&seen),
        };

        let spec = DownloadSpec::new("https://cdn.example/pack.bin", &dest)
            .with_etag("\"v2\"")
            .with_expected_sha256(sha256_hex(&payload));
        let outcome = download_and_verify(&spec, &fetcher)
            .await
            .expect("304 succeeds");
        assert_eq!(outcome.status, DownloadStatus::NotModified);
        assert_eq!(outcome.bytes_written, 0);
        assert_eq!(outcome.etag.as_deref(), Some("\"v2\""));
        assert_eq!(fs::read(&dest).unwrap(), payload);

        let recorded = seen.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert!(
            recorded[0]
                .1
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("if-none-match") && v == "\"v2\"")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
