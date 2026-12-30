#![forbid(unsafe_code)]
//! Pure-Rust local runtime primitives for Beast Search.
//!
//! Provides bounded half-precision key-value storage, hard context and
//! concurrency guards, offline static semantic embeddings, deterministic
//! rule-based extraction fallback with mandatory untrusted-data framing, and
//! read-only asset status probing matching `schema/runtime_assets_status_v050.json`.

pub mod embed;
pub mod extract;
pub mod wordpiece;

use std::future::Future;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

pub use embed::{
    DEFAULT_FALLBACK_VOCAB, EMBED_DIM, EMBED_MODE_FALLBACK, EMBED_MODE_STATIC_INT4,
    EMBED_RECORD_BYTES, PACKED_DATA_BYTES, STATIC_EMBED_FORMAT_VERSION, STATIC_EMBED_HEADER_BYTES,
    STATIC_EMBED_MAGIC, STATIC_EMBED_PACKED_FILENAME, STATIC_EMBED_SAFETENSORS_FILENAME,
    STATIC_EMBED_VOCAB_FILENAME, StaticEmbedTable, cosine_similarity, dot_product,
    fallback_embedder, fnv1a_64, l2_normalize, load_static_embed_from_dir,
    load_static_embed_or_fallback,
};
pub use extract::{
    ExtractFallbackOptions, ExtractedPayload, FALLBACK_MODE_LABEL, extract_deterministic,
    extract_framed_text, extract_with_timeout_fallback, extract_with_timeout_ms_fallback,
};
pub use wordpiece::{
    CONTINUATION_PREFIX, MAX_INPUT_CHARS_PER_WORD, MAX_VOCAB_ENTRIES, MAX_VOCAB_FILE_BYTES,
    UNK_TOKEN, WordPieceTokenizer,
};

/// Hard maximum context length in tokens accepted by the local runtime.
pub const MAX_CONTEXT_TOKENS: usize = 2_048;

/// Hard wall-clock timeout in milliseconds for a single local runtime invocation.
pub const INFERENCE_TIMEOUT_MS: u64 = 5_000;

/// Maximum concurrent local runtime invocations allowed per process.
pub const MAX_CONCURRENT_INFERENCES: usize = 2;

/// Maximum directory recursion depth when computing cached asset byte totals.
const STATUS_SCAN_MAX_DEPTH: u8 = 4;

/// Canonical asset directory name for the `static-embed` model (shipped).
pub const STATIC_EMBED_ASSET_NAME: &str = "static-embed";

/// Legacy underscore directory alias for `static-embed` retained for status compatibility.
pub const STATIC_EMBED_LEGACY_NAME: &str = "static_embed";

/// Canonical asset directory name for the `compact-extract` model (disabled, skipped).
pub const COMPACT_EXTRACT_ASSET_NAME: &str = "compact-extract";

/// Legacy underscore directory alias for `compact-extract` retained for status compatibility.
pub const COMPACT_EXTRACT_LEGACY_NAME: &str = "compact_extract";

/// Readiness flag for neural `compact-extract` (always `false` in v0.5.0).
pub const COMPACT_EXTRACT_READY: bool = false;

/// Status label for `compact-extract` when deterministic fallback is active.
pub const COMPACT_EXTRACT_STATUS_LABEL: &str = "disabled_no_go_deterministic_fallback";

/// Atomically swapped active asset pointer filename inside `models/<asset>/`.
pub const CURRENT_POINTER_FILENAME: &str = "current.json";

