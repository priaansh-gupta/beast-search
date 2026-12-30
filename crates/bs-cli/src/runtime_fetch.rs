#![forbid(unsafe_code)]
//! Safe-Rust runtime asset fetcher with unified platform caching, strict SHA-256
//! verification, atomic pointer swaps, `BS_OFFLINE` gating, and real `ed25519-dalek`
//! 3.0 detached manifest signature verification.
//!
//! Reuses [`bs_core::download_verify`] (SSRF-safe `Fetcher`, streaming byte cap,
//! FIPS 180-4 SHA-256, sibling `.fetch.lock`, PID+nonce temp file, and retried
//! atomic rename), [`bs_core::paths`], [`bs_core::local_runtime`], and
//! [`bs_core::fs_atomic`].

use std::fmt;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use bs_core::download_verify::{
    DownloadSpec, DownloadVerifyError, download_and_verify, normalize_sha256_hex, sha256_file_hex,
};
use bs_core::error::{BeastError, Result};
use bs_core::fs_atomic::atomic_write_utf8;
use bs_core::local_runtime::{
    COMPACT_EXTRACT_ASSET_NAME, COMPACT_EXTRACT_LEGACY_NAME, CURRENT_POINTER_FILENAME,
};
use bs_core::traits::Fetcher;
use ed25519_dalek::{
    PUBLIC_KEY_LENGTH, SIGNATURE_LENGTH, Signature, SignatureError, Verifier, VerifyingKey,
};
use serde::{Deserialize, Serialize};

/// Quiet stderr notice emitted when interactive runtime asset fetching begins.
pub const RUNTIME_FETCH_NOTICE: &str = "Fetching local runtime assets (~30 MB)...";

/// Filename of the atomically swapped active asset pointer inside `models/<asset>/`.
pub const CURRENT_POINTER_FILE: &str = CURRENT_POINTER_FILENAME;

/// Default maximum size accepted per runtime asset download (64 MiB).
pub const DEFAULT_ASSET_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Default maximum size accepted for a runtime asset manifest (256 KiB).
pub const DEFAULT_MANIFEST_MAX_BYTES: usize = 256 * 1024;

/// Length in bytes of an Ed25519 public verifying key.
pub const ED25519_PUBLIC_KEY_LEN: usize = PUBLIC_KEY_LENGTH;

/// Length in bytes of a detached Ed25519 signature.
pub const ED25519_SIGNATURE_LEN: usize = SIGNATURE_LENGTH;

/// Optional pinned Ed25519 public verifying key hex for runtime manifests.
///
/// When `None`, detached verification fails closed unless a caller supplies an
/// explicit [`Ed25519ManifestVerifier`] or `RuntimeFetchOptions::trusted_public_key`.
pub const PINNED_MANIFEST_PUBLIC_KEY_HEX: Option<&str> = None;

/// Verifier contract for detached cryptographic signatures over runtime manifests.
///
/// Implementors verify `signature` over the exact raw `manifest_bytes`.
pub trait ManifestVerifier: Send + Sync {
    /// Verifies `signature` against `manifest_bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if the signature is missing, malformed, or invalid.
    fn verify(&self, manifest_bytes: &[u8], signature: &[u8]) -> Result<()>;
}

/// Real detached Ed25519 [`ManifestVerifier`] backed by `ed25519-dalek` 3.0.
///
/// Rejects weak/small-order public keys, malformed or wrong-length signatures,
/// tampered manifests, and signatures produced by unknown keys.
#[derive(Clone, Copy)]
pub struct Ed25519ManifestVerifier {
    verifying_key: VerifyingKey,
}

impl fmt::Debug for Ed25519ManifestVerifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ed25519ManifestVerifier")
            .field_with("verifying_key", |fmt| {
                let bytes = self.verifying_key.to_bytes();
                let (head, _) = bytes.split_at(4);
                write!(
                    fmt,
                    "ed25519:{:02x}{:02x}{:02x}{:02x}...[REDACTED]",
                    head[0], head[1], head[2], head[3]
                )
            })
            .finish()
    }
}

impl Ed25519ManifestVerifier {
    /// Constructs a verifier from a raw 32-byte Ed25519 public key.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if the key is invalid or weak/small-order.
    pub fn from_public_key_bytes(bytes: &[u8; ED25519_PUBLIC_KEY_LEN]) -> Result<Self> {
        let verifying_key = VerifyingKey::from_bytes(bytes)
            .map_err(|e| BeastError::Config(format!("invalid Ed25519 public key: {e}")))?;
        if verifying_key.is_weak() {
            return Err(BeastError::Config(
                "rejected weak/small-order Ed25519 verifying key".into(),
            ));
        }
        Ok(Self { verifying_key })
    }

