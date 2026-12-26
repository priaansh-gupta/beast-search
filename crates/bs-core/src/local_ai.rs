//! Optional local AI sidecar hooks for Beast Search (`bs`).
//!
//! Pure safe Rust with zero C FFI, zero bundled model weights, and zero
//! automatic downloads. Local AI defaults to [`LocalAiTier::Off`]; when
//! disabled or when a configured sidecar binary is absent, callers receive a
//! [`LocalAiOutcome::Fallback`] signal so they can degrade gracefully to the
//! pure-Rust `bs-extract` / `BM25F` pipeline.
//!
//! Supported capability profiles:
//! - `compact_extract` (tiered layer slicing for extract / embed / route)
//! - `ocr_mobile` ONNX (standardized mobile OCR pack)
//! - `vision_model` (vision OCR and scene captioning)

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default sidecar invocation timeout in milliseconds (15 seconds).
pub const DEFAULT_TIMEOUT_MS: u64 = 15_000;

/// Default maximum sidecar stdout size in bytes (4 MiB) to prevent OOM.
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

/// Default maximum sidecar stderr bytes captured for diagnostics (64 KiB).
const MAX_STDERR_BYTES: usize = 64 * 1024;

/// Polling interval while waiting for a sidecar process to finish.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Local AI execution tier controlling compact-model slice depth and vision packs.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum LocalAiTier {
    /// Disabled by default; always falls back to pure-Rust extract/BM25F.
    #[default]
    Off,
    /// Minimal footprint: compact extract 2-4 layers (~8-10 MB) + fast/tiny OCR.
    Low,
    /// Balanced footprint: compact extract 10-16 layers (~16-22 MB) + mobile ONNX OCR (~20.4 MB).
    Medium,
    /// Full footprint: compact extract 20 layers (~29 MB) + mobile ONNX OCR (~20.4 MB) + vision model (~21.6 MB).
    High,
}

impl LocalAiTier {
    /// Returns `true` when the tier is anything other than [`LocalAiTier::Off`].
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Lowercase string representation matching serde encoding.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    /// Returns the dynamic resource profile for this tier, or `None` for `Off`.
    #[must_use]
    pub const fn profile(self) -> Option<TierProfile> {
        match self {
            Self::Off => None,
            Self::Low => Some(TierProfile {
                tier: Self::Low,
                compact: CompactSliceSpec {
                    model_name: "compact_extract",
                    min_layers: 2,
                    max_layers: 4,
                    approx_size_mb_min: 8.0,
                    approx_size_mb_max: 10.0,
                },
                vision_packs: &[VisionPackSpec {
                    name: "fast-tiny-ocr",
                    format: "onnx",
                    approx_size_mb: 4.0,
                }],
            }),
            Self::Medium => Some(TierProfile {
                tier: Self::Medium,
                compact: CompactSliceSpec {
                    model_name: "compact_extract",
                    min_layers: 10,
                    max_layers: 16,
                    approx_size_mb_min: 16.0,
                    approx_size_mb_max: 22.0,
                },
                vision_packs: &[VisionPackSpec {
                    name: "ocr_mobile",
                    format: "onnx",
                    approx_size_mb: 20.4,
                }],
            }),
            Self::High => Some(TierProfile {
                tier: Self::High,
                compact: CompactSliceSpec {
                    model_name: "compact_extract",
                    min_layers: 20,
                    max_layers: 20,
                    approx_size_mb_min: 29.0,
                    approx_size_mb_max: 29.0,
                },
                vision_packs: &[
                    VisionPackSpec {
                        name: "ocr_mobile",
                        format: "onnx",
                        approx_size_mb: 20.4,
                    },
                    VisionPackSpec {
                        name: "vision_model",
                        format: "cact",
                        approx_size_mb: 21.6,
                    },
                ],
            }),
        }
    }
}

/// Compact-model layer-slicing specification for a given tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompactSliceSpec {
    pub model_name: &'static str,
    pub min_layers: u8,
    pub max_layers: u8,
    pub approx_size_mb_min: f32,
    pub approx_size_mb_max: f32,
}

