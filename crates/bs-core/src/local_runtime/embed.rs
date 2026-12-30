#![forbid(unsafe_code)]
//! Pure-Rust static semantic embedding table and vector similarity helpers.
//!
//! Supports two explicit modes:
//! - **`static_embed_int4`**: packed symmetric 4-bit quantized rows (`130 B/row`
//!   = 128 packed coordinate bytes + 2-byte little-endian IEEE-754 `f16` scale)
//!   paired with a pure-Rust [`WordPieceTokenizer`], loadable from either a
//!   SHA-256-verified `BSEM` v1 binary file or streamed row-by-row from an
//!   upstream `F32` `safetensors` checkpoint.
//! - **`deterministic_fallback_hash`**: zero-asset FNV-1a hashed table retained
//!   so ranking degrades gracefully when model assets are absent or offline.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor, Read};
use std::path::Path;
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

use crate::fs_atomic::atomic_write_bytes;

use super::wordpiece::WordPieceTokenizer;
use super::{
    CURRENT_POINTER_FILENAME, LocalRuntimeError, MAX_CONTEXT_TOKENS, STATIC_EMBED_ASSET_NAME,
    STATIC_EMBED_LEGACY_NAME, f16_to_f32, f32_to_f16, is_clean_segment,
};

/// Dimensionality of each static semantic embedding vector.
pub const EMBED_DIM: usize = 256;

/// Number of packed coordinate bytes per token entry (two entries per byte).
pub const PACKED_DATA_BYTES: usize = EMBED_DIM / 2;

/// Number of bytes storing the little-endian half-precision scale factor.
const SCALE_BYTES: usize = 2;

/// Total encoded size in bytes for one vocabulary entry (`128 + 2 = 130`).
pub const EMBED_RECORD_BYTES: usize = PACKED_DATA_BYTES + SCALE_BYTES;

/// Default entry count used by the deterministic zero-asset fallback table.
pub const DEFAULT_FALLBACK_VOCAB: usize = 4_096;

/// Mode identifier when backed by a real quantized `static-embed` table.
pub const EMBED_MODE_STATIC_INT4: &str = "static_embed_int4";

/// Mode identifier when backed by the zero-asset FNV-1a fallback hash table.
pub const EMBED_MODE_FALLBACK: &str = "deterministic_fallback_hash";

/// Magic bytes identifying a Beast Search packed embedding binary (`BSEM` v1).
pub const STATIC_EMBED_MAGIC: &[u8; 4] = b"BSEM";

/// Binary format version for [`STATIC_EMBED_MAGIC`] files.
pub const STATIC_EMBED_FORMAT_VERSION: u16 = 1;

/// Fixed header size for `BSEM` v1 files (`16 B` metadata + `32 B` SHA-256).
pub const STATIC_EMBED_HEADER_BYTES: usize = 48;

/// Canonical filename for a cached packed `int4` static embedding binary.
pub const STATIC_EMBED_PACKED_FILENAME: &str = "static_embed.bsem";

/// Canonical filename for a cached WordPiece vocabulary file.
pub const STATIC_EMBED_VOCAB_FILENAME: &str = "vocab.txt";

/// Canonical filename for an upstream `F32` `safetensors` checkpoint.
pub const STATIC_EMBED_SAFETENSORS_FILENAME: &str = "model.safetensors";

const MAX_STATIC_EMBED_VOCAB: usize = 250_000;
const MAX_SAFETENSORS_HEADER_BYTES: usize = 1024 * 1024;
const ROW_F32_BYTES: usize = EMBED_DIM * size_of::<f32>();

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const FALLBACK_SEED: u64 = 0x51a7_1c0e_badd_cafe;
const NIBBLE_BIAS: i32 = 8;

/// Computes the 64-bit FNV-1a hash of `bytes`.
#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Normalizes `vec` in place to unit L2 length and returns its original norm.
///
/// Leaves zero vectors untouched and returns `0.0`.
#[optimize(speed)]
pub fn l2_normalize(vec: &mut [f32]) -> f32 {
    let norm_sq: f32 = vec.iter().map(|v| v * v).sum();
    if norm_sq <= 0.0 || !norm_sq.is_finite() {
        return 0.0;
    }
    let norm = norm_sq.sqrt();
    let inv = 1.0 / norm;
    for v in vec.iter_mut() {
        *v *= inv;
    }
    norm
}