    /// Constructs a verifier from a 64-character hex-encoded Ed25519 public key.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if hex decoding fails or the key is weak/invalid.
    pub fn from_public_key_hex(hex: &str) -> Result<Self> {
        let bytes = decode_hex_32(hex)?;
        Self::from_public_key_bytes(&bytes)
    }

    /// Returns the underlying [`VerifyingKey`].
    #[must_use]
    pub const fn verifying_key(&self) -> &VerifyingKey {
        &self.verifying_key
    }
}

impl Verifier<Signature> for Ed25519ManifestVerifier {
    fn verify(
        &self,
        message: &[u8],
        signature: &Signature,
    ) -> std::result::Result<(), SignatureError> {
        self.verifying_key.verify_strict(message, signature)
    }
}

impl ManifestVerifier for Ed25519ManifestVerifier {
    fn verify(&self, manifest_bytes: &[u8], signature: &[u8]) -> Result<()> {
        if signature.len() != ED25519_SIGNATURE_LEN {
            return Err(BeastError::Config(format!(
                "invalid Ed25519 signature length: expected {ED25519_SIGNATURE_LEN} bytes, got {}",
                signature.len()
            )));
        }
        let sig = Signature::from_slice(signature)
            .map_err(|e| BeastError::Config(format!("malformed Ed25519 signature: {e}")))?;
        if self.verifying_key.is_weak() {
            return Err(BeastError::Config(
                "rejected weak/small-order Ed25519 verifying key".into(),
            ));
        }
        Verifier::verify(self, manifest_bytes, &sig)
            .map_err(|e| BeastError::Config(format!("Ed25519 manifest signature rejected: {e}")))
    }
}

/// Verifies a detached Ed25519 signature over `manifest_bytes` using a raw 32-byte key.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if the key is invalid/weak or verification fails.
pub fn verify_ed25519_detached(
    public_key: &[u8; ED25519_PUBLIC_KEY_LEN],
    manifest_bytes: &[u8],
    signature: &[u8],
) -> Result<()> {
    let verifier = Ed25519ManifestVerifier::from_public_key_bytes(public_key)?;
    ManifestVerifier::verify(&verifier, manifest_bytes, signature)
}

/// Validates detached manifest signature policy before trusting manifest entries.
///
/// When `require_signature` is `true` or `signature` is `Some(_)`, a configured
/// [`ManifestVerifier`] (or [`PINNED_MANIFEST_PUBLIC_KEY_HEX`]) must verify the
/// raw manifest bytes with `ed25519-dalek`. If no trusted key is configured,
/// this function fails closed so unverified or unknown-key manifests are rejected.
///
/// # Errors
///
/// Returns [`BeastError::Config`] when verification is required and fails or no
/// trusted Ed25519 verifying key is configured.
pub fn verify_manifest_signature(
    manifest_bytes: &[u8],
    signature: Option<&[u8]>,
    require_signature: bool,
    verifier: Option<&dyn ManifestVerifier>,
) -> Result<()> {
    if !require_signature && signature.is_none() {
        return Ok(());
    }
    let sig_bytes = signature.ok_or_else(|| {
        BeastError::Config("manifest signature is required but was not provided".into())
    })?;
    if let Some(active_verifier) = verifier {
        return active_verifier.verify(manifest_bytes, sig_bytes);
    }
    let pinned_hex = PINNED_MANIFEST_PUBLIC_KEY_HEX.ok_or_else(|| {
        BeastError::Config(
            "detached manifest signature verification failed: no trusted Ed25519 verifying key is configured"
                .into(),
        )
    })?;
    let pinned = Ed25519ManifestVerifier::from_public_key_hex(pinned_hex)?;
    ManifestVerifier::verify(&pinned, manifest_bytes, sig_bytes)
}

/// Single asset entry declared in a [`RuntimeManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeAssetEntry {
    /// Logical asset identifier (used as directory name under `models/`).
    pub name: String,
    /// Target filename stored inside `models/<name>/<sha256>/`.
    pub filename: String,
    /// Primary `http://` or `https://` download URL.
    pub url: String,
    /// Optional fallback mirror URLs.
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// Expected 64-character SHA-256 hex digest.
    pub sha256: String,
    /// Optional per-asset hard byte cap overriding [`DEFAULT_ASSET_MAX_BYTES`].
    #[serde(default)]
    pub max_bytes: Option<usize>,
}