/// Errors produced by local runtime guards, codecs, and asset loaders.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LocalRuntimeError {
    /// Context length or cache position exceeded [`MAX_CONTEXT_TOKENS`] (or cache capacity).
    #[error("context limit exceeded: requested {requested}, maximum {max}")]
    ContextLimitExceeded {
        /// Requested token count or zero-based position.
        requested: usize,
        /// Hard upper bound enforced by the runtime.
        max: usize,
    },

    /// Operation exceeded its configured wall-clock timeout.
    #[error("local runtime operation timed out after {timeout_ms} ms")]
    Timeout {
        /// Applied timeout budget in milliseconds.
        timeout_ms: u64,
    },

    /// Supplied cache or table dimensions were invalid or overflowed.
    #[error("invalid local runtime dimensions: {reason}")]
    InvalidDimensions {
        /// Human-readable validation failure reason.
        reason: String,
    },

    /// Binary asset payload failed structural validation.
    #[error("invalid local runtime asset: {reason}")]
    InvalidAsset {
        /// Human-readable validation failure reason.
        reason: String,
    },

    /// Concurrency semaphore was unexpectedly closed.
    #[error("local runtime concurrency limiter is closed")]
    SemaphoreClosed,
}

/// Validates that a zero-based cache position is strictly less than [`MAX_CONTEXT_TOKENS`].
pub const fn check_context_position(pos: usize) -> Result<(), LocalRuntimeError> {
    if pos >= MAX_CONTEXT_TOKENS {
        return Err(LocalRuntimeError::ContextLimitExceeded {
            requested: pos,
            max: MAX_CONTEXT_TOKENS,
        });
    }
    Ok(())
}

/// Validates that a token count does not exceed [`MAX_CONTEXT_TOKENS`].
pub const fn check_context_length(token_count: usize) -> Result<(), LocalRuntimeError> {
    if token_count > MAX_CONTEXT_TOKENS {
        return Err(LocalRuntimeError::ContextLimitExceeded {
            requested: token_count,
            max: MAX_CONTEXT_TOKENS,
        });
    }
    Ok(())
}

/// Returns the process-wide concurrency limiter capped at [`MAX_CONCURRENT_INFERENCES`].
#[must_use]
pub fn inference_semaphore() -> &'static Arc<Semaphore> {
    static SEMAPHORE: OnceLock<Arc<Semaphore>> = OnceLock::new();
    SEMAPHORE.get_or_init(|| Arc::new(Semaphore::new(MAX_CONCURRENT_INFERENCES)))
}

/// Acquires a permit from [`inference_semaphore`] asynchronously.
pub async fn acquire_inference_permit() -> Result<OwnedSemaphorePermit, LocalRuntimeError> {
    Arc::clone(inference_semaphore())
        .acquire_owned()
        .await
        .map_err(|_| LocalRuntimeError::SemaphoreClosed)
}

/// Attempts to acquire a permit from [`inference_semaphore`] without waiting.
#[must_use]
pub fn try_acquire_inference_permit() -> Option<OwnedSemaphorePermit> {
    Arc::clone(inference_semaphore()).try_acquire_owned().ok()
}

/// Executes `future` under the default [`INFERENCE_TIMEOUT_MS`] deadline.
pub async fn run_with_timeout<F, T>(future: F) -> Result<T, LocalRuntimeError>
where
    F: Future<Output = T>,
{
    run_with_timeout_ms(INFERENCE_TIMEOUT_MS, future).await
}

/// Executes `future` under an explicit wall-clock deadline in milliseconds.
pub async fn run_with_timeout_ms<F, T>(timeout_ms: u64, future: F) -> Result<T, LocalRuntimeError>
where
    F: Future<Output = T>,
{
    tokio::time::timeout(Duration::from_millis(timeout_ms), future)
        .await
        .map_err(|_| LocalRuntimeError::Timeout { timeout_ms })
}

/// Acquires a concurrency permit and executes `future` within [`INFERENCE_TIMEOUT_MS`].
pub async fn run_guarded<F, T>(future: F) -> Result<T, LocalRuntimeError>
where
    F: Future<Output = T>,
{
    run_guarded_with_timeout_ms(INFERENCE_TIMEOUT_MS, future).await
}