/// Computes the inner product of `a` and `b` over their shared prefix length.
#[optimize(speed)]
#[must_use]
pub fn dot_product(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(&x, &y)| x * y).sum()
}

/// Computes the cosine similarity between `a` and `b`, clamped to `[-1.0, 1.0]`.
///
/// Returns `0.0` if either vector has zero (or non-finite) magnitude.
#[optimize(speed)]
#[must_use]
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let mut dot = 0.0f32;
    let mut norm_a_sq = 0.0f32;
    let mut norm_b_sq = 0.0f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        norm_a_sq += x * x;
        norm_b_sq += y * y;
    }
    if norm_a_sq <= 0.0 || norm_b_sq <= 0.0 || !norm_a_sq.is_finite() || !norm_b_sq.is_finite() {
        return 0.0;
    }
    let denom = norm_a_sq.sqrt() * norm_b_sq.sqrt();
    if denom <= 0.0 || !denom.is_finite() {
        return 0.0;
    }
    (dot / denom).clamp(-1.0, 1.0)
}

/// Compact packed static semantic embedding table (`130 B/row` `int4` + `f16` scale).
///
/// When a matching [`WordPieceTokenizer`] is attached, [`Self::embed`] pools exact
/// WordPiece subword rows; otherwise it uses FNV-1a hashed lookup so fallback tables
/// work cleanly with zero external model files.
#[derive(Debug, Clone)]
pub struct StaticEmbedTable {
    vocab_size: usize,
    data: Vec<u8>,
    tokenizer: Option<WordPieceTokenizer>,
    is_fallback: bool,
}