/// Manifest describing downloadable runtime assets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeManifest {
    /// Manifest or release version string.
    pub version: String,
    /// Ordered list of assets described by this manifest.
    pub assets: Vec<RuntimeAssetEntry>,
}

/// Pointer stored atomically at `models/<asset>/current.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrentAssetPointer {
    /// Logical asset identifier.
    pub asset: String,
    /// Manifest version associated with this active asset.
    pub version: String,
    /// Verified lowercase 64-character SHA-256 digest.
    pub sha256: String,
    /// Verified filename inside the digest directory.
    pub filename: String,
    /// Full path to the active verified file.
    pub path: PathBuf,
    /// Winning download URL that produced this asset.
    pub source_url: String,
    /// Optional `ETag` returned by the origin server.
    #[serde(default)]
    pub etag: Option<String>,
}

/// Options controlling runtime asset fetching and notice suppression.
///
/// Implements redacted [`fmt::Debug`] via Rust `1.101` `DebugStruct::field_with`
/// so configured key bytes are never emitted verbatim in debug output.
#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeFetchOptions {
    /// Root cache directory holding `<asset>/<sha256>/` subdirectories.
    pub models_dir: PathBuf,
    /// Explicit `--no-fetch-runtime` opt-out flag.
    pub no_fetch_runtime: bool,
    /// Explicit `--offline` flag.
    pub offline: bool,
    /// Suppress stderr notice when `--quiet` is active.
    pub quiet: bool,
    /// Suppress stderr notice when `--json` output mode is active.
    pub as_json: bool,
    /// Require detached Ed25519 signature verification before trusting a manifest.
    pub require_signature: bool,
    /// Optional pinned Ed25519 verifying key used when no explicit verifier trait object is passed.
    pub trusted_public_key: Option<[u8; ED25519_PUBLIC_KEY_LEN]>,
    /// Default hard byte cap for asset downloads.
    pub max_bytes: usize,
}

impl fmt::Debug for RuntimeFetchOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeFetchOptions")
            .field("models_dir", &self.models_dir)
            .field("no_fetch_runtime", &self.no_fetch_runtime)
            .field("offline", &self.offline)
            .field("quiet", &self.quiet)
            .field("as_json", &self.as_json)
            .field("require_signature", &self.require_signature)
            .field_with("trusted_public_key", |fmt| match &self.trusted_public_key {
                Some(key) => {
                    let (head, _) = key.split_at(4);
                    write!(
                        fmt,
                        "Some(ed25519:{:02x}{:02x}{:02x}{:02x}...[REDACTED])",
                        head[0], head[1], head[2], head[3]
                    )
                }
                None => fmt.write_str("None"),
            })
            .field("max_bytes", &self.max_bytes)
            .finish()
    }
}

impl Default for RuntimeFetchOptions {
    fn default() -> Self {
        Self {
            models_dir: resolve_models_cache_dir(),
            no_fetch_runtime: false,
            offline: false,
            quiet: false,
            as_json: false,
            require_signature: false,
            trusted_public_key: None,
            max_bytes: DEFAULT_ASSET_MAX_BYTES,
        }
    }
}

/// Returns `true` if remote fetching is enabled for `asset`.
///
/// `compact-extract` (`compact_extract`) is disabled and always skipped cleanly so
/// `bs` uses deterministic extraction fallback and keeps `compact_extract_ready = false`.
#[must_use]
pub fn is_asset_fetch_enabled(asset: &str) -> bool {
    let trimmed = asset.trim();
    !trimmed.eq_ignore_ascii_case(COMPACT_EXTRACT_ASSET_NAME)
        && !trimmed.eq_ignore_ascii_case(COMPACT_EXTRACT_LEGACY_NAME)
}

/// Resolves the canonical platform cache directory for local runtime assets
/// via [`bs_core::paths::default_models_dir`].
#[must_use]
pub fn resolve_models_cache_dir() -> PathBuf {
    bs_core::paths::default_models_dir()
}