/// Acquires a concurrency permit and executes `future` within `timeout_ms`.
pub async fn run_guarded_with_timeout_ms<F, T>(
    timeout_ms: u64,
    future: F,
) -> Result<T, LocalRuntimeError>
where
    F: Future<Output = T>,
{
    run_with_timeout_ms(timeout_ms, async {
        let _permit = acquire_inference_permit().await?;
        Ok::<T, LocalRuntimeError>(future.await)
    })
    .await?
}

/// Encodes an IEEE-754 `f32` into half-precision IEEE-754 binary16 bits
/// using round-to-nearest-even semantics.
///
/// Preserves signed zeros, subnormals, signed infinities, and quiet NaNs.
#[must_use]
pub fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let frac = bits & 0x007F_FFFF;

    if exp == 0xFF {
        return if frac != 0 {
            sign | 0x7E00
        } else {
            sign | 0x7C00
        };
    }

    let unbiased = exp - 127 + 15;

    if unbiased >= 0x1F {
        return sign | 0x7C00;
    }

    if unbiased <= 0 {
        if unbiased < -10 {
            return sign;
        }
        let mant = frac | 0x0080_0000;
        let shift = (14 - unbiased) as u32;
        let half = 1u32 << (shift - 1);
        let rem_mask = (1u32 << shift) - 1;
        let rem = mant & rem_mask;
        let mut h_frac = mant >> shift;
        if rem > half || (rem == half && (h_frac & 1) != 0) {
            h_frac += 1;
        }
        return sign | (h_frac as u16);
    }

    let mut h_exp = unbiased as u16;
    let mut h_frac = frac >> 13;
    let rem = frac & 0x1FFF;
    if rem > 0x1000 || (rem == 0x1000 && (h_frac & 1) != 0) {
        h_frac += 1;
        if h_frac == 0x0400 {
            h_frac = 0;
            h_exp += 1;
            if h_exp >= 0x1F {
                return sign | 0x7C00;
            }
        }
    }
    sign | (h_exp << 10) | (h_frac as u16)
}

/// Decodes half-precision IEEE-754 binary16 bits into an IEEE-754 `f32`.
///
/// Preserves signed zeros, subnormals, signed infinities, and quiet NaNs.
#[must_use]
pub fn f16_to_f32(bits: u16) -> f32 {
    let raw = u32::from(bits);
    let sign = (raw & 0x8000) << 16;
    let exp = (raw >> 10) & 0x1F;
    let frac = raw & 0x03FF;

    let out_bits = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            let mut m = frac;
            let mut e: i32 = -14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03FF;
            let f32_exp = ((e + 127) as u32) << 23;
            sign | f32_exp | (m << 13)
        }
    } else if exp == 0x1F {
        if frac == 0 {
            sign | 0x7F80_0000
        } else {
            sign | 0x7FC0_0000 | (frac << 13)
        }
    } else {
        let f32_exp = (exp + (127 - 15)) << 23;
        sign | f32_exp | (frac << 13)
    };

    f32::from_bits(out_bits)
}

/// Computes the exact byte footprint of a half-precision key-value cache
/// for the given slot dimensions, returning `None` on arithmetic overflow.
#[must_use]
pub fn projected_kv_f16_bytes(slots: usize, max_tokens: usize, width: usize) -> Option<usize> {
    slots
        .checked_mul(max_tokens)?
        .checked_mul(width)?
        .checked_mul(2)? // keys + values
        .checked_mul(size_of::<u16>())
}

/// Compact half-precision key-value cache strictly bounded by [`MAX_CONTEXT_TOKENS`].
#[derive(Debug, Clone)]
pub struct KvCacheF16 {
    slots: usize,
    max_tokens: usize,
    width: usize,
    len: usize,
    keys: Vec<u16>,
    values: Vec<u16>,
}

