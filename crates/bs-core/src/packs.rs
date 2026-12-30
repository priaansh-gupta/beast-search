#![forbid(unsafe_code)]
//! Pure safe Rust Tier-A & Tier-B declarative data pack registry and `ruzstd` loader.
//!
//! Tier policy:
//! - **Tier-A (`tier-a`)**: bundled/local Zstandard (`.zst`) packs strictly restricted to SPDX
//!   licenses in [`TIER_A_SPDX_ALLOWLIST`] (`CC0-1.0`, `Unlicense`, `US-Gov-PD`), capped at
//!   [`TIER_A_MAX_COMPRESSED_BYTES`] (15 MiB aggregate compressed), and pinned to
//!   `owner/repo@<40-hex-sha>`. Decoded exclusively via pure-Rust [`ruzstd`] (decode-only) with
//!   explicit Zstd magic validation, bounded window size, decompression bomb ceiling, and
//!   workspace [`sha2::Sha256`] verification via [`crate::download_verify`].
//! - **Tier-B (`tier-b`)**: runtime-only packs downloaded on demand into the user cache
//!   via [`crate::download_verify::download_and_verify`] with SHA-256 verification, SSRF
//!   validation, and `--offline` cache fallback.

use std::collections::HashSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use ruzstd::decoding::{BlockDecodingStrategy, FrameDecoder};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::download_verify::{
    DownloadSpec, DownloadStatus, DownloadVerifyError, download_and_verify, sha256_hex,
    verify_bytes_sha256,
};
use crate::ssrf::validate_public_http_url;
use crate::traits::Fetcher;

/// Hard compressed byte ceiling across all bundled Tier-A packs (15 MiB).
pub const TIER_A_MAX_COMPRESSED_BYTES: usize = 15 * 1024 * 1024;

/// Default per-pack decompressed bomb ceiling for Tier-A packs (64 MiB).
pub const TIER_A_MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

/// Maximum Zstandard sliding window accepted when decoding untrusted pack frames (16 MiB).
pub const TIER_A_MAX_WINDOW_BYTES: u64 = 16 * 1024 * 1024;

/// Default maximum download size for a Tier-B runtime pack (16 MiB).
pub const DEFAULT_TIER_B_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Strict SPDX license allowlist permitted for bundled Tier-A packs.
pub const TIER_A_SPDX_ALLOWLIST: &[&str] = &["CC0-1.0", "Unlicense", "US-Gov-PD"];

/// RFC 8878 Zstandard frame magic bytes (`0x28 0xB5 0x2F 0xFD`).
pub const ZSTD_MAGIC: &[u8; 4] = &[0x28, 0xB5, 0x2F, 0xFD];

/// Default repository-relative directory holding bundled Tier-A `.zst` packs.
pub const TIER_A_PACKS_REL_DIR: &str = "sources/packs_tier_a";

/// Default index filename inside [`TIER_A_PACKS_REL_DIR`].
pub const TIER_A_INDEX_FILENAME: &str = "index.toml";

/// Optional environment variable overriding the Tier-A pack directory lookup path.
pub const TIER_A_DIR_ENV: &str = "BS_TIER_A_PACKS_DIR";

/// Zeroed 40-hex commit SHA rejected by strict pin validation.
const ZERO_SHA: &str = "0000000000000000000000000000000000000000";

/// Pack distribution tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackTier {
    /// Bundled/local `.zst` pack with strict public-domain SPDX and 15 MiB aggregate cap.
    #[serde(rename = "tier-a")]
    TierA,
    /// Runtime-downloaded pack cached locally with SHA-256 verification and `--offline` fallback.
    #[serde(rename = "tier-b")]
    TierB,
}

impl PackTier {
    /// Canonical lowercase identifier (`"tier-a"` or `"tier-b"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TierA => "tier-a",
            Self::TierB => "tier-b",
        }
    }
}

/// Top-level `sources/pack_manifest.toml` schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackManifest {
    /// Manifest schema version (currently `1`).
    pub manifest_version: u32,
    /// Configured maximum aggregate compressed byte size for Tier-A packs (must be `<= 15 MiB`).
    #[serde(default = "default_tier_a_max_bytes")]
    pub tier_a_max_compressed_bytes: usize,
    /// Declared Tier-A and Tier-B pack entries.
    #[serde(default)]
    pub packs: Vec<PackEntry>,
}

const fn default_tier_a_max_bytes() -> usize {
    TIER_A_MAX_COMPRESSED_BYTES
}

/// Single pack declaration inside `sources/pack_manifest.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackEntry {
    /// Stable unique pack identifier.
    pub id: String,
    /// Distribution tier (`tier-a` or `tier-b`).
    pub tier: PackTier,
    /// Upstream SPDX license identifier.
    pub spdx: String,
    /// Upstream commit pin formatted as `owner/repo@<40-hex-sha>`.
    pub pin: String,
    /// Whether the upstream commit SHA and license file have been verified.
    #[serde(default)]
    pub pin_verified: bool,
    /// Target domain / registry slug.
    pub domain: String,
    /// Optional runtime refresh URL (SSRF-checked).
    #[serde(default)]
    pub refresh_url: Option<String>,
    /// Optional expected SHA-256 hex digest (64 hex chars).
    #[serde(default)]
    pub sha256: Option<String>,
    /// Optional cache TTL in seconds (Tier-B).
    #[serde(default)]
    pub ttl_secs: Option<u64>,
    /// Optional fallback mirror URLs (SSRF-checked).
    #[serde(default)]
    pub mirrors: Vec<String>,
    /// Optional relative bundle path for a Tier-A `.zst` pack.
    #[serde(default)]
    pub bundle_path: Option<String>,
    /// Optional compressed byte size for a Tier-A `.zst` pack.
    #[serde(default)]
    pub compressed_bytes: Option<usize>,
    /// Optional compressed SHA-256 hex digest for a Tier-A `.zst` pack.
    #[serde(default)]
    pub compressed_sha256: Option<String>,
    /// Optional decompressed byte size for a Tier-A `.zst` pack.
    #[serde(default)]
    pub decompressed_bytes: Option<usize>,
    /// Optional human-readable notes.
    #[serde(default)]
    pub notes: Option<String>,
}