/// Pure, env-free cache path resolver delegating to [`bs_core::paths::resolve_models_dir_from`].
#[must_use]
pub fn resolve_models_cache_dir_from(
    target_os: &str,
    bs_cache_dir: Option<&str>,
    xdg_cache_home: Option<&str>,
    local_app_data: Option<&str>,
    home: Option<&str>,
) -> PathBuf {
    bs_core::paths::resolve_models_dir_from(
        target_os,
        bs_cache_dir,
        xdg_cache_home,
        local_app_data,
        home,
    )
}

/// Parses standard truthy environment values (`1`, `true`, `yes`, `on`, case-insensitive).
#[must_use]
pub fn is_truthy_env(value: Option<&str>) -> bool {
    non_empty(value).is_some_and(|v| {
        v.eq_ignore_ascii_case("1")
            || v.eq_ignore_ascii_case("true")
            || v.eq_ignore_ascii_case("yes")
            || v.eq_ignore_ascii_case("on")
    })
}

/// Returns `true` when runtime asset fetching must be skipped.
///
/// Honors `--no-fetch-runtime`, `--offline`, truthy `BS_OFFLINE`, and truthy `CI`.
#[must_use]
pub fn should_skip_runtime_fetch_with_env(
    no_fetch_runtime: bool,
    offline: bool,
    bs_offline_env: Option<&str>,
    ci_env: Option<&str>,
) -> bool {
    no_fetch_runtime || offline || is_truthy_env(bs_offline_env) || is_truthy_env(ci_env)
}

/// Returns `true` when runtime asset fetching must be skipped (without `BS_OFFLINE`).
#[must_use]
pub fn should_skip_runtime_fetch(
    no_fetch_runtime: bool,
    offline: bool,
    ci_env: Option<&str>,
) -> bool {
    should_skip_runtime_fetch_with_env(no_fetch_runtime, offline, None, ci_env)
}

/// Returns `true` when the quiet stderr fetch notice should be printed.
///
/// Suppressed on `--quiet`, `--json`, truthy `BS_OFFLINE`, truthy `CI`, or non-TTY stderr.
#[must_use]
pub fn should_emit_fetch_notice_with_env(
    quiet: bool,
    as_json: bool,
    bs_offline_env: Option<&str>,
    ci_env: Option<&str>,
    stderr_is_tty: bool,
) -> bool {
    !quiet && !as_json && !is_truthy_env(bs_offline_env) && !is_truthy_env(ci_env) && stderr_is_tty
}

/// Returns `true` when the quiet stderr fetch notice should be printed (without `BS_OFFLINE`).
#[must_use]
pub fn should_emit_fetch_notice(
    quiet: bool,
    as_json: bool,
    ci_env: Option<&str>,
    stderr_is_tty: bool,
) -> bool {
    should_emit_fetch_notice_with_env(quiet, as_json, None, ci_env, stderr_is_tty)
}

/// Emits [`RUNTIME_FETCH_NOTICE`] to `stderr` unless suppressed by flags, `BS_OFFLINE`,
/// `CI`, or non-TTY.
pub fn print_fetch_notice(quiet: bool, as_json: bool) {
    let bs_offline_env = std::env::var("BS_OFFLINE").ok();
    let ci_env = std::env::var("CI").ok();
    if should_emit_fetch_notice_with_env(
        quiet,
        as_json,
        bs_offline_env.as_deref(),
        ci_env.as_deref(),
        std::io::stderr().is_terminal(),
    ) {
        eprintln!("{RUNTIME_FETCH_NOTICE}");
    }
}

/// Returns `models/<asset>` after rejecting path-traversal segments.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `asset` is empty or contains invalid path characters.
pub fn asset_root_dir(models_dir: &Path, asset: &str) -> Result<PathBuf> {
    let clean = validate_segment("asset", asset)?;
    Ok(models_dir.join(clean))
}

/// Returns `models/<asset>/<sha256>` after validating both the asset name and digest.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `asset` or `sha256` is invalid.
pub fn asset_version_dir(models_dir: &Path, asset: &str, sha256: &str) -> Result<PathBuf> {
    let root = asset_root_dir(models_dir, asset)?;
    let digest = normalize_sha256_hex(sha256).map_err(map_verify_err)?;
    Ok(root.join(digest))
}

/// Returns `models/<asset>/current.json`.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `asset` is invalid.
pub fn current_pointer_path(models_dir: &Path, asset: &str) -> Result<PathBuf> {
    Ok(asset_root_dir(models_dir, asset)?.join(CURRENT_POINTER_FILE))
}