impl KvCacheF16 {
    /// Allocates a new half-precision key-value cache.
    ///
    /// Rejects zero dimensions, `max_tokens > MAX_CONTEXT_TOKENS`, or size overflow.
    pub fn new(slots: usize, max_tokens: usize, width: usize) -> Result<Self, LocalRuntimeError> {
        if slots == 0 || max_tokens == 0 || width == 0 {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: "slots, max_tokens, and width must all be greater than zero".to_string(),
            });
        }
        check_context_length(max_tokens)?;
        let total = slots
            .checked_mul(max_tokens)
            .and_then(|v| v.checked_mul(width))
            .ok_or_else(|| LocalRuntimeError::InvalidDimensions {
                reason: "cache element count overflowed usize".to_string(),
            })?;
        Ok(Self {
            slots,
            max_tokens,
            width,
            len: 0,
            keys: vec![0u16; total],
            values: vec![0u16; total],
        })
    }

    /// Number of independent cache slots.
    #[must_use]
    pub const fn slots(&self) -> usize {
        self.slots
    }

    /// Configured maximum token positions per slot (`<= MAX_CONTEXT_TOKENS`).
    #[must_use]
    pub const fn max_tokens(&self) -> usize {
        self.max_tokens
    }

    /// Element width per stored key or value vector.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// High-water token count written so far (`max(pos) + 1`).
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if no token positions have been written yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Total backing storage size in bytes for both keys and values.
    #[must_use]
    pub fn byte_size(&self) -> usize {
        (self.keys.len() + self.values.len()) * size_of::<u16>()
    }

    /// Resets the recorded high-water token count to zero without reallocating.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    fn offset(&self, slot: usize, pos: usize) -> Result<usize, LocalRuntimeError> {
        check_context_position(pos)?;
        if pos >= self.max_tokens {
            return Err(LocalRuntimeError::ContextLimitExceeded {
                requested: pos,
                max: self.max_tokens,
            });
        }
        if slot >= self.slots {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!("slot index {slot} out of range (slots = {})", self.slots),
            });
        }
        Ok((slot * self.max_tokens + pos) * self.width)
    }

    /// Encodes and stores `key` and `value` vectors at `(slot, pos)`.
    pub fn write(
        &mut self,
        slot: usize,
        pos: usize,
        key: &[f32],
        value: &[f32],
    ) -> Result<(), LocalRuntimeError> {
        if key.len() != self.width || value.len() != self.width {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "expected key/value width {}, got {}/{}",
                    self.width,
                    key.len(),
                    value.len()
                ),
            });
        }
        let start = self.offset(slot, pos)?;
        let end = start + self.width;
        for (dst, &src) in self.keys[start..end].iter_mut().zip(key.iter()) {
            *dst = f32_to_f16(src);
        }
        for (dst, &src) in self.values[start..end].iter_mut().zip(value.iter()) {
            *dst = f32_to_f16(src);
        }
        self.len = self.len.max(pos + 1);
        Ok(())
    }

    /// Decodes the stored `(key, value)` vectors at `(slot, pos)` into caller buffers.
    pub fn read_into(
        &self,
        slot: usize,
        pos: usize,
        key_out: &mut [f32],
        value_out: &mut [f32],
    ) -> Result<(), LocalRuntimeError> {
        if key_out.len() != self.width || value_out.len() != self.width {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "expected key/value output width {}, got {}/{}",
                    self.width,
                    key_out.len(),
                    value_out.len()
                ),
            });
        }
        let start = self.offset(slot, pos)?;
        let end = start + self.width;
        for (dst, &src) in key_out.iter_mut().zip(self.keys[start..end].iter()) {
            *dst = f16_to_f32(src);
        }
        for (dst, &src) in value_out.iter_mut().zip(self.values[start..end].iter()) {
            *dst = f16_to_f32(src);
        }
        Ok(())
    }

    /// Decodes and returns `(key, value)` vectors at `(slot, pos)`.
    pub fn read(&self, slot: usize, pos: usize) -> Result<(Vec<f32>, Vec<f32>), LocalRuntimeError> {
        let mut key_out = vec![0.0f32; self.width];
        let mut value_out = vec![0.0f32; self.width];
        self.read_into(slot, pos, &mut key_out, &mut value_out)?;
        Ok((key_out, value_out))
    }
}