/// Schema for `sources/packs_tier_a/index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierAPackIndex {
    /// Index schema version (currently `1`).
    pub index_version: u32,
    /// Maximum allowed aggregate compressed bytes across all bundled packs (`<= 15 MiB`).
    #[serde(default = "default_tier_a_max_bytes")]
    pub tier_a_max_compressed_bytes: usize,
    /// Bundled Tier-A `.zst` pack records.
    #[serde(default)]
    pub packs: Vec<TierAPackRecord>,
}

/// Metadata record for a single bundled `.zst` archive in `sources/packs_tier_a/index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierAPackRecord {
    /// Unique pack identifier matching `sources/pack_manifest.toml`.
    pub id: String,
    /// Relative `.zst` filename inside `sources/packs_tier_a/` (no path traversal allowed).
    pub file: String,
    /// Upstream SPDX identifier (must be in [`TIER_A_SPDX_ALLOWLIST`]).
    pub spdx: String,
    /// Upstream `owner/repo@<40-hex-sha>` pin.
    pub pin: String,
    /// Target domain / registry slug.
    pub domain: String,
    /// Exact compressed `.zst` byte length.
    pub compressed_bytes: usize,
    /// Expected lowercase SHA-256 hex digest of the compressed `.zst` file.
    pub compressed_sha256: String,
    /// Exact decompressed byte length.
    pub decompressed_bytes: usize,
    /// Expected lowercase SHA-256 hex digest of the decompressed payload.
    pub decompressed_sha256: String,
    /// Payload format description (for example `json`, `csv`, `opml`, `md`).
    #[serde(default)]
    pub format: Option<String>,
}

/// Verification summary returned by [`verify_tier_a_bundle_dir`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierABundleReport {
    /// Directory verified.
    pub dir: PathBuf,
    /// Number of bundled Tier-A `.zst` packs verified.
    pub pack_count: usize,
    /// Total aggregate compressed `.zst` bytes across all verified packs.
    pub total_compressed_bytes: usize,
    /// Total aggregate decompressed bytes across all verified packs.
    pub total_decompressed_bytes: usize,
    /// Individual pack identifiers verified.
    pub pack_ids: Vec<String>,
}

/// Outcome returned by [`fetch_tier_b_pack`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackFetchResult {
    /// Pack identifier.
    pub id: String,
    /// Always [`PackTier::TierB`].
    pub tier: PackTier,
    /// Local cache file path.
    pub path: PathBuf,
    /// `true` when satisfied from local cache in `--offline` mode or fallback without network.
    pub offline_fallback: bool,
    /// Size of the cached pack payload in bytes.
    pub bytes_len: usize,
    /// Computed or verified lowercase SHA-256 hex digest.
    pub sha256: Option<String>,
    /// Winning download URL when fetched online.
    pub source_url: Option<String>,
    /// `true` when a previously cached file was kept because the server returned `304 Not Modified`.
    pub not_modified: bool,
}