/// Atomically writes `models/<asset>/current.json` via PID+nonce temp file and retried rename.
///
/// # Errors
///
/// Returns [`BeastError::Config`] on invalid asset/digest/filename, or I/O error on write failure.
pub fn write_current_pointer(models_dir: &Path, pointer: &CurrentAssetPointer) -> Result<PathBuf> {
    let _ = validate_segment("asset", &pointer.asset)?;
    let _ = validate_segment("filename", &pointer.filename)?;
    let normalized_sha = normalize_sha256_hex(&pointer.sha256).map_err(map_verify_err)?;

    let mut normalized = pointer.clone();
    normalized.sha256 = normalized_sha;

    let pointer_path = current_pointer_path(models_dir, &normalized.asset)?;
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| BeastError::Config(format!("failed to serialize asset pointer: {e}")))?;
    atomic_write_utf8(&pointer_path, &format!("{json}\n"))?;
    Ok(pointer_path)
}

/// Reads `models/<asset>/current.json` if present.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if the asset name is invalid or JSON is malformed,
/// or [`BeastError::Io`] on unexpected read errors.
pub fn read_current_pointer(models_dir: &Path, asset: &str) -> Result<Option<CurrentAssetPointer>> {
    let path = current_pointer_path(models_dir, asset)?;
    let raw = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(err)
            if matches!(
                err.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(err) => return Err(err.into()),
    };
    let parsed: CurrentAssetPointer = serde_json::from_str(&raw).map_err(|e| {
        BeastError::Config(format!("invalid asset pointer '{}': {e}", path.display()))
    })?;
    Ok(Some(parsed))
}

/// Downloads, verifies (SHA-256 + byte cap + SSRF guard + `.fetch.lock`), and activates
/// a single runtime asset by atomically swapping `models/<asset>/current.json`.
///
/// Refuses disabled assets such as `compact-extract`.
/// If `models/<asset>/<sha256>/<filename>` already exists with a matching SHA-256 digest,
/// it is reused without issuing a network request and `current.json` is atomically refreshed.
///
/// # Errors
///
/// Returns [`BeastError`] if the asset is disabled, validation/download/verification fails,
/// or atomic activation fails.
pub async fn fetch_runtime_asset(
    entry: &RuntimeAssetEntry,
    version: &str,
    models_dir: &Path,
    default_max_bytes: usize,
    fetcher: &dyn Fetcher,
) -> Result<CurrentAssetPointer> {
    let asset = validate_segment("asset", &entry.name)?;
    if !is_asset_fetch_enabled(asset) {
        return Err(BeastError::Config(format!(
            "runtime asset '{asset}' is disabled; using deterministic fallback"
        )));
    }
    let filename = validate_segment("filename", &entry.filename)?;
    let expected_sha = normalize_sha256_hex(&entry.sha256).map_err(map_verify_err)?;

    let version_dir = asset_version_dir(models_dir, asset, &expected_sha)?;
    let dest_file = version_dir.join(filename);

    if dest_file.is_file() {
        let on_disk_sha = sha256_file_hex(&dest_file)?;
        if on_disk_sha == expected_sha {
            let pointer = CurrentAssetPointer {
                asset: asset.to_string(),
                version: version.to_string(),
                sha256: expected_sha,
                filename: filename.to_string(),
                path: dest_file,
                source_url: entry.url.clone(),
                etag: None,
            };
            write_current_pointer(models_dir, &pointer)?;
            return Ok(pointer);
        }
    }

    let max_bytes = entry.max_bytes.unwrap_or(default_max_bytes);
    let spec = DownloadSpec::new(&entry.url, &dest_file)
        .with_mirrors(entry.mirrors.clone())
        .with_expected_sha256(&expected_sha)
        .with_max_bytes(max_bytes);

    let outcome = download_and_verify(&spec, fetcher)
        .await
        .map_err(map_verify_err)?;

    let pointer = CurrentAssetPointer {
        asset: asset.to_string(),
        version: version.to_string(),
        sha256: outcome.sha256.unwrap_or(expected_sha),
        filename: filename.to_string(),
        path: outcome.dest,
        source_url: outcome.source_url,
        etag: outcome.etag,
    };
    write_current_pointer(models_dir, &pointer)?;
    Ok(pointer)
}