/// OCR / vision pack metadata for a given tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisionPackSpec {
    pub name: &'static str,
    pub format: &'static str,
    pub approx_size_mb: f32,
}

/// Complete model/layer profile mapped from a [`LocalAiTier`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TierProfile {
    pub tier: LocalAiTier,
    pub compact: CompactSliceSpec,
    pub vision_packs: &'static [VisionPackSpec],
}

/// Capabilities exposed by optional local AI sidecars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalAiCapability {
    /// Structured content extraction via the compact extract model.
    CompactExtract,
    /// Dense vector embedding via the compact extract model.
    CompactEmbed,
    /// Query / task routing via the compact extract model.
    CompactRoute,
    /// Vision OCR via the optional vision model.
    VisionOcr,
    /// Image scene captioning via the optional vision model.
    SceneCaption,
    /// Dedicated OCR via `ocr_mobile` (or fast/tiny OCR on `Low`).
    DedicatedOcr,
}

impl LocalAiCapability {
    /// Stable snake_case identifier used in the sidecar JSON protocol.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CompactExtract => "compact_extract",
            Self::CompactEmbed => "compact_embed",
            Self::CompactRoute => "compact_route",
            Self::VisionOcr => "vision_ocr",
            Self::SceneCaption => "scene_caption",
            Self::DedicatedOcr => "dedicated_ocr",
        }
    }

    /// Returns whether this capability is enabled at the given tier.
    #[must_use]
    pub const fn is_enabled_for_tier(self, tier: LocalAiTier) -> bool {
        match (self, tier) {
            (_, LocalAiTier::Off) => false,
            (
                Self::CompactExtract | Self::CompactEmbed | Self::CompactRoute | Self::DedicatedOcr,
                LocalAiTier::Low | LocalAiTier::Medium | LocalAiTier::High,
            ) => true,
            (Self::VisionOcr | Self::SceneCaption, LocalAiTier::High) => true,
            (Self::VisionOcr | Self::SceneCaption, LocalAiTier::Low | LocalAiTier::Medium) => false,
        }
    }

    /// Selects the configured sidecar binary path for this capability.
    #[must_use]
    pub fn binary_for(self, config: &LocalAiConfig) -> Option<&Path> {
        match self {
            Self::CompactExtract | Self::CompactRoute => config.extract_bin.as_deref(),
            Self::CompactEmbed => config.embed_bin.as_deref(),
            Self::VisionOcr | Self::SceneCaption | Self::DedicatedOcr => config.ocr_bin.as_deref(),
        }
    }
}

/// Configuration for optional local AI sidecars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalAiConfig {
    /// Execution tier (`off` by default).
    pub tier: LocalAiTier,
    /// Optional path to the OCR/vision sidecar binary (`ocr_mobile` / `vision_model`).
    pub ocr_bin: Option<PathBuf>,
    /// Optional path to the extraction/routing sidecar binary (`compact_extract`).
    pub extract_bin: Option<PathBuf>,
    /// Optional path to the embedding sidecar binary (`compact_extract`).
    pub embed_bin: Option<PathBuf>,
    /// Directory searched for user-placed `.cact` / `.onnx` model files.
    pub models_dir: PathBuf,
    /// Per-call sidecar timeout in milliseconds.
    pub timeout_ms: u64,
}

impl Default for LocalAiConfig {
    fn default() -> Self {
        Self {
            tier: LocalAiTier::Off,
            ocr_bin: None,
            extract_bin: None,
            embed_bin: None,
            models_dir: default_models_dir(),
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}

/// Returns the default user models directory (`~/.beast-search/models`).
#[must_use]
pub fn default_models_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".beast-search").join("models")
}

/// JSON request envelope written to a sidecar's stdin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidecarRequest {
    pub capability: LocalAiCapability,
    pub tier: LocalAiTier,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact_layers: Option<u8>,
    pub payload: serde_json::Value,
}