/// Read-only status payload matching `schema/runtime_assets_status_v050.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeAssetsStatus {
    /// True when all local runtime assets are present, verified, and ready for use.
    pub ready: bool,
    /// Installed runtime asset manifest version string (empty string if not yet fetched).
    pub version: String,
    /// Total on-disk size in bytes of verified runtime assets inside `cache_dir`.
    pub bytes: u64,
    /// Resolved platform cache directory holding verified runtime assets.
    pub cache_dir: String,
    /// True when the compact structured extraction asset is verified and ready.
    pub compact_extract_ready: bool,
    /// True when the static semantic embedding asset is verified and ready.
    pub static_embed_ready: bool,
    /// Most recent fetch or verification error message, or `None` when healthy.
    pub last_error: Option<String>,
}

/// Probes `cache_dir` read-only and returns a [`RuntimeAssetsStatus`] matching
/// `schema/runtime_assets_status_v050.json` without creating or modifying files.
///
/// Reconciles 1-to-1 with the versioned `models/<asset>/<sha256>/<filename>` +
/// `models/<asset>/current.json` layout written by `bs-cli`'s `runtime_fetch`,
/// while keeping compatibility with legacy flat `static_embed` / `compact_extract`
/// + `manifest.json` layouts.
///
/// `compact-extract` is disabled (remote fetch skipped; extraction uses deterministic
/// fallback), so `ready` requires `static_embed_ready` and `last_error.is_none()` while
/// `compact_extract_ready` stays honestly `false` unless a valid `compact-extract` asset
/// is actually present on disk.
#[must_use]
pub fn probe_runtime_assets_status(cache_dir: &Path) -> RuntimeAssetsStatus {
    let mut version = String::new();
    let mut bytes: u64 = 0;
    let mut compact_extract_ready = false;
    let mut static_embed_ready = false;
    let mut last_error: Option<String> = None;

    if cache_dir.is_dir() {
        bytes = dir_total_bytes(cache_dir, STATUS_SCAN_MAX_DEPTH);

        match probe_asset_slot(cache_dir, STATIC_EMBED_ASSET_NAME, STATIC_EMBED_LEGACY_NAME) {
            Ok(Some((ver, is_ready))) => {
                static_embed_ready = is_ready;
                if !ver.is_empty() {
                    version = ver;
                }
            }
            Ok(None) => {}
            Err(err) => {
                if last_error.is_none() {
                    last_error = Some(err);
                }
            }
        }

        match probe_asset_slot(
            cache_dir,
            COMPACT_EXTRACT_ASSET_NAME,
            COMPACT_EXTRACT_LEGACY_NAME,
        ) {
            Ok(Some((ver, is_ready))) => {
                compact_extract_ready = is_ready;
                if version.is_empty() && !ver.is_empty() {
                    version = ver;
                }
            }
            Ok(None) => {}
            Err(err) => {
                if last_error.is_none() {
                    last_error = Some(err);
                }
            }
        }

        let manifest_path = cache_dir.join("manifest.json");
        if manifest_path.is_file() {
            match std::fs::read_to_string(&manifest_path) {
                Ok(raw) => match serde_json::from_str::<serde_json::Value>(&raw) {
                    Ok(val) => {
                        if version.is_empty()
                            && let Some(v) = val.get("version").and_then(serde_json::Value::as_str)
                        {
                            version = v.to_string();
                        }
                    }
                    Err(e) => {
                        last_error = Some(format!("invalid runtime assets manifest: {e}"));
                    }
                },
                Err(e) => {
                    last_error = Some(format!("failed to read runtime assets manifest: {e}"));
                }
            }
        }
    }

    let ready = static_embed_ready && last_error.is_none();
    RuntimeAssetsStatus {
        ready,
        version,
        bytes,
        cache_dir: cache_dir.display().to_string(),
        compact_extract_ready,
        static_embed_ready,
        last_error,
    }
}