/// Verifies a raw runtime manifest and fetches all enabled declared assets unless skipped.
///
/// Honors `BS_OFFLINE`, `CI`, `--offline`, and `--no-fetch-runtime` before issuing any
/// signature checks, stderr notices, or network calls. Skips `compact-extract` cleanly
/// so `compact_extract_ready` stays honestly `false`.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if signature verification fails, the manifest is
/// malformed, or any enabled asset fails download/SHA-256 verification.
pub async fn fetch_manifest_assets(
    manifest_bytes: &[u8],
    signature: Option<&[u8]>,
    verifier: Option<&dyn ManifestVerifier>,
    opts: &RuntimeFetchOptions,
    fetcher: &dyn Fetcher,
) -> Result<Vec<CurrentAssetPointer>> {
    let bs_offline_env = std::env::var("BS_OFFLINE").ok();
    let ci_env = std::env::var("CI").ok();
    fetch_manifest_assets_with_env(
        manifest_bytes,
        signature,
        verifier,
        opts,
        fetcher,
        bs_offline_env.as_deref(),
        ci_env.as_deref(),
    )
    .await
}

/// Env-injected variant of [`fetch_manifest_assets`] for deterministic offline testing
/// without mutating process environment variables.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if signature verification fails, the manifest is
/// malformed, or any enabled asset fails download/SHA-256 verification.
pub async fn fetch_manifest_assets_with_env(
    manifest_bytes: &[u8],
    signature: Option<&[u8]>,
    verifier: Option<&dyn ManifestVerifier>,
    opts: &RuntimeFetchOptions,
    fetcher: &dyn Fetcher,
    bs_offline_env: Option<&str>,
    ci_env: Option<&str>,
) -> Result<Vec<CurrentAssetPointer>> {
    if should_skip_runtime_fetch_with_env(
        opts.no_fetch_runtime,
        opts.offline,
        bs_offline_env,
        ci_env,
    ) {
        return Ok(Vec::new());
    }

    let options_verifier = match (verifier, &opts.trusted_public_key) {
        (None, Some(key)) => Some(Ed25519ManifestVerifier::from_public_key_bytes(key)?),
        _ => None,
    };
    let effective_verifier: Option<&dyn ManifestVerifier> = verifier.or_else(|| {
        options_verifier
            .as_ref()
            .map(|v| v as &dyn ManifestVerifier)
    });

    verify_manifest_signature(
        manifest_bytes,
        signature,
        opts.require_signature,
        effective_verifier,
    )?;

    let manifest: RuntimeManifest = serde_json::from_slice(manifest_bytes)
        .map_err(|e| BeastError::Config(format!("invalid runtime manifest JSON: {e}")))?;

    let enabled_entries: Vec<&RuntimeAssetEntry> = manifest
        .assets
        .iter()
        .filter(|entry| is_asset_fetch_enabled(&entry.name))
        .collect();

    if enabled_entries.is_empty() {
        return Ok(Vec::new());
    }

    if should_emit_fetch_notice_with_env(
        opts.quiet,
        opts.as_json,
        bs_offline_env,
        ci_env,
        std::io::stderr().is_terminal(),
    ) {
        eprintln!("{RUNTIME_FETCH_NOTICE}");
    }

    let mut pointers = Vec::with_capacity(enabled_entries.len());
    for entry in enabled_entries {
        let pointer = fetch_runtime_asset(
            entry,
            &manifest.version,
            &opts.models_dir,
            opts.max_bytes,
            fetcher,
        )
        .await?;
        pointers.push(pointer);
    }
    Ok(pointers)
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

fn decode_hex_32(hex: &str) -> Result<[u8; ED25519_PUBLIC_KEY_LEN]> {
    let trimmed = hex.trim();
    if trimmed.len() != ED25519_PUBLIC_KEY_LEN * 2 {
        return Err(BeastError::Config(format!(
            "invalid Ed25519 public key hex length: expected {}, got {}",
            ED25519_PUBLIC_KEY_LEN * 2,
            trimmed.len()
        )));
    }
    let mut out = [0u8; ED25519_PUBLIC_KEY_LEN];
    let bytes = trimmed.as_bytes();
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(BeastError::Config(format!(
            "invalid hex character '{b:#x}' in Ed25519 public key"
        ))),
    }
}

fn validate_segment<'a>(kind: &str, raw: &'a str) -> Result<&'a str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('\0')
    {
        return Err(BeastError::Config(format!(
            "invalid {kind} segment '{raw}': path separators and traversal are not allowed"
        )));
    }
    Ok(trimmed)
}

fn map_verify_err(err: DownloadVerifyError) -> BeastError {
    BeastError::Config(err.to_string())
}