/// JSON response envelope read from a sidecar's stdout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidecarResponse {
    pub ok: bool,
    #[serde(default)]
    pub output: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub latency_ms: u64,
}

/// Reason a sidecar invocation fell back to pure-Rust `bs-extract` / `BM25F`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallbackReason {
    /// `LocalAiConfig::tier` is `Off`.
    TierOff,
    /// Capability requires a higher tier than configured.
    TierInsufficient {
        capability: LocalAiCapability,
        tier: LocalAiTier,
    },
    /// No binary path was configured for the capability.
    BinaryNotConfigured { capability: LocalAiCapability },
    /// Configured binary path does not exist on disk.
    BinaryMissing { path: PathBuf },
}

/// Result of attempting to run a local AI sidecar capability.
#[derive(Debug, Clone, PartialEq)]
pub enum LocalAiOutcome {
    /// Sidecar executed and returned a valid JSON response.
    Executed(SidecarResponse),
    /// Sidecar was skipped; caller should fall back to pure-Rust `bs-extract` / `BM25F`.
    Fallback(FallbackReason),
}

impl LocalAiOutcome {
    /// Returns `true` if the caller should fall back to pure-Rust processing.
    #[must_use]
    pub const fn is_fallback(&self) -> bool {
        matches!(self, Self::Fallback(_))
    }
}