/// Errors produced by pack manifest parsing, validation, `ruzstd` decoding, and loading.
#[derive(Debug, Error)]
pub enum PackError {
    /// TOML manifest or index deserialization failed.
    #[error("failed to parse pack manifest TOML: {0}")]
    ParseToml(#[from] toml::de::Error),

    /// Duplicate or empty pack identifier.
    #[error("invalid pack id: {0}")]
    InvalidId(String),

    /// Configured or aggregate Tier-A compressed size exceeds the enforced ceiling.
    #[error("tier_a compressed bytes ({actual}) exceeds ceiling ({limit})")]
    TierACeilingExceeded {
        /// Configured or observed byte count.
        actual: usize,
        /// Enforced maximum ceiling.
        limit: usize,
    },

    /// Decompressed Zstandard payload exceeded the bomb protection ceiling.
    #[error("zstd decompression bomb detected: output ({actual} bytes) exceeds limit ({limit})")]
    DecompressionBomb {
        /// Declared or observed decompressed byte count.
        actual: usize,
        /// Enforced maximum decompressed byte count.
        limit: usize,
    },

    /// Pack input does not start with valid RFC 8878 Zstandard magic bytes (`28 B5 2F FD`).
    #[error("invalid zstd magic header (expected 0x28 0xB5 0x2F 0xFD)")]
    InvalidZstdMagic,

    /// Zstandard frame decoding or structure error.
    #[error("invalid zstd pack frame: {0}")]
    InvalidFrame(String),

    /// SHA-256 verification failed on compressed or decompressed pack bytes.
    #[error("pack '{id}' SHA-256 verification failed: {detail}")]
    Sha256Mismatch {
        /// Pack identifier (or `"<bytes>"` for raw slice helpers).
        id: String,
        /// Underlying mismatch detail.
        detail: String,
    },

    /// Pack SPDX license is not permitted for Tier-A bundling.
    #[error(
        "pack '{id}' has disallowed Tier-A SPDX license '{spdx}' (allowed: CC0-1.0, Unlicense, US-Gov-PD)"
    )]
    DisallowedSpdx {
        /// Pack identifier.
        id: String,
        /// Disallowed SPDX string.
        spdx: String,
    },

    /// Upstream `pin` does not match `owner/repo@<40-hex-sha>` or uses a placeholder.
    #[error(
        "pack '{id}' has invalid pin '{pin}' (expected non-placeholder owner/repo@<40-hex-sha>)"
    )]
    InvalidPin {
        /// Pack identifier.
        id: String,
        /// Malformed pin string.
        pin: String,
    },

    /// Bundle filename attempted directory traversal or was empty/absolute.
    #[error("pack '{id}' has unsafe bundle filename '{file}'")]
    UnsafeBundlePath {
        /// Pack identifier.
        id: String,
        /// Rejected relative filename.
        file: String,
    },

    /// Tier-A bundle directory was not found on disk.
    #[error("Tier-A packs directory not found: {}", path.display())]
    TierADirMissing {
        /// Missing directory path.
        path: PathBuf,
    },

    /// Requested Tier-A pack ID or archive file was absent.
    #[error("Tier-A pack '{id}' not found in {}", dir.display())]
    TierAPackMissing {
        /// Pack identifier.
        id: String,
        /// Searched directory.
        dir: PathBuf,
    },

    /// URL failed strict SSRF validation.
    #[error("pack '{id}' URL '{url}' rejected by SSRF policy: {reason}")]
    SsrfRejected {
        /// Pack identifier.
        id: String,
        /// Rejected URL.
        url: String,
        /// Failure detail.
        reason: String,
    },

    /// Expected a Tier-B entry for runtime fetch.
    #[error("pack '{id}' is {actual:?}, expected TierB for runtime fetch")]
    InvalidTier {
        /// Pack identifier.
        id: String,
        /// Actual pack tier.
        actual: PackTier,
    },

    /// Tier-B pack has no `refresh_url` configured.
    #[error("pack '{id}' has no refresh_url configured for runtime fetch")]
    MissingRefreshUrl {
        /// Pack identifier.
        id: String,
    },

    /// Offline mode requested (or no fetcher provided) and no cached file exists.
    #[error("offline cache miss for pack '{id}' at {}", path.display())]
    OfflineCacheMiss {
        /// Pack identifier.
        id: String,
        /// Expected cache path.
        path: PathBuf,
    },

    /// Download or SHA-256 verification error.
    #[error("pack '{id}' download/verify failed: {source}")]
    DownloadVerify {
        /// Pack identifier.
        id: String,
        /// Underlying verification error.
        #[source]
        source: DownloadVerifyError,
    },

    /// Filesystem I/O error.
    #[error("pack I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Parses a `sources/pack_manifest.toml` string into a [`PackManifest`].
///
/// # Errors
///
/// Returns [`PackError::ParseToml`] if the input is not valid TOML matching [`PackManifest`].
pub fn parse_pack_manifest_toml(raw: &str) -> Result<PackManifest, PackError> {
    let manifest: PackManifest = toml::from_str(raw)?;
    Ok(manifest)
}

/// Returns `true` if `spdx` is on [`TIER_A_SPDX_ALLOWLIST`].
#[must_use]
pub fn is_allowed_tier_a_spdx(spdx: &str) -> bool {
    let trimmed = spdx.trim();
    TIER_A_SPDX_ALLOWLIST.contains(&trimmed)
}

/// Returns `true` if `bytes` begins with RFC 8878 Zstandard magic (`0x28 0xB5 0x2F 0xFD`).
#[must_use]
pub fn has_zstd_magic(bytes: &[u8]) -> bool {
    bytes.len() >= ZSTD_MAGIC.len() && bytes[..4] == *ZSTD_MAGIC
}