impl StaticEmbedTable {
    /// Constructs a table from raw packed bytes.
    ///
    /// Byte length must be non-zero and an exact multiple of [`EMBED_RECORD_BYTES`].
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, LocalRuntimeError> {
        if bytes.is_empty() || !bytes.len().is_multiple_of(EMBED_RECORD_BYTES) {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "embedding table length {} must be a positive multiple of {EMBED_RECORD_BYTES}",
                    bytes.len()
                ),
            });
        }
        let vocab_size = bytes.len() / EMBED_RECORD_BYTES;
        Ok(Self {
            vocab_size,
            data: bytes,
            tokenizer: None,
            is_fallback: false,
        })
    }

    /// Quantizes an `f32` row slice into a packed `int4` table.
    pub fn from_f32_rows(rows: &[[f32; EMBED_DIM]]) -> Result<Self, LocalRuntimeError> {
        if rows.is_empty() || rows.len() > MAX_STATIC_EMBED_VOCAB {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "embedding row count {} must be within 1..={MAX_STATIC_EMBED_VOCAB}",
                    rows.len()
                ),
            });
        }
        let mut data = Vec::with_capacity(rows.len() * EMBED_RECORD_BYTES);
        for row in rows {
            let rec = Self::encode_record(row);
            data.extend_from_slice(&rec);
        }
        Ok(Self {
            vocab_size: rows.len(),
            data,
            tokenizer: None,
            is_fallback: false,
        })
    }

    /// Quantizes a contiguous row-major `[vocab_size, EMBED_DIM]` `f32` slice.
    pub fn from_f32_slice(values: &[f32], vocab_size: usize) -> Result<Self, LocalRuntimeError> {
        if vocab_size == 0 || vocab_size > MAX_STATIC_EMBED_VOCAB {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "embedding vocab_size {vocab_size} must be within 1..={MAX_STATIC_EMBED_VOCAB}"
                ),
            });
        }
        let expected = vocab_size.checked_mul(EMBED_DIM).ok_or_else(|| {
            LocalRuntimeError::InvalidDimensions {
                reason: "embedding element count overflowed usize".to_string(),
            }
        })?;
        if values.len() != expected {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "expected {expected} f32 values for vocab_size={vocab_size}, got {}",
                    values.len()
                ),
            });
        }
        let mut data = Vec::with_capacity(vocab_size * EMBED_RECORD_BYTES);
        for chunk in values.as_chunks::<EMBED_DIM>().0 {
            data.extend_from_slice(&Self::encode_record(chunk));
        }
        Ok(Self {
            vocab_size,
            data,
            tokenizer: None,
            is_fallback: false,
        })
    }

    /// Streams an `F32` `[vocab_size, 256]` `safetensors` checkpoint from `reader`
    /// and quantizes row-by-row into packed `int4` records (`~1 KiB` transient RAM).
    pub fn from_safetensors_reader<R: Read>(reader: &mut R) -> Result<Self, LocalRuntimeError> {
        let mut len_buf = [0u8; 8];
        reader
            .read_exact(&mut len_buf)
            .map_err(|e| LocalRuntimeError::InvalidAsset {
                reason: format!("failed to read safetensors header length: {e}"),
            })?;
        let header_len_u64 = u64::from_le_bytes(len_buf);
        if header_len_u64 == 0 || header_len_u64 > MAX_SAFETENSORS_HEADER_BYTES as u64 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "safetensors header length {header_len_u64} out of bounds (1..={MAX_SAFETENSORS_HEADER_BYTES})"
                ),
            });
        }
        let header_len = header_len_u64 as usize;
        let mut header_bytes = vec![0u8; header_len];
        reader
            .read_exact(&mut header_bytes)
            .map_err(|e| LocalRuntimeError::InvalidAsset {
                reason: format!("failed to read safetensors header: {e}"),
            })?;
        let header: serde_json::Value =
            serde_json::from_slice(&header_bytes).map_err(|e| LocalRuntimeError::InvalidAsset {
                reason: format!("invalid safetensors JSON header: {e}"),
            })?;
        let obj = header
            .as_object()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: "safetensors header must be a JSON object".to_string(),
            })?;

        let (tensor_name, meta) = select_embeddings_tensor(obj)?;
        let dtype = meta
            .get("dtype")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' missing string dtype"),
            })?;
        if dtype != "F32" {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "tensor '{tensor_name}' has unsupported dtype '{dtype}' (expected F32)"
                ),
            });
        }

        let shape = meta
            .get("shape")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' missing shape array"),
            })?;
        if shape.len() != 2 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "tensor '{tensor_name}' expected rank-2 shape [vocab, {EMBED_DIM}], got rank {}",
                    shape.len()
                ),
            });
        }
        let vocab_u64 = shape[0]
            .as_u64()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' invalid vocab dimension"),
            })?;
        let dim_u64 = shape[1]
            .as_u64()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' invalid embedding dimension"),
            })?;
        if dim_u64 != EMBED_DIM as u64 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "tensor '{tensor_name}' dim {dim_u64} does not match EMBED_DIM ({EMBED_DIM})"
                ),
            });
        }
        if vocab_u64 == 0 || vocab_u64 > MAX_STATIC_EMBED_VOCAB as u64 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "tensor '{tensor_name}' vocab_size {vocab_u64} out of bounds (1..={MAX_STATIC_EMBED_VOCAB})"
                ),
            });
        }
        let vocab_size = vocab_u64 as usize;

        let offsets = meta
            .get("data_offsets")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' missing data_offsets"),
            })?;
        if offsets.len() != 2 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' data_offsets must have 2 elements"),
            });
        }
        let start = offsets[0]
            .as_u64()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' invalid start data_offset"),
            })?;
        let end = offsets[1]
            .as_u64()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: format!("tensor '{tensor_name}' invalid end data_offset"),
            })?;
        let expected_bytes = (vocab_size as u64)
            .checked_mul(ROW_F32_BYTES as u64)
            .ok_or_else(|| LocalRuntimeError::InvalidDimensions {
                reason: "safetensors byte length overflowed u64".to_string(),
            })?;
        if end < start || end - start != expected_bytes {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "tensor '{tensor_name}' data_offsets [{start}, {end}] does not match expected {expected_bytes} bytes"
                ),
            });
        }

        if start > 0 {
            let copied =
                io::copy(&mut reader.by_ref().take(start), &mut io::sink()).map_err(|e| {
                    LocalRuntimeError::InvalidAsset {
                        reason: format!(
                            "failed to skip {start} bytes to tensor '{tensor_name}': {e}"
                        ),
                    }
                })?;
            if copied != start {
                return Err(LocalRuntimeError::InvalidAsset {
                    reason: format!("unexpected EOF skipping to tensor '{tensor_name}'"),
                });
            }
        }

        let mut data = Vec::with_capacity(vocab_size * EMBED_RECORD_BYTES);
        let mut raw_row = [0u8; ROW_F32_BYTES];
        let mut f32_row = [0.0f32; EMBED_DIM];
        for row_idx in 0..vocab_size {
            reader
                .read_exact(&mut raw_row)
                .map_err(|e| LocalRuntimeError::InvalidAsset {
                    reason: format!(
                        "unexpected EOF reading safetensors row {row_idx}/{vocab_size}: {e}"
                    ),
                })?;
            for (dst, chunk) in f32_row.iter_mut().zip(raw_row.as_chunks::<4>().0) {
                *dst = f32::from_le_bytes(*chunk);
            }
            data.extend_from_slice(&Self::encode_record(&f32_row));
        }

        Ok(Self {
            vocab_size,
            data,
            tokenizer: None,
            is_fallback: false,
        })
    }

    /// Parses an in-memory `safetensors` checkpoint and quantizes it to `int4`.
    pub fn from_safetensors_bytes(bytes: &[u8]) -> Result<Self, LocalRuntimeError> {
        let mut cursor = Cursor::new(bytes);
        Self::from_safetensors_reader(&mut cursor)
    }

    /// Opens a `safetensors` file and streams it row-by-row into packed `int4`.
    pub fn from_safetensors_file(path: &Path) -> Result<Self, LocalRuntimeError> {
        let file = File::open(path).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to open safetensors file '{}': {e}", path.display()),
        })?;
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        Self::from_safetensors_reader(&mut reader)
    }

    /// Serializes this table into the checksummed `BSEM` v1 binary format.
    #[must_use]
    pub fn save_packed_bytes(&self) -> Vec<u8> {
        let digest = Sha256::digest(&self.data);
        let mut out = Vec::with_capacity(STATIC_EMBED_HEADER_BYTES + self.data.len());
        out.extend_from_slice(STATIC_EMBED_MAGIC);
        out.extend_from_slice(&STATIC_EMBED_FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(EMBED_DIM as u16).to_le_bytes());
        out.extend_from_slice(&(EMBED_RECORD_BYTES as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(self.vocab_size as u32).to_le_bytes());
        out.extend_from_slice(digest.as_slice());
        out.extend_from_slice(&self.data);
        out
    }

    /// Loads and SHA-256-verifies a table from `BSEM` v1 binary bytes.
    pub fn load_packed_bytes(bytes: &[u8]) -> Result<Self, LocalRuntimeError> {
        if bytes.len() < STATIC_EMBED_HEADER_BYTES {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding payload too short: {} < {STATIC_EMBED_HEADER_BYTES}",
                    bytes.len()
                ),
            });
        }
        if &bytes[..4] != STATIC_EMBED_MAGIC {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: "invalid packed embedding magic (expected BSEM)".to_string(),
            });
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != STATIC_EMBED_FORMAT_VERSION {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "unsupported packed embedding format version {version} (expected {STATIC_EMBED_FORMAT_VERSION})"
                ),
            });
        }
        let dim = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
        if dim != EMBED_DIM {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding dim {dim} does not match EMBED_DIM ({EMBED_DIM})"
                ),
            });
        }
        let record_bytes = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        if record_bytes != EMBED_RECORD_BYTES {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding record size {record_bytes} does not match {EMBED_RECORD_BYTES}"
                ),
            });
        }
        let reserved = u16::from_le_bytes([bytes[10], bytes[11]]);
        if reserved != 0 {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!("packed embedding header has non-zero reserved field {reserved}"),
            });
        }
        let vocab_size = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        if vocab_size == 0 || vocab_size > MAX_STATIC_EMBED_VOCAB {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding vocab_size {vocab_size} out of bounds (1..={MAX_STATIC_EMBED_VOCAB})"
                ),
            });
        }
        let expected_payload = vocab_size.checked_mul(EMBED_RECORD_BYTES).ok_or_else(|| {
            LocalRuntimeError::InvalidDimensions {
                reason: "packed embedding size overflowed usize".to_string(),
            }
        })?;
        let payload = &bytes[STATIC_EMBED_HEADER_BYTES..];
        if payload.len() != expected_payload {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding payload length {} does not match expected {expected_payload}",
                    payload.len()
                ),
            });
        }

        let stored_digest = &bytes[16..48];
        let actual_digest = Sha256::digest(payload);
        if actual_digest.as_slice() != stored_digest {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: "packed embedding SHA-256 integrity check failed".to_string(),
            });
        }

        Ok(Self {
            vocab_size,
            data: payload.to_vec(),
            tokenizer: None,
            is_fallback: false,
        })
    }

    /// Atomically writes this table in `BSEM` v1 format to `path`.
    pub fn save_packed_file(&self, path: &Path) -> Result<(), LocalRuntimeError> {
        let bytes = self.save_packed_bytes();
        atomic_write_bytes(path, &bytes).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to write packed embedding '{}': {e}", path.display()),
        })
    }

    /// Reads and verifies a `BSEM` v1 file from disk with bounded size checks.
    pub fn load_packed_file(path: &Path) -> Result<Self, LocalRuntimeError> {
        let meta = fs::metadata(path).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to stat packed embedding '{}': {e}", path.display()),
        })?;
        if !meta.is_file() {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!("packed embedding path '{}' is not a file", path.display()),
            });
        }
        let max_bytes =
            (STATIC_EMBED_HEADER_BYTES + MAX_STATIC_EMBED_VOCAB * EMBED_RECORD_BYTES) as u64;
        if meta.len() < STATIC_EMBED_HEADER_BYTES as u64 || meta.len() > max_bytes {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "packed embedding '{}' size {} out of bounds",
                    path.display(),
                    meta.len()
                ),
            });
        }
        let bytes = fs::read(path).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!("failed to read packed embedding '{}': {e}", path.display()),
        })?;
        Self::load_packed_bytes(&bytes)
    }

    /// Attaches a [`WordPieceTokenizer`] whose vocabulary size must match `self.vocab_size`.
    pub fn attach_tokenizer(
        mut self,
        tokenizer: WordPieceTokenizer,
    ) -> Result<Self, LocalRuntimeError> {
        if tokenizer.len() != self.vocab_size {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "tokenizer vocab len {} does not match embedding table vocab_size {}",
                    tokenizer.len(),
                    self.vocab_size
                ),
            });
        }
        self.tokenizer = Some(tokenizer);
        self.is_fallback = false;
        Ok(self)
    }

    /// Returns the explicit mode label (`"static_embed_int4"` or `"deterministic_fallback_hash"`).
    #[must_use]
    pub const fn mode(&self) -> &'static str {
        if self.is_fallback {
            EMBED_MODE_FALLBACK
        } else {
            EMBED_MODE_STATIC_INT4
        }
    }

    /// Returns `true` only when backed by a real model table with an attached WordPiece tokenizer.
    #[must_use]
    pub const fn is_semantic_model_loaded(&self) -> bool {
        !self.is_fallback && self.tokenizer.is_some()
    }

    /// Returns the attached [`WordPieceTokenizer`], if present.
    #[must_use]
    pub const fn tokenizer(&self) -> Option<&WordPieceTokenizer> {
        self.tokenizer.as_ref()
    }

    /// Generates a deterministic zero-asset fallback table of `vocab_size` entries.
    pub fn deterministic_fallback(vocab_size: usize) -> Result<Self, LocalRuntimeError> {
        if vocab_size == 0 {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: "embedding vocabulary size must be greater than zero".to_string(),
            });
        }
        let total_bytes = vocab_size.checked_mul(EMBED_RECORD_BYTES).ok_or_else(|| {
            LocalRuntimeError::InvalidDimensions {
                reason: "embedding table byte size overflowed usize".to_string(),
            }
        })?;
        let mut data = Vec::with_capacity(total_bytes);
        let mut state = FALLBACK_SEED;
        let unit_scale = f32_to_f16(1.0 / 7.0).to_le_bytes();

        for _ in 0..vocab_size {
            for _ in 0..PACKED_DATA_BYTES {
                state = splitmix64_next(&mut state);
                let lo = (state & 0x0F) as u8;
                let hi = ((state >> 4) & 0x0F) as u8;
                data.push(lo | (hi << 4));
            }
            data.extend_from_slice(&unit_scale);
        }

        Ok(Self {
            vocab_size,
            data,
            tokenizer: None,
            is_fallback: true,
        })
    }

    /// Encodes a `256`-dimensional `f32` vector into a single packed record.
    #[optimize(speed)]
    #[must_use]
    pub fn encode_record(values: &[f32; EMBED_DIM]) -> [u8; EMBED_RECORD_BYTES] {
        let mut max_abs = 0.0f32;
        for &v in values {
            if v.is_finite() {
                let a = v.abs();
                if a > max_abs {
                    max_abs = a;
                }
            }
        }

        let mut record = [0u8; EMBED_RECORD_BYTES];
        if max_abs == 0.0 {
            // Biased midpoint encodes exact zeros across every coordinate.
            record[..PACKED_DATA_BYTES].fill(0x88);
            record[PACKED_DATA_BYTES..].copy_from_slice(&f32_to_f16(0.0).to_le_bytes());
            return record;
        }

        let scale_f16 = f32_to_f16(max_abs / 7.0);
        let eff_scale = f16_to_f32(scale_f16);
        let inv_scale = if eff_scale > 0.0 && eff_scale.is_finite() {
            1.0 / eff_scale
        } else {
            record[..PACKED_DATA_BYTES].fill(0x88);
            record[PACKED_DATA_BYTES..].copy_from_slice(&f32_to_f16(0.0).to_le_bytes());
            return record;
        };

        for (i, dst) in record[..PACKED_DATA_BYTES].iter_mut().enumerate() {
            let v0 = values[i * 2];
            let v1 = values[i * 2 + 1];
            let q0 = quantize_nibble(v0, inv_scale);
            let q1 = quantize_nibble(v1, inv_scale);
            *dst = q0 | (q1 << 4);
        }
        record[PACKED_DATA_BYTES..].copy_from_slice(&scale_f16.to_le_bytes());
        record
    }

    /// Decodes a single packed record into `out`.
    #[optimize(speed)]
    pub fn decode_record_into(
        record: &[u8],
        out: &mut [f32; EMBED_DIM],
    ) -> Result<(), LocalRuntimeError> {
        if record.len() != EMBED_RECORD_BYTES {
            return Err(LocalRuntimeError::InvalidAsset {
                reason: format!(
                    "expected embedding record of {EMBED_RECORD_BYTES} bytes, got {}",
                    record.len()
                ),
            });
        }
        let scale = f16_to_f32(u16::from_le_bytes([
            record[PACKED_DATA_BYTES],
            record[PACKED_DATA_BYTES + 1],
        ]));
        for (i, &packed) in record[..PACKED_DATA_BYTES].iter().enumerate() {
            let lo = i32::from(packed & 0x0F) - NIBBLE_BIAS;
            let hi = i32::from((packed >> 4) & 0x0F) - NIBBLE_BIAS;
            out[i * 2] = (lo as f32) * scale;
            out[i * 2 + 1] = (hi as f32) * scale;
        }
        Ok(())
    }

    /// Decodes the row at `index` into `out`.
    pub fn decode_row_into(
        &self,
        index: usize,
        out: &mut [f32; EMBED_DIM],
    ) -> Result<(), LocalRuntimeError> {
        if index >= self.vocab_size {
            return Err(LocalRuntimeError::InvalidDimensions {
                reason: format!(
                    "embedding row index {index} out of bounds (vocab_size = {})",
                    self.vocab_size
                ),
            });
        }
        Self::decode_record_into(self.record_for_index(index), out)
    }

    /// Number of vocabulary records stored in the table.
    #[must_use]
    pub const fn vocab_size(&self) -> usize {
        self.vocab_size
    }

    /// Backing table size in bytes.
    #[must_use]
    pub const fn byte_size(&self) -> usize {
        self.data.len()
    }

    fn record_for_index(&self, index: usize) -> &[u8] {
        let start = index * EMBED_RECORD_BYTES;
        &self.data[start..start + EMBED_RECORD_BYTES]
    }

    #[optimize(speed)]
    fn accumulate_record(record: &[u8], acc: &mut [f32; EMBED_DIM]) {
        let scale = f16_to_f32(u16::from_le_bytes([
            record[PACKED_DATA_BYTES],
            record[PACKED_DATA_BYTES + 1],
        ]));
        for (i, &packed) in record[..PACKED_DATA_BYTES].iter().enumerate() {
            let lo = i32::from(packed & 0x0F) - NIBBLE_BIAS;
            let hi = i32::from((packed >> 4) & 0x0F) - NIBBLE_BIAS;
            acc[i * 2] += (lo as f32) * scale;
            acc[i * 2 + 1] += (hi as f32) * scale;
        }
    }

    /// Accumulates the decoded vector for vocabulary row `token_id` into `acc`
    /// if `token_id < self.vocab_size`.
    #[optimize(speed)]
    pub fn accumulate_token_id(&self, token_id: usize, acc: &mut [f32; EMBED_DIM]) {
        if token_id < self.vocab_size {
            Self::accumulate_record(self.record_for_index(token_id), acc);
        }
    }

    /// Looks up `token` via FNV-1a hash and accumulates its decoded vector into `acc`.
    #[optimize(speed)]
    pub fn accumulate_token(&self, token: &str, acc: &mut [f32; EMBED_DIM]) {
        let idx = (fnv1a_64(token.as_bytes()) as usize) % self.vocab_size;
        Self::accumulate_record(self.record_for_index(idx), acc);
    }

    /// Computes a deterministic L2-normalized embedding for `text`.
    ///
    /// Uses the attached [`WordPieceTokenizer`] (capped at [`MAX_CONTEXT_TOKENS`])
    /// when loaded; otherwise falls back to FNV-1a hashed word pooling. Returns
    /// the zero vector when `text` yields no tokens.
    #[optimize(speed)]
    #[must_use]
    pub fn embed(&self, text: &str) -> [f32; EMBED_DIM] {
        let mut pooled = [0.0f32; EMBED_DIM];
        let mut count = 0usize;

        if let Some(tokenizer) = &self.tokenizer {
            for token_id in tokenizer.tokenize(text, MAX_CONTEXT_TOKENS) {
                self.accumulate_token_id(token_id, &mut pooled);
                count += 1;
            }
        } else {
            let mut token_buf = String::new();
            for ch in text.chars() {
                if ch.is_alphanumeric() {
                    for lower in ch.to_lowercase() {
                        token_buf.push(lower);
                    }
                } else if !token_buf.is_empty() {
                    self.accumulate_token(&token_buf, &mut pooled);
                    count += 1;
                    token_buf.clear();
                    if count >= MAX_CONTEXT_TOKENS {
                        break;
                    }
                }
            }
            if !token_buf.is_empty() && count < MAX_CONTEXT_TOKENS {
                self.accumulate_token(&token_buf, &mut pooled);
                count += 1;
            }
        }

        if count == 0 {
            return pooled;
        }
        let inv_count = 1.0 / (count as f32);
        for v in &mut pooled {
            *v *= inv_count;
        }
        l2_normalize(&mut pooled);
        pooled
    }

    /// Convenience helper returning cosine similarity between two text snippets.
    #[must_use]
    pub fn similarity(&self, a: &str, b: &str) -> f32 {
        let va = self.embed(a);
        let vb = self.embed(b);
        cosine_similarity(&va, &vb)
    }
}