/// Errors produced when executing a sidecar or verifying model files.
#[derive(Debug, Error)]
pub enum LocalAiError {
    #[error("failed to spawn sidecar `{path}`: {source}")]
    Spawn {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to serialize sidecar request: {0}")]
    SerializeRequest(#[from] serde_json::Error),
    #[error("failed to parse sidecar response JSON: {message}")]
    InvalidResponse { message: String },
    #[error("sidecar I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("sidecar timed out after {timeout_ms} ms")]
    Timeout { timeout_ms: u64 },
    #[error("sidecar output exceeded limit of {limit_bytes} bytes")]
    OutputTooLarge { limit_bytes: usize },
    #[error("sidecar exited with status {code:?}: {stderr}")]
    NonZeroExit { code: Option<i32>, stderr: String },
    #[error("invalid SHA-256 hex digest: `{digest}`")]
    InvalidSha256Hex { digest: String },
}

/// Executes a local AI capability via the configured sidecar binary using
/// [`DEFAULT_MAX_OUTPUT_BYTES`] as the stdout cap.
///
/// Returns [`LocalAiOutcome::Fallback`] (not an error) when local AI is `Off`,
/// the tier does not support the capability, or the sidecar binary is absent.
pub fn run_sidecar(
    config: &LocalAiConfig,
    capability: LocalAiCapability,
    payload: serde_json::Value,
) -> Result<LocalAiOutcome, LocalAiError> {
    run_sidecar_with_max_bytes(config, capability, payload, DEFAULT_MAX_OUTPUT_BYTES)
}

/// Executes a local AI capability with an explicit stdout byte limit.
pub fn run_sidecar_with_max_bytes(
    config: &LocalAiConfig,
    capability: LocalAiCapability,
    payload: serde_json::Value,
    max_output_bytes: usize,
) -> Result<LocalAiOutcome, LocalAiError> {
    if !config.tier.is_enabled() {
        return Ok(LocalAiOutcome::Fallback(FallbackReason::TierOff));
    }

    if !capability.is_enabled_for_tier(config.tier) {
        return Ok(LocalAiOutcome::Fallback(FallbackReason::TierInsufficient {
            capability,
            tier: config.tier,
        }));
    }

    let Some(bin_path) = capability.binary_for(config) else {
        return Ok(LocalAiOutcome::Fallback(
            FallbackReason::BinaryNotConfigured { capability },
        ));
    };

    if !bin_path.is_file() {
        return Ok(LocalAiOutcome::Fallback(FallbackReason::BinaryMissing {
            path: bin_path.to_path_buf(),
        }));
    }

    let compact_layers = match capability {
        LocalAiCapability::CompactExtract
        | LocalAiCapability::CompactEmbed
        | LocalAiCapability::CompactRoute => config.tier.profile().map(|p| p.compact.max_layers),
        LocalAiCapability::VisionOcr
        | LocalAiCapability::SceneCaption
        | LocalAiCapability::DedicatedOcr => None,
    };

    let request = SidecarRequest {
        capability,
        tier: config.tier,
        compact_layers,
        payload,
    };
    let request_bytes = serde_json::to_vec(&request)?;

    let timeout = Duration::from_millis(config.timeout_ms.max(1));
    let mut child = {
        let mut attempts = 0u32;
        loop {
            match Command::new(bin_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => break child,
                // On Linux, parallel test/process forks can briefly inherit a newly written
                // executable's write fd, causing transient ETXTBSY (os error 26).
                Err(source)
                    if source.kind() == io::ErrorKind::ExecutableFileBusy && attempts < 5 =>
                {
                    attempts += 1;
                    std::thread::sleep(Duration::from_millis(10u64 << (attempts - 1)));
                }
                Err(source) => {
                    return Err(LocalAiError::Spawn {
                        path: bin_path.to_path_buf(),
                        source,
                    });
                }
            }
        }
    };

    let stdout_truncated = Arc::new(AtomicBool::new(false));
    let stdout_truncated_reader = Arc::clone(&stdout_truncated);
    let stdout_handle = child.stdout.take().map(|stdout| {
        thread::spawn(move || {
            let res = read_bounded(stdout, max_output_bytes);
            if matches!(res, Ok((_, true))) {
                stdout_truncated_reader.store(true, Ordering::Release);
            }
            res
        })
    });
    let stderr_handle = child
        .stderr
        .take()
        .map(|stderr| thread::spawn(move || read_bounded(stderr, MAX_STDERR_BYTES)));
    let stdin_handle = child.stdin.take().map(|mut stdin| {
        thread::spawn(move || {
            let _ = stdin.write_all(&request_bytes);
            let _ = stdin.write_all(b"\n");
            let _ = stdin.flush();
        })
    });

    let start = Instant::now();
    let status = wait_with_timeout(&mut child, timeout, config.timeout_ms, &stdout_truncated);
    let latency_ms = start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;

    if let Some(h) = stdin_handle {
        let _ = h.join();
    }

    let stdout_res = match stdout_handle {
        Some(h) => h
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("stdout reader thread panicked"))),
        None => Ok((Vec::new(), false)),
    };
    let stderr_bytes = match stderr_handle {
        Some(h) => h
            .join()
            .ok()
            .and_then(Result::ok)
            .map(|(buf, _)| buf)
            .unwrap_or_default(),
        None => Vec::new(),
    };

    let truncated = stdout_truncated.load(Ordering::Acquire) || matches!(stdout_res, Ok((_, true)));
    if truncated {
        let _ = child.kill();
        let _ = child.wait();
        return Err(LocalAiError::OutputTooLarge {
            limit_bytes: max_output_bytes,
        });
    }

    let status = status?;
    let (stdout_bytes, _) = stdout_res?;

    if !status.success() {
        return Err(LocalAiError::NonZeroExit {
            code: status.code(),
            stderr: String::from_utf8_lossy(&stderr_bytes).trim().to_owned(),
        });
    }

    let mut response: SidecarResponse =
        serde_json::from_slice(&stdout_bytes).map_err(|err| LocalAiError::InvalidResponse {
            message: err.to_string(),
        })?;
    if response.latency_ms == 0 {
        response.latency_ms = latency_ms;
    }

    Ok(LocalAiOutcome::Executed(response))
}