/// Returns `true` if `pin` strictly matches a non-placeholder `owner/repo@<40-hex-sha>`.
#[must_use]
pub fn is_valid_pin(pin: &str) -> bool {
    let Some((repo, sha)) = pin.trim().split_once('@') else {
        return false;
    };
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    if sha.eq_ignore_ascii_case(ZERO_SHA) {
        return false;
    }
    let Some((owner, name)) = repo.split_once('/') else {
        return false;
    };
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return false;
    }
    if owner.eq_ignore_ascii_case("placeholder") {
        return false;
    }
    owner
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Returns `true` if `rel` is a safe single-level or nested relative filename with zero traversal.
fn is_safe_relative_bundle_file(rel: &str) -> bool {
    let trimmed = rel.trim();
    if trimmed.is_empty() || trimmed.contains('\\') {
        return false;
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return false;
    }
    let mut saw_normal = false;
    for comp in path.components() {
        match comp {
            Component::Normal(_) => saw_normal = true,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    saw_normal
}

/// Validates a parsed [`PackManifest`] against all Tier-A/Tier-B invariants.
///
/// Checks:
/// - `tier_a_max_compressed_bytes <= TIER_A_MAX_COMPRESSED_BYTES`
/// - Non-empty unique pack IDs
/// - Valid non-placeholder `owner/repo@<40-hex-sha>` pins
/// - Tier-A SPDX strictly in [`TIER_A_SPDX_ALLOWLIST`]
/// - Aggregate declared Tier-A `compressed_bytes` within the configured ceiling (`<= 15 MiB`)
/// - Strict SSRF validation for any `refresh_url` and `mirrors`
///
/// # Errors
///
/// Returns the first [`PackError`] invariant violation found.
pub fn validate_pack_manifest(manifest: &PackManifest) -> Result<(), PackError> {
    if manifest.tier_a_max_compressed_bytes > TIER_A_MAX_COMPRESSED_BYTES {
        return Err(PackError::TierACeilingExceeded {
            actual: manifest.tier_a_max_compressed_bytes,
            limit: TIER_A_MAX_COMPRESSED_BYTES,
        });
    }

    let max_tier_a = manifest
        .tier_a_max_compressed_bytes
        .min(TIER_A_MAX_COMPRESSED_BYTES);
    let mut total_tier_a_bytes = 0usize;
    let mut seen_ids = HashSet::with_capacity(manifest.packs.len());

    for entry in &manifest.packs {
        let id = entry.id.trim();
        if id.is_empty() {
            return Err(PackError::InvalidId("empty pack id".to_string()));
        }
        if !seen_ids.insert(id.to_string()) {
            return Err(PackError::InvalidId(format!("duplicate pack id '{id}'")));
        }
        if !is_valid_pin(&entry.pin) {
            return Err(PackError::InvalidPin {
                id: id.to_string(),
                pin: entry.pin.clone(),
            });
        }
        if entry.tier == PackTier::TierA {
            if !is_allowed_tier_a_spdx(&entry.spdx) {
                return Err(PackError::DisallowedSpdx {
                    id: id.to_string(),
                    spdx: entry.spdx.clone(),
                });
            }
            if let Some(size) = entry.compressed_bytes {
                total_tier_a_bytes = total_tier_a_bytes.saturating_add(size);
            }
        }
        if let Some(ref url) = entry.refresh_url {
            validate_public_http_url(url).map_err(|e| PackError::SsrfRejected {
                id: id.to_string(),
                url: url.clone(),
                reason: e.to_string(),
            })?;
        }
        for mirror in &entry.mirrors {
            validate_public_http_url(mirror).map_err(|e| PackError::SsrfRejected {
                id: id.to_string(),
                url: mirror.clone(),
                reason: e.to_string(),
            })?;
        }
    }

    if total_tier_a_bytes > max_tier_a {
        return Err(PackError::TierACeilingExceeded {
            actual: total_tier_a_bytes,
            limit: max_tier_a,
        });
    }

    Ok(())
}

/// Decodes a Zstandard-compressed Tier-A pack using pure-Rust [`ruzstd`] (decode-only).
///
/// Enforces:
/// 1. Compressed input length `<= max_compressed_bytes.min(TIER_A_MAX_COMPRESSED_BYTES)`.
/// 2. Optional constant-time SHA-256 verification of compressed bytes via workspace `sha2::Sha256`.
/// 3. Strict RFC 8878 Zstd magic header (`0x28 0xB5 0x2F 0xFD`) on every frame and no trailing garbage.
/// 4. Window allocation bound ([`TIER_A_MAX_WINDOW_BYTES`]) before frame header allocation.
/// 5. Decompression bomb ceiling (`max_decompressed_bytes`) checked both against declared
///    frame content size and incrementally after every decoded block.
///
/// # Errors
///
/// Returns [`PackError::TierACeilingExceeded`], [`PackError::Sha256Mismatch`],
/// [`PackError::InvalidZstdMagic`], [`PackError::DecompressionBomb`], or
/// [`PackError::InvalidFrame`] on invalid or hostile input.
pub fn decode_zstd_pack_bytes(
    bytes: &[u8],
    max_compressed_bytes: usize,
    max_decompressed_bytes: usize,
    expected_compressed_sha256: Option<&str>,
) -> Result<Vec<u8>, PackError> {
    let comp_limit = max_compressed_bytes.min(TIER_A_MAX_COMPRESSED_BYTES);
    if bytes.len() > comp_limit {
        return Err(PackError::TierACeilingExceeded {
            actual: bytes.len(),
            limit: comp_limit,
        });
    }

    if !has_zstd_magic(bytes) {
        return Err(PackError::InvalidZstdMagic);
    }

    if let Some(expected_hex) = expected_compressed_sha256 {
        verify_bytes_sha256(bytes, expected_hex).map_err(|err| PackError::Sha256Mismatch {
            id: "<zstd>".to_string(),
            detail: err.to_string(),
        })?;
    }

    let mut cursor = Cursor::new(bytes);
    let mut out = Vec::new();
    let mut chunk = [0u8; 64 * 1024];

    while (cursor.position() as usize) < bytes.len() {
        let pos = cursor.position() as usize;
        if !has_zstd_magic(&bytes[pos..]) {
            return Err(PackError::InvalidZstdMagic);
        }

        let mut decoder = FrameDecoder::new();
        decoder.set_max_window_size(TIER_A_MAX_WINDOW_BYTES);
        decoder
            .init(&mut cursor)
            .map_err(|err| PackError::InvalidFrame(err.to_string()))?;

        let declared = decoder.content_size();
        if declared > 0 {
            let projected = out
                .len()
                .saturating_add(usize::try_from(declared).unwrap_or(usize::MAX));
            if projected > max_decompressed_bytes {
                return Err(PackError::DecompressionBomb {
                    actual: projected,
                    limit: max_decompressed_bytes,
                });
            }
        }

        while !decoder.is_finished() {
            decoder
                .decode_blocks(&mut cursor, BlockDecodingStrategy::UptoBlocks(1))
                .map_err(|err| PackError::InvalidFrame(err.to_string()))?;
            drain_decoder_bounded(&mut decoder, &mut chunk, &mut out, max_decompressed_bytes)?;
        }
        drain_decoder_bounded(&mut decoder, &mut chunk, &mut out, max_decompressed_bytes)?;
    }

    Ok(out)
}

fn drain_decoder_bounded(
    decoder: &mut FrameDecoder,
    chunk: &mut [u8],
    out: &mut Vec<u8>,
    max_decompressed_bytes: usize,
) -> Result<(), PackError> {
    while decoder.can_collect() > 0 {
        let n = decoder
            .read(chunk)
            .map_err(|err| PackError::InvalidFrame(err.to_string()))?;
        if n == 0 {
            break;
        }
        let next_len = out.len().saturating_add(n);
        if next_len > max_decompressed_bytes {
            return Err(PackError::DecompressionBomb {
                actual: next_len,
                limit: max_decompressed_bytes,
            });
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(())
}

/// Decodes a Tier-A `.zst` pack using [`decode_zstd_pack_bytes`] with the default
/// [`TIER_A_MAX_DECOMPRESSED_BYTES`] bomb ceiling.
///
/// # Errors
///
/// Returns [`PackError`] if magic validation, size limits, or `ruzstd` decoding fail.
pub fn load_tier_a_pack_bytes(
    bytes: &[u8],
    max_compressed_bytes: usize,
) -> Result<Vec<u8>, PackError> {
    decode_zstd_pack_bytes(
        bytes,
        max_compressed_bytes,
        TIER_A_MAX_DECOMPRESSED_BYTES,
        None,
    )
}

/// Resolves the Tier-A bundled `.zst` packs directory.
///
/// Search order:
/// 1. `explicit` argument (if supplied and exists)
/// 2. `BS_TIER_A_PACKS_DIR` environment variable
/// 3. `<exe_dir>/sources/packs_tier_a`
/// 4. `<exe_dir>/../share/beast-search/packs_tier_a`
/// 5. `./sources/packs_tier_a` relative to the current working directory
#[must_use]
pub fn resolve_tier_a_dir(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return dir.is_dir().then(|| dir.to_path_buf());
    }
    if let Ok(raw) = std::env::var(TIER_A_DIR_ENV) {
        let p = PathBuf::from(raw.trim());
        if !raw.trim().is_empty() && p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let beside_exe = exe_dir.join(TIER_A_PACKS_REL_DIR);
        if beside_exe.is_dir() {
            return Some(beside_exe);
        }
        let share_dir = exe_dir
            .join("..")
            .join("share")
            .join("beast-search")
            .join("packs_tier_a");
        if share_dir.is_dir() {
            return Some(share_dir);
        }
    }
    let cwd_dir = PathBuf::from(TIER_A_PACKS_REL_DIR);
    cwd_dir.is_dir().then_some(cwd_dir)
}

/// Loads and validates `sources/packs_tier_a/index.toml` from `dir`.
///
/// # Errors
///
/// Returns [`PackError`] if the directory or index is absent, malformed, contains disallowed
/// SPDX metadata, invalid pins, unsafe filenames, or exceeds the 15 MiB aggregate ceiling.
pub fn load_tier_a_pack_index(dir: &Path) -> Result<TierAPackIndex, PackError> {
    if !dir.is_dir() {
        return Err(PackError::TierADirMissing {
            path: dir.to_path_buf(),
        });
    }
    let index_path = dir.join(TIER_A_INDEX_FILENAME);
    let raw = fs::read_to_string(&index_path)?;
    let index: TierAPackIndex = toml::from_str(&raw)?;
    validate_tier_a_index(&index)?;
    Ok(index)
}

/// Validates every invariant on a parsed [`TierAPackIndex`].
///
/// # Errors
///
/// Returns the first [`PackError`] invariant violation found.
pub fn validate_tier_a_index(index: &TierAPackIndex) -> Result<(), PackError> {
    if index.tier_a_max_compressed_bytes > TIER_A_MAX_COMPRESSED_BYTES {
        return Err(PackError::TierACeilingExceeded {
            actual: index.tier_a_max_compressed_bytes,
            limit: TIER_A_MAX_COMPRESSED_BYTES,
        });
    }
    let limit = index
        .tier_a_max_compressed_bytes
        .min(TIER_A_MAX_COMPRESSED_BYTES);
    let mut seen_ids = HashSet::with_capacity(index.packs.len());
    let mut total_compressed = 0usize;

    for rec in &index.packs {
        let id = rec.id.trim();
        if id.is_empty() {
            return Err(PackError::InvalidId("empty Tier-A pack id".to_string()));
        }
        if !seen_ids.insert(id.to_string()) {
            return Err(PackError::InvalidId(format!(
                "duplicate Tier-A pack id '{id}'"
            )));
        }
        if !is_allowed_tier_a_spdx(&rec.spdx) {
            return Err(PackError::DisallowedSpdx {
                id: id.to_string(),
                spdx: rec.spdx.clone(),
            });
        }
        if !is_valid_pin(&rec.pin) {
            return Err(PackError::InvalidPin {
                id: id.to_string(),
                pin: rec.pin.clone(),
            });
        }
        if !is_safe_relative_bundle_file(&rec.file) {
            return Err(PackError::UnsafeBundlePath {
                id: id.to_string(),
                file: rec.file.clone(),
            });
        }
        total_compressed = total_compressed.saturating_add(rec.compressed_bytes);
    }

    if total_compressed > limit {
        return Err(PackError::TierACeilingExceeded {
            actual: total_compressed,
            limit,
        });
    }
    Ok(())
}

/// Loads, SHA-256 verifies, SPDX-checks, and `ruzstd`-decodes a single Tier-A pack from `dir`.
///
/// Requires `index.toml` metadata inside `dir` so SPDX and SHA-256 invariants are always enforced.
///
/// # Errors
///
/// Returns [`PackError`] if `dir` or `id` is missing, SPDX is disallowed, compressed/decompressed
/// SHA-256 fails, aggregate/per-pack limits are exceeded, or `ruzstd` decoding fails.
pub fn load_tier_a_pack_from_dir(
    dir: &Path,
    id: &str,
    max_decompressed_bytes: usize,
) -> Result<Vec<u8>, PackError> {
    let index = load_tier_a_pack_index(dir)?;
    let Some(record) = index.packs.iter().find(|r| r.id == id) else {
        return Err(PackError::TierAPackMissing {
            id: id.to_string(),
            dir: dir.to_path_buf(),
        });
    };
    decode_tier_a_record(dir, record, max_decompressed_bytes)
}

fn decode_tier_a_record(
    dir: &Path,
    record: &TierAPackRecord,
    max_decompressed_bytes: usize,
) -> Result<Vec<u8>, PackError> {
    if !is_allowed_tier_a_spdx(&record.spdx) {
        return Err(PackError::DisallowedSpdx {
            id: record.id.clone(),
            spdx: record.spdx.clone(),
        });
    }
    if !is_safe_relative_bundle_file(&record.file) {
        return Err(PackError::UnsafeBundlePath {
            id: record.id.clone(),
            file: record.file.clone(),
        });
    }
    let archive_path = dir.join(&record.file);
    if !archive_path.is_file() {
        return Err(PackError::TierAPackMissing {
            id: record.id.clone(),
            dir: dir.to_path_buf(),
        });
    }

    let compressed = fs::read(&archive_path)?;
    if compressed.len() != record.compressed_bytes {
        return Err(PackError::InvalidFrame(format!(
            "pack '{}' compressed length mismatch: index declares {}, disk has {}",
            record.id,
            record.compressed_bytes,
            compressed.len()
        )));
    }

    verify_bytes_sha256(&compressed, &record.compressed_sha256).map_err(|err| {
        PackError::Sha256Mismatch {
            id: record.id.clone(),
            detail: format!("compressed digest: {err}"),
        }
    })?;

    let decoded = decode_zstd_pack_bytes(
        &compressed,
        TIER_A_MAX_COMPRESSED_BYTES,
        max_decompressed_bytes,
        None,
    )?;

    if decoded.len() != record.decompressed_bytes {
        return Err(PackError::InvalidFrame(format!(
            "pack '{}' decompressed length mismatch: index declares {}, decoded {}",
            record.id,
            record.decompressed_bytes,
            decoded.len()
        )));
    }

    verify_bytes_sha256(&decoded, &record.decompressed_sha256).map_err(|err| {
        PackError::Sha256Mismatch {
            id: record.id.clone(),
            detail: format!("decompressed digest: {err}"),
        }
    })?;

    Ok(decoded)
}

/// Verifies every bundled Tier-A `.zst` pack in `dir` against `index.toml`, SPDX allowlist,
/// aggregate 15 MiB ceiling, compressed & decompressed SHA-256 digests, and `ruzstd` decoding.
///
/// # Errors
///
/// Returns the first [`PackError`] encountered.
pub fn verify_tier_a_bundle_dir(dir: &Path) -> Result<TierABundleReport, PackError> {
    let index = load_tier_a_pack_index(dir)?;
    let max_total = index
        .tier_a_max_compressed_bytes
        .min(TIER_A_MAX_COMPRESSED_BYTES);
    let mut total_compressed = 0usize;
    let mut total_decompressed = 0usize;
    let mut pack_ids = Vec::with_capacity(index.packs.len());

    for rec in &index.packs {
        let decoded = decode_tier_a_record(dir, rec, TIER_A_MAX_DECOMPRESSED_BYTES)?;
        total_compressed = total_compressed.saturating_add(rec.compressed_bytes);
        if total_compressed > max_total {
            return Err(PackError::TierACeilingExceeded {
                actual: total_compressed,
                limit: max_total,
            });
        }
        total_decompressed = total_decompressed.saturating_add(decoded.len());
        pack_ids.push(rec.id.clone());
    }

    Ok(TierABundleReport {
        dir: dir.to_path_buf(),
        pack_count: pack_ids.len(),
        total_compressed_bytes: total_compressed,
        total_decompressed_bytes: total_decompressed,
        pack_ids,
    })
}

/// Returns the local cache path for a pack entry inside `cache_dir`.
#[must_use]
pub fn tier_b_cache_path(cache_dir: &Path, id: &str) -> PathBuf {
    cache_dir.join(format!("{}.pack", sanitize_pack_id(id)))
}

/// Fetches a Tier-B pack into `cache_dir` using [`download_and_verify`], or falls back to
/// the existing cached file when `offline` is `true` or `fetcher` is `None`.
///
/// Guarantees **zero network calls** when `offline == true` or `fetcher.is_none()`.
///
/// # Errors
///
/// Returns [`PackError::InvalidTier`] for Tier-A entries, [`PackError::OfflineCacheMiss`]
/// when offline without a cached file, [`PackError::MissingRefreshUrl`] when online without
/// `refresh_url`, or [`PackError::DownloadVerify`] on unrecoverable fetch/hash failures.
pub async fn fetch_tier_b_pack(
    entry: &PackEntry,
    cache_dir: &Path,
    fetcher: Option<&dyn Fetcher>,
    offline: bool,
) -> Result<PackFetchResult, PackError> {
    if entry.tier != PackTier::TierB {
        return Err(PackError::InvalidTier {
            id: entry.id.clone(),
            actual: entry.tier,
        });
    }

    let dest = tier_b_cache_path(cache_dir, &entry.id);

    if offline || fetcher.is_none() {
        return load_cached_fallback(entry, &dest);
    }

    let Some(refresh_url) = entry
        .refresh_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        if dest.is_file() {
            return load_cached_fallback(entry, &dest);
        }
        return Err(PackError::MissingRefreshUrl {
            id: entry.id.clone(),
        });
    };

    let mut spec = DownloadSpec::new(refresh_url, &dest)
        .with_mirrors(entry.mirrors.clone())
        .with_max_bytes(DEFAULT_TIER_B_MAX_BYTES);
    if let Some(ref sha) = entry.sha256 {
        spec = spec.with_expected_sha256(sha.clone());
    }

    let active_fetcher = fetcher.expect("checked is_none above");
    match download_and_verify(&spec, active_fetcher).await {
        Ok(outcome) => {
            let bytes_len = if outcome.status == DownloadStatus::NotModified {
                fs::metadata(&dest).map(|m| m.len() as usize).unwrap_or(0)
            } else {
                outcome.bytes_written
            };
            Ok(PackFetchResult {
                id: entry.id.clone(),
                tier: PackTier::TierB,
                path: outcome.dest,
                offline_fallback: false,
                bytes_len,
                sha256: outcome.sha256,
                source_url: Some(outcome.source_url),
                not_modified: outcome.status == DownloadStatus::NotModified,
            })
        }
        Err(err) => {
            if dest.is_file() && !matches!(err, DownloadVerifyError::Sha256Mismatch { .. }) {
                return load_cached_fallback(entry, &dest);
            }
            Err(PackError::DownloadVerify {
                id: entry.id.clone(),
                source: err,
            })
        }
    }
}

fn load_cached_fallback(entry: &PackEntry, dest: &Path) -> Result<PackFetchResult, PackError> {
    if !dest.is_file() {
        return Err(PackError::OfflineCacheMiss {
            id: entry.id.clone(),
            path: dest.to_path_buf(),
        });
    }
    let data = fs::read(dest)?;
    let actual_sha = if let Some(ref expected) = entry.sha256 {
        verify_bytes_sha256(&data, expected).map_err(|err| PackError::DownloadVerify {
            id: entry.id.clone(),
            source: err,
        })?
    } else {
        sha256_hex(&data)
    };
    Ok(PackFetchResult {
        id: entry.id.clone(),
        tier: PackTier::TierB,
        path: dest.to_path_buf(),
        offline_fallback: true,
        bytes_len: data.len(),
        sha256: Some(actual_sha),
        source_url: None,
        not_modified: false,
    })
}

fn sanitize_pack_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "pack".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};

    fn sample_tier_a_entry(spdx: &str) -> PackEntry {
        PackEntry {
            id: "sample-a".to_string(),
            tier: PackTier::TierA,
            spdx: spdx.to_string(),
            pin: "owner/repo@0123456789abcdef0123456789abcdef01234567".to_string(),
            pin_verified: true,
            domain: "feeds".to_string(),
            refresh_url: None,
            sha256: None,
            ttl_secs: None,
            mirrors: Vec::new(),
            bundle_path: None,
            compressed_bytes: None,
            compressed_sha256: None,
            decompressed_bytes: None,
            notes: None,
        }
    }

    fn sample_tier_b_entry() -> PackEntry {
        PackEntry {
            id: "sample-b".to_string(),
            tier: PackTier::TierB,
            spdx: "MIT".to_string(),
            pin: "owner/repo@abcdef0123456789abcdef0123456789abcdef01".to_string(),
            pin_verified: true,
            domain: "threat_feeds".to_string(),
            refresh_url: Some("https://example.com/feed.json".to_string()),
            sha256: None,
            ttl_secs: Some(3600),
            mirrors: Vec::new(),
            bundle_path: None,
            compressed_bytes: None,
            compressed_sha256: None,
            decompressed_bytes: None,
            notes: None,
        }
    }

    #[test]
    fn parse_and_validate_valid_manifest_toml() {
        let toml = r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "oss-alt"
tier = "tier-a"
spdx = "CC0-1.0"
pin = "piotrkulpinski/open-source-alternatives@0123456789abcdef0123456789abcdef01234567"
pin_verified = true
domain = "intent"

[[packs]]
id = "clearurls"
tier = "tier-b"
spdx = "LGPL-3.0"
pin = "ClearURLs/Rules@abcdef0123456789abcdef0123456789abcdef01"
domain = "privacy_grades"
refresh_url = "https://rules2.clearurls.xyz/data.min.json"
ttl_secs = 604800
"#;
        let manifest = parse_pack_manifest_toml(toml).expect("parse manifest");
        assert_eq!(manifest.packs.len(), 2);
        validate_pack_manifest(&manifest).expect("validate manifest");
    }

    #[test]
    fn rejects_disallowed_spdx_in_tier_a() {
        for bad_spdx in ["MIT", "Apache-2.0", "CC-BY-4.0", "LGPL-3.0", "GPL-3.0-only"] {
            let manifest = PackManifest {
                manifest_version: 1,
                tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
                packs: vec![sample_tier_a_entry(bad_spdx)],
            };
            let err = validate_pack_manifest(&manifest).expect_err("must reject disallowed SPDX");
            assert!(
                matches!(err, PackError::DisallowedSpdx { .. }),
                "expected DisallowedSpdx for {bad_spdx}, got {err:?}"
            );
        }

        for ok_spdx in TIER_A_SPDX_ALLOWLIST {
            let manifest = PackManifest {
                manifest_version: 1,
                tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
                packs: vec![sample_tier_a_entry(ok_spdx)],
            };
            validate_pack_manifest(&manifest).expect("allowlisted SPDX must pass");
        }
    }

    #[test]
    fn rejects_oversized_tier_a_pack_and_ceiling() {
        let oversized = vec![0u8; TIER_A_MAX_COMPRESSED_BYTES + 1];
        let err =
            load_tier_a_pack_bytes(&oversized, TIER_A_MAX_COMPRESSED_BYTES).expect_err("too big");
        assert!(matches!(err, PackError::TierACeilingExceeded { .. }));

        let manifest = PackManifest {
            manifest_version: 1,
            tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES + 1,
            packs: vec![],
        };
        assert!(matches!(
            validate_pack_manifest(&manifest),
            Err(PackError::TierACeilingExceeded { .. })
        ));
    }

    #[test]
    fn ruzstd_roundtrip_and_magic_bomb_sha_rejection() {
        let payload = br#"{"ok":true,"items":[1,2,3],"pad":"aaaaaaaaaaaaaaaaaaaaaaaa"}"#;
        let compressed = compress_to_vec(&payload[..], CompressionLevel::Fastest);
        assert!(has_zstd_magic(&compressed));

        let digest = sha256_hex(&compressed);
        let decoded = decode_zstd_pack_bytes(
            &compressed,
            TIER_A_MAX_COMPRESSED_BYTES,
            1024,
            Some(&digest),
        )
        .expect("decode valid zstd");
        assert_eq!(decoded, payload);

        // Reject legacy BSPK or raw non-zstd bytes.
        assert!(matches!(
            load_tier_a_pack_bytes(b"BSPK\x01\x00hello", TIER_A_MAX_COMPRESSED_BYTES),
            Err(PackError::InvalidZstdMagic)
        ));
        assert!(matches!(
            load_tier_a_pack_bytes(payload, TIER_A_MAX_COMPRESSED_BYTES),
            Err(PackError::InvalidZstdMagic)
        ));

        // Reject bad SHA-256.
        let bad_sha = "0".repeat(64);
        assert!(matches!(
            decode_zstd_pack_bytes(
                &compressed,
                TIER_A_MAX_COMPRESSED_BYTES,
                1024,
                Some(&bad_sha)
            ),
            Err(PackError::Sha256Mismatch { .. })
        ));

        // Reject decompression bomb.
        let bomb_src = vec![b'A'; 4096];
        let bomb_zst = compress_to_vec(&bomb_src[..], CompressionLevel::Fastest);
        assert!(matches!(
            decode_zstd_pack_bytes(&bomb_zst, TIER_A_MAX_COMPRESSED_BYTES, 128, None),
            Err(PackError::DecompressionBomb { .. })
        ));
    }

    #[test]
    fn validates_pin_format_and_rejects_ssrf_refresh_url() {
        assert!(is_valid_pin(
            "owner/repo@0123456789abcdef0123456789abcdef01234567"
        ));
        assert!(!is_valid_pin("owner/repo@short"));
        assert!(!is_valid_pin(&format!("owner/repo@{ZERO_SHA}")));
        assert!(!is_valid_pin(
            "placeholder/repo@0123456789abcdef0123456789abcdef01234567"
        ));
        assert!(!is_valid_pin(
            "not-a-repo@0123456789abcdef0123456789abcdef01234567"
        ));
        assert!(!is_valid_pin(
            "owner/repo/extra@0123456789abcdef0123456789abcdef01234567"
        ));

        let mut entry = sample_tier_b_entry();
        entry.refresh_url = Some("http://127.0.0.1/internal.json".to_string());
        let manifest = PackManifest {
            manifest_version: 1,
            tier_a_max_compressed_bytes: TIER_A_MAX_COMPRESSED_BYTES,
            packs: vec![entry],
        };
        assert!(matches!(
            validate_pack_manifest(&manifest),
            Err(PackError::SsrfRejected { .. })
        ));
    }

    #[tokio::test]
    async fn tier_b_offline_fallback_uses_cache_or_reports_miss() {
        let dir = std::env::temp_dir().join(format!("bs_packs_offline_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        let entry = sample_tier_b_entry();
        let miss = fetch_tier_b_pack(&entry, &dir, None, true)
            .await
            .expect_err("cache miss expected");
        assert!(matches!(miss, PackError::OfflineCacheMiss { .. }));

        let cached_path = tier_b_cache_path(&dir, &entry.id);
        let body = b"{\"cached\":true}";
        fs::write(&cached_path, body).expect("write cache");

        let hit = fetch_tier_b_pack(&entry, &dir, None, true)
            .await
            .expect("cache hit expected");
        assert!(hit.offline_fallback);
        assert_eq!(hit.bytes_len, body.len());
        assert_eq!(hit.sha256.as_deref(), Some(sha256_hex(body).as_str()));

        let _ = fs::remove_dir_all(&dir);
    }
}