/// Attempts to load a verified `static-embed` model from `models_dir` using the
/// canonical `models/<asset>/current.json` pointer layout.
///
/// Returns `Ok(None)` gracefully when no `static-embed` pointer is installed.
/// Prefers a pre-packed `static_embed.bsem` binary when present in the active
/// version directory; otherwise streams `model.safetensors` row-by-row into `int4`.
pub fn load_static_embed_from_dir(
    models_dir: &Path,
) -> Result<Option<StaticEmbedTable>, LocalRuntimeError> {
    let mut found = None;
    for asset_dir in [STATIC_EMBED_ASSET_NAME, STATIC_EMBED_LEGACY_NAME] {
        let pointer_path = models_dir.join(asset_dir).join(CURRENT_POINTER_FILENAME);
        if pointer_path.is_file() {
            found = Some((asset_dir, pointer_path));
            break;
        }
    }
    let Some((asset_dir, pointer_path)) = found else {
        return Ok(None);
    };

    let raw = fs::read_to_string(&pointer_path).map_err(|e| LocalRuntimeError::InvalidAsset {
        reason: format!(
            "failed to read static-embed pointer '{}': {e}",
            pointer_path.display()
        ),
    })?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| LocalRuntimeError::InvalidAsset {
            reason: format!(
                "invalid static-embed pointer '{}': {e}",
                pointer_path.display()
            ),
        })?;

    let asset = val
        .get("asset")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| LocalRuntimeError::InvalidAsset {
            reason: format!(
                "static-embed pointer '{}' missing 'asset'",
                pointer_path.display()
            ),
        })?;
    if !is_clean_segment(asset) || asset != asset_dir {
        return Err(LocalRuntimeError::InvalidAsset {
            reason: format!(
                "static-embed pointer '{}' has invalid asset '{asset}'",
                pointer_path.display()
            ),
        });
    }

    let sha_lower = val
        .get("sha256")
        .and_then(serde_json::Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| LocalRuntimeError::InvalidAsset {
            reason: format!(
                "static-embed pointer '{}' has invalid sha256",
                pointer_path.display()
            ),
        })?;

    let filename = val
        .get("filename")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| LocalRuntimeError::InvalidAsset {
            reason: format!(
                "static-embed pointer '{}' missing 'filename'",
                pointer_path.display()
            ),
        })?;
    if !is_clean_segment(filename) {
        return Err(LocalRuntimeError::InvalidAsset {
            reason: format!(
                "static-embed pointer '{}' has invalid filename '{filename}'",
                pointer_path.display()
            ),
        });
    }

    let version_dir = models_dir.join(asset_dir).join(&sha_lower);
    let vocab_path = version_dir.join(STATIC_EMBED_VOCAB_FILENAME);
    let tokenizer = WordPieceTokenizer::from_vocab_file(&vocab_path)?;

    let packed_path = version_dir.join(STATIC_EMBED_PACKED_FILENAME);
    let table = if packed_path.is_file() {
        StaticEmbedTable::load_packed_file(&packed_path)?
    } else {
        let model_path = version_dir.join(filename);
        let lower_name = filename.to_ascii_lowercase();
        if lower_name.ends_with(".bsem") {
            StaticEmbedTable::load_packed_file(&model_path)?
        } else {
            StaticEmbedTable::from_safetensors_file(&model_path)?
        }
    };

    table.attach_tokenizer(tokenizer).map(Some)
}