fn wait_with_timeout(
    child: &mut Child,
    timeout: Duration,
    timeout_ms: u64,
    stdout_truncated: &AtomicBool,
) -> Result<std::process::ExitStatus, LocalAiError> {
    let deadline = Instant::now() + timeout;
    loop {
        if stdout_truncated.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(LocalAiError::OutputTooLarge { limit_bytes: 0 });
        }
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(LocalAiError::Timeout { timeout_ms });
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Reads up to `limit` bytes from `reader`. Returns `(bytes, truncated)`.
fn read_bounded<R: Read>(mut reader: R, limit: usize) -> io::Result<(Vec<u8>, bool)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(n) => n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) if err.kind() == io::ErrorKind::BrokenPipe => return Ok((buf, false)),
            Err(err) => return Err(err),
        };
        if n == 0 {
            return Ok((buf, false));
        }
        let remaining = limit.saturating_sub(buf.len());
        if n > remaining {
            buf.extend_from_slice(&chunk[..remaining]);
            // Stop immediately; caller kills and waits on child before returning OutputTooLarge.
            return Ok((buf, true));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

/// Metadata for a user-placed model file discovered in `models_dir`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredModel {
    pub path: PathBuf,
    pub file_name: String,
    pub extension: String,
    pub size_bytes: u64,
}

/// Maximum number of model files returned by [`discover_models`].
pub const MAX_DISCOVERED_MODELS: usize = 256;

/// Maximum number of directory entries scanned by [`discover_models`].
const MAX_DISCOVERED_DIR_ENTRIES: usize = 4_096;

/// Discovers user-placed `.cact` and `.onnx` model files inside `models_dir`.
///
/// Returns an empty list if `models_dir` does not exist. Never downloads files.
/// Caps scanned directory entries at `MAX_DISCOVERED_DIR_ENTRIES` and returned
/// models at [`MAX_DISCOVERED_MODELS`].
pub fn discover_models(models_dir: &Path) -> io::Result<Vec<DiscoveredModel>> {
    if !models_dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut models = Vec::new();
    for (seen, entry) in fs::read_dir(models_dir)?.enumerate() {
        if seen >= MAX_DISCOVERED_DIR_ENTRIES || models.len() >= MAX_DISCOVERED_MODELS {
            break;
        }
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_lower = ext.to_ascii_lowercase();
        if ext_lower != "cact" && ext_lower != "onnx" {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        let size_bytes = entry.metadata()?.len();
        models.push(DiscoveredModel {
            path,
            file_name,
            extension: ext_lower,
            size_bytes,
        });
    }

    models.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(models)
}

/// Computes the streaming SHA-256 hex digest (lowercase) of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String, LocalAiError> {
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

/// Verifies a model file's SHA-256 digest against an expected 64-character hex string.
pub fn verify_model_sha256(path: &Path, expected_hex: &str) -> Result<bool, LocalAiError> {
    let normalized = expected_hex.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(LocalAiError::InvalidSha256Hex {
            digest: expected_hex.to_owned(),
        });
    }
    let actual = sha256_file(path)?;
    Ok(actual == normalized)
}

/// Computes the SHA-256 hex digest (lowercase) of an in-memory byte slice.
#[must_use]
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    to_hex_lower(&hasher.finalize())
}