fn probe_asset_slot(
    cache_dir: &Path,
    canonical_name: &str,
    legacy_name: &str,
) -> Result<Option<(String, bool)>, String> {
    if let Some(res) = probe_current_pointer(cache_dir, canonical_name)? {
        return Ok(Some(res));
    }
    if let Some(res) = probe_current_pointer(cache_dir, legacy_name)? {
        return Ok(Some(res));
    }
    // Legacy flat file compatibility (`<cache_dir>/static_embed`, `<cache_dir>/compact_extract`).
    if cache_dir.join(legacy_name).is_file() || cache_dir.join(canonical_name).is_file() {
        return Ok(Some((String::new(), true)));
    }
    Ok(None)
}

fn probe_current_pointer(
    cache_dir: &Path,
    asset_dir: &str,
) -> Result<Option<(String, bool)>, String> {
    let slot_dir = cache_dir.join(asset_dir);
    if !slot_dir.is_dir() {
        return Ok(None);
    }
    let pointer_path = slot_dir.join(CURRENT_POINTER_FILENAME);
    let raw = match std::fs::read_to_string(&pointer_path) {
        Ok(content) => content,
        Err(err)
            if matches!(
                err.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(err) => {
            return Err(format!(
                "failed to read asset pointer '{}': {err}",
                pointer_path.display()
            ));
        }
    };

    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("invalid asset pointer '{}': {e}", pointer_path.display()))?;

    let asset = val
        .get("asset")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("asset pointer '{}' missing 'asset'", pointer_path.display()))?;
    if !is_clean_segment(asset) || asset != asset_dir {
        return Err(format!(
            "asset pointer '{}' has mismatched or invalid asset name '{asset}'",
            pointer_path.display()
        ));
    }

    let sha_raw = val
        .get("sha256")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            format!(
                "asset pointer '{}' missing 'sha256'",
                pointer_path.display()
            )
        })?;
    let sha_lower = sha_raw.trim().to_ascii_lowercase();
    if sha_lower.len() != 64 || !sha_lower.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "asset pointer '{}' has invalid sha256 digest",
            pointer_path.display()
        ));
    }

    let filename = val
        .get("filename")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            format!(
                "asset pointer '{}' missing 'filename'",
                pointer_path.display()
            )
        })?;
    if !is_clean_segment(filename) {
        return Err(format!(
            "asset pointer '{}' has invalid filename '{filename}'",
            pointer_path.display()
        ));
    }

    let version = val
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();

    let target_file = cache_dir.join(asset_dir).join(&sha_lower).join(filename);
    let target_meta = std::fs::metadata(&target_file).map_err(|_| {
        format!(
            "asset pointer '{}' references missing file '{}'",
            pointer_path.display(),
            target_file.display()
        )
    })?;
    if !target_meta.is_file() || target_meta.len() == 0 {
        return Err(format!(
            "asset pointer '{}' references empty or non-file target '{}'",
            pointer_path.display(),
            target_file.display()
        ));
    }

    Ok(Some((version, true)))
}

pub(crate) fn is_clean_segment(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains('/')
        && !trimmed.contains('\\')
        && !trimmed.contains("..")
        && !trimmed.contains('\0')
}

fn dir_total_bytes(dir: &Path, depth: u8) -> u64 {
    if depth == 0 {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total: u64 = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            total = total.saturating_add(meta.len());
        } else if meta.is_dir() {
            total = total.saturating_add(dir_total_bytes(&entry.path(), depth - 1));
        }
    }
    total
}