/// Loads `static-embed` from `models_dir`, falling back gracefully without allocating
/// to the process-wide [`fallback_embedder`] if files are absent or invalid.
#[must_use]
pub fn load_static_embed_or_fallback(models_dir: &Path) -> Cow<'static, StaticEmbedTable> {
    match load_static_embed_from_dir(models_dir) {
        Ok(Some(table)) => Cow::Owned(table),
        Ok(None) | Err(_) => Cow::Borrowed(fallback_embedder()),
    }
}

/// Returns the lazily initialized process-wide deterministic fallback embedder.
#[must_use]
pub fn fallback_embedder() -> &'static StaticEmbedTable {
    static FALLBACK: OnceLock<StaticEmbedTable> = OnceLock::new();
    FALLBACK.get_or_init(|| {
        StaticEmbedTable::deterministic_fallback(DEFAULT_FALLBACK_VOCAB).unwrap_or_else(|_| {
            StaticEmbedTable {
                vocab_size: 1,
                data: vec![0x88u8; EMBED_RECORD_BYTES],
                tokenizer: None,
                is_fallback: true,
            }
        })
    })
}

fn select_embeddings_tensor(
    header: &serde_json::Map<String, serde_json::Value>,
) -> Result<(&str, &serde_json::Map<String, serde_json::Value>), LocalRuntimeError> {
    if let Some((name, val)) = header.get_key_value("embeddings") {
        let obj = val
            .as_object()
            .ok_or_else(|| LocalRuntimeError::InvalidAsset {
                reason: "safetensors 'embeddings' entry must be an object".to_string(),
            })?;
        return Ok((name.as_str(), obj));
    }

    let mut fallback: Option<(&str, &serde_json::Map<String, serde_json::Value>)> = None;
    let mut tensor_count = 0usize;
    for (name, val) in header {
        if name == "__metadata__" {
            continue;
        }
        tensor_count += 1;
        if let Some(obj) = val.as_object() {
            fallback = Some((name.as_str(), obj));
        }
    }
    if tensor_count == 1
        && let Some(entry) = fallback
    {
        return Ok(entry);
    }
    Err(LocalRuntimeError::InvalidAsset {
        reason: "safetensors header must contain 'embeddings' tensor or a single F32 tensor"
            .to_string(),
    })
}

fn quantize_nibble(value: f32, inv_scale: f32) -> u8 {
    if !value.is_finite() {
        return NIBBLE_BIAS as u8;
    }
    let q = (value * inv_scale).round() as i32;
    (q.clamp(-8, 7) + NIBBLE_BIAS) as u8
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