fn to_hex_lower(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Pure-Rust FIPS 180-4 SHA-256 implementation (zero external dependencies).
struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];

    const fn new() -> Self {
        Self {
            state: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);

        if self.buffer_len > 0 {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }

        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }

        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffer_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;

        if self.buffer_len > 56 {
            self.buffer[self.buffer_len..64].fill(0);
            let block = self.buffer;
            self.compress(&block);
            self.buffer_len = 0;
        }

        self.buffer[self.buffer_len..56].fill(0);
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *slot =
                u32::from_be_bytes([block[off], block[off + 1], block[off + 2], block[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;

        for (k, wi) in Self::K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(*k)
                .wrapping_add(*wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn make_temp_dir(prefix: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("bs_local_ai_{prefix}_{}_{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn default_config_is_off_with_expected_defaults() {
        let cfg = LocalAiConfig::default();
        assert_eq!(cfg.tier, LocalAiTier::Off);
        assert!(!cfg.tier.is_enabled());
        assert_eq!(cfg.ocr_bin, None);
        assert_eq!(cfg.extract_bin, None);
        assert_eq!(cfg.embed_bin, None);
        assert_eq!(cfg.timeout_ms, DEFAULT_TIMEOUT_MS);
        assert!(
            cfg.models_dir
                .ends_with(Path::new(".beast-search").join("models"))
        );
    }

    #[test]
    fn tier_serde_lowercase_and_config_default_fields() {
        let json = r#"{"tier":"medium"}"#;
        let cfg: LocalAiConfig = serde_json::from_str(json).expect("deserialize");
        assert_eq!(cfg.tier, LocalAiTier::Medium);
        assert_eq!(cfg.timeout_ms, DEFAULT_TIMEOUT_MS);
        assert_eq!(serde_json::to_string(&LocalAiTier::Off).unwrap(), "\"off\"");
        assert_eq!(serde_json::to_string(&LocalAiTier::Low).unwrap(), "\"low\"");
        assert_eq!(
            serde_json::to_string(&LocalAiTier::Medium).unwrap(),
            "\"medium\""
        );
        assert_eq!(
            serde_json::to_string(&LocalAiTier::High).unwrap(),
            "\"high\""
        );
    }

    #[test]
    fn tier_profiles_map_compact_extract_and_standard_ocr() {
        assert!(LocalAiTier::Off.profile().is_none());

        let low = LocalAiTier::Low.profile().unwrap();
        assert_eq!(low.compact.model_name, "compact_extract");
        assert_eq!((low.compact.min_layers, low.compact.max_layers), (2, 4));
        assert_eq!(low.vision_packs.len(), 1);
        assert_eq!(low.vision_packs[0].name, "fast-tiny-ocr");

        let medium = LocalAiTier::Medium.profile().unwrap();
        assert_eq!(medium.compact.model_name, "compact_extract");
        assert_eq!(
            (medium.compact.min_layers, medium.compact.max_layers),
            (10, 16)
        );
        assert_eq!(medium.vision_packs.len(), 1);
        assert_eq!(medium.vision_packs[0].name, "ocr_mobile");
        assert!((medium.vision_packs[0].approx_size_mb - 20.4).abs() < 0.01);

        let high = LocalAiTier::High.profile().unwrap();
        assert_eq!(high.compact.model_name, "compact_extract");
        assert_eq!((high.compact.min_layers, high.compact.max_layers), (20, 20));
        assert_eq!(high.vision_packs.len(), 2);
        assert_eq!(high.vision_packs[0].name, "ocr_mobile");
        assert_eq!(high.vision_packs[1].name, "vision_model");
        assert!((high.vision_packs[1].approx_size_mb - 21.6).abs() < 0.01);
        assert!(high.vision_packs.iter().all(|p| !p.name.contains("v4")));
    }

    #[test]
    fn capability_routing_and_tier_gating() {
        let cfg = LocalAiConfig {
            tier: LocalAiTier::High,
            ocr_bin: Some(PathBuf::from("ocr-sidecar")),
            extract_bin: Some(PathBuf::from("extract-sidecar")),
            embed_bin: Some(PathBuf::from("embed-sidecar")),
            ..Default::default()
        };

        assert_eq!(
            LocalAiCapability::CompactExtract.binary_for(&cfg),
            Some(Path::new("extract-sidecar"))
        );
        assert_eq!(
            LocalAiCapability::CompactRoute.binary_for(&cfg),
            Some(Path::new("extract-sidecar"))
        );
        assert_eq!(
            LocalAiCapability::CompactEmbed.binary_for(&cfg),
            Some(Path::new("embed-sidecar"))
        );
        assert_eq!(
            LocalAiCapability::DedicatedOcr.binary_for(&cfg),
            Some(Path::new("ocr-sidecar"))
        );
        assert_eq!(
            LocalAiCapability::VisionOcr.binary_for(&cfg),
            Some(Path::new("ocr-sidecar"))
        );
        assert_eq!(
            LocalAiCapability::SceneCaption.binary_for(&cfg),
            Some(Path::new("ocr-sidecar"))
        );

        assert!(!LocalAiCapability::CompactExtract.is_enabled_for_tier(LocalAiTier::Off));
        assert!(LocalAiCapability::DedicatedOcr.is_enabled_for_tier(LocalAiTier::Low));
        assert!(!LocalAiCapability::VisionOcr.is_enabled_for_tier(LocalAiTier::Medium));
        assert!(LocalAiCapability::VisionOcr.is_enabled_for_tier(LocalAiTier::High));
        assert!(!LocalAiCapability::SceneCaption.is_enabled_for_tier(LocalAiTier::Medium));
        assert!(LocalAiCapability::SceneCaption.is_enabled_for_tier(LocalAiTier::High));
    }

    #[test]
    fn fallback_when_off_insufficient_unconfigured_or_missing() {
        let off_cfg = LocalAiConfig::default();
        let outcome = run_sidecar(
            &off_cfg,
            LocalAiCapability::CompactExtract,
            serde_json::json!({"text": "hello"}),
        )
        .expect("off returns fallback");
        assert_eq!(outcome, LocalAiOutcome::Fallback(FallbackReason::TierOff));

        let med_cfg = LocalAiConfig {
            tier: LocalAiTier::Medium,
            ..Default::default()
        };
        let outcome = run_sidecar(
            &med_cfg,
            LocalAiCapability::VisionOcr,
            serde_json::json!({}),
        )
        .expect("insufficient tier returns fallback");
        assert_eq!(
            outcome,
            LocalAiOutcome::Fallback(FallbackReason::TierInsufficient {
                capability: LocalAiCapability::VisionOcr,
                tier: LocalAiTier::Medium,
            })
        );

        let unconf = run_sidecar(
            &med_cfg,
            LocalAiCapability::CompactExtract,
            serde_json::json!({}),
        )
        .expect("unconfigured returns fallback");
        assert_eq!(
            unconf,
            LocalAiOutcome::Fallback(FallbackReason::BinaryNotConfigured {
                capability: LocalAiCapability::CompactExtract,
            })
        );

        let missing_path = PathBuf::from("nonexistent_beast_sidecar_binary_12345");
        let missing_cfg = LocalAiConfig {
            tier: LocalAiTier::Medium,
            extract_bin: Some(missing_path.clone()),
            ..Default::default()
        };
        let missing = run_sidecar(
            &missing_cfg,
            LocalAiCapability::CompactExtract,
            serde_json::json!({}),
        )
        .expect("missing returns fallback");
        assert_eq!(
            missing,
            LocalAiOutcome::Fallback(FallbackReason::BinaryMissing { path: missing_path })
        );
    }

    #[test]
    fn sha256_matches_nist_vectors_and_verifies_files() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );

        let dir = make_temp_dir("models");
        let onnx = dir.join("ocr-mobile.onnx");
        let cact = dir.join("vision-model.cact");
        let ignored = dir.join("notes.txt");
        fs::write(&onnx, b"abc").unwrap();
        fs::write(&cact, b"vision-bytes").unwrap();
        fs::write(&ignored, b"ignore").unwrap();

        let found = discover_models(&dir).expect("discover models");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].file_name, "ocr-mobile.onnx");
        assert_eq!(found[1].file_name, "vision-model.cact");
        assert_eq!(found[0].size_bytes, 3);

        assert!(
            verify_model_sha256(
                &onnx,
                "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
            )
            .unwrap()
        );
        assert!(
            !verify_model_sha256(
                &onnx,
                "0000000000000000000000000000000000000000000000000000000000000000"
            )
            .unwrap()
        );
        assert!(matches!(
            verify_model_sha256(&onnx, "not-a-digest"),
            Err(LocalAiError::InvalidSha256Hex { .. })
        ));

        let missing_dir = dir.join("does-not-exist");
        assert!(discover_models(&missing_dir).unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    fn write_mock_script(dir: &Path, name: &str, body_win: &str, body_unix: &str) -> PathBuf {
        #[cfg(windows)]
        {
            let _ = body_unix;
            let path = dir.join(format!("{name}.cmd"));
            {
                let mut file = File::create(&path).expect("create mock cmd");
                file.write_all(body_win.as_bytes()).expect("write mock cmd");
                file.sync_all().expect("sync mock cmd");
            }
            path
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = body_win;
            let tmp = dir.join(format!(".{name}.sh.tmp"));
            let path = dir.join(format!("{name}.sh"));
            {
                let mut file = File::create(&tmp).expect("create mock sh");
                file.write_all(body_unix.as_bytes()).expect("write mock sh");
                file.sync_all().expect("sync mock sh");
            }
            let mut perms = fs::metadata(&tmp).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&tmp, perms).unwrap();
            fs::rename(&tmp, &path).expect("rename mock sh");
            path
        }
    }

    #[test]
    fn mock_sidecar_executes_json_contract() {
        let dir = make_temp_dir("mock_ok");
        let script = write_mock_script(
            &dir,
            "ok_sidecar",
            "@echo off\r\necho {\"ok\":true,\"output\":{\"summary\":\"mocked\"},\"latency_ms\":7}\r\n",
            "#!/bin/sh\necho '{\"ok\":true,\"output\":{\"summary\":\"mocked\"},\"latency_ms\":7}'\n",
        );

        let cfg = LocalAiConfig {
            tier: LocalAiTier::Medium,
            extract_bin: Some(script),
            timeout_ms: 5_000,
            ..Default::default()
        };

        let outcome = run_sidecar(
            &cfg,
            LocalAiCapability::CompactExtract,
            serde_json::json!({"html": "<p>hi</p>"}),
        )
        .expect("mock sidecar succeeds");

        match outcome {
            LocalAiOutcome::Executed(resp) => {
                assert!(resp.ok);
                assert_eq!(resp.output["summary"], "mocked");
                assert_eq!(resp.latency_ms, 7);
            }
            LocalAiOutcome::Fallback(reason) => panic!("unexpected fallback: {reason:?}"),
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mock_sidecar_enforces_output_size_limit() {
        let dir = make_temp_dir("mock_oom");
        let big = "a".repeat(256);
        let win_body = format!("@echo off\r\necho {{\"ok\":true,\"output\":\"{big}\"}}\r\n");
        let unix_body = format!("#!/bin/sh\necho '{{\"ok\":true,\"output\":\"{big}\"}}'\n");
        let script = write_mock_script(&dir, "big_sidecar", &win_body, &unix_body);

        let cfg = LocalAiConfig {
            tier: LocalAiTier::Low,
            extract_bin: Some(script),
            timeout_ms: 5_000,
            ..Default::default()
        };

        let err = run_sidecar_with_max_bytes(
            &cfg,
            LocalAiCapability::CompactRoute,
            serde_json::json!({}),
            64,
        )
        .expect_err("must reject oversized output");

        assert!(matches!(
            err,
            LocalAiError::OutputTooLarge { limit_bytes: 64 }
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mock_sidecar_enforces_timeout() {
        let dir = make_temp_dir("mock_timeout");
        let script = write_mock_script(
            &dir,
            "slow_sidecar",
            "@echo off\r\nping -n 6 127.0.0.1 >nul\r\n",
            "#!/bin/sh\nsleep 5\n",
        );

        let cfg = LocalAiConfig {
            tier: LocalAiTier::Low,
            extract_bin: Some(script),
            timeout_ms: 150,
            ..Default::default()
        };

        let err = run_sidecar(
            &cfg,
            LocalAiCapability::CompactExtract,
            serde_json::json!({}),
        )
        .expect_err("must time out");

        assert!(matches!(err, LocalAiError::Timeout { timeout_ms: 150 }));

        let _ = fs::remove_dir_all(&dir);
    }
}
