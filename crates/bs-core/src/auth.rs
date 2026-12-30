#![forbid(unsafe_code)]
//! Fail-closed optional read-only social credential management.
//!
//! Backed by audited pure-Rust crates:
//! - `keyring` v4 modular native OS credential stores (no `sync-secret-service`/`libdbus-1-dev`)
//! - `chacha20poly1305` AEAD encryption/decryption for sealed `auth.enc` records
//! - `getrandom` CSPRNG 32-byte master keys and 12-byte random nonces
//! - `hmac` + `sha2` RFC 2104 / RFC 4231 `HMAC-SHA256`
//! - `zeroize` (`Zeroize` / `Zeroizing`) memory wiping for secret material
//! - Redacted `Debug` implementations (including Rust `1.101` `DebugStruct::field_with`)
//! - Fail-closed storage: without an active keyring backend, credentials are refused with
//!   [`AuthError::KeyringUnavailable`] unless `allow_plaintext_auth_file` is explicitly enabled
//!   (emitting [`PLAINTEXT_STORAGE_WARNING`] and restricting permissions best-effort via POSIX
//!   `0600` or Windows `icacls` current-user SID ACLs).

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit as AeadKeyInit, Nonce};
use hmac::{Hmac, KeyInit as MacKeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;
use zeroize::{Zeroize, Zeroizing};

use crate::download_verify::to_hex_lower;
use crate::fs_atomic::{next_temp_nonce, rename_with_retry};
pub use crate::paths::default_auth_dir;

type HmacSha256 = Hmac<Sha256>;

/// Supported optional read-only non-YouTube social platforms.
pub const SUPPORTED_AUTH_PLATFORMS: &[&str] = &["x", "instagram", "linkedin", "facebook", "tiktok"];

/// Prefix for BYO custom source credential identifiers (`source:<id>`).
pub const SOURCE_AUTH_PREFIX: &str = "source:";

/// Maximum allowed length for a custom source identifier (`[a-z0-9][a-z0-9_-]{0,63}`).
pub const MAX_SOURCE_ID_LEN: usize = 64;

/// Informational warning displayed for custom BYO source credentials.
pub const CUSTOM_SOURCE_AUTH_WARNING: &str = "Custom source credentials are stored via OS keyring / AEAD-sealed auth.enc when available. Beast Search never logs or displays raw credentials.";

/// Mandatory warning displayed whenever optional social authentication is inspected or configured.
pub const BURNER_WARNING: &str = "WARNING: Optional read-only social authentication is unofficial and may violate platform Terms of Service, trigger rate limits, or result in account suspension. Use ONLY a dedicated burner account — never your primary account. Beast Search never logs or displays raw credentials.";

/// Loud warning emitted when explicit plaintext file fallback storage is enabled.
pub const PLAINTEXT_STORAGE_WARNING: &str = "WARNING: Storing credentials in a plaintext local file because --allow-plaintext-auth-file was explicitly set and no OS keyring backend is available. File permissions were restricted to the current user (best-effort), but plaintext storage is less secure than an OS keyring.";

/// OS keyring service namespace used by Beast Search.
pub const KEYRING_SERVICE_NAME: &str = "beast-search";

/// OS keyring account key holding the 32-byte AEAD master key for `auth.enc`.
pub const MASTER_KEY_ACCOUNT: &str = "auth-enc-master-key";

/// Required master key length in bytes for `ChaCha20-Poly1305`.
pub const AEAD_KEY_LEN: usize = 32;

/// Required nonce length in bytes for `ChaCha20-Poly1305`.
pub const AEAD_NONCE_LEN: usize = 12;

/// Authentication tag length in bytes for `ChaCha20-Poly1305`.
pub const AEAD_TAG_LEN: usize = 16;

/// Envelope magic bytes for sealed `auth.enc` credential files.
pub const AUTH_ENC_MAGIC: &[u8; 4] = b"BSAE";

/// Envelope schema version for sealed `auth.enc` credential files.
pub const AUTH_ENC_VERSION: u8 = 1;

/// Minimum valid sealed `auth.enc` length (`magic + version + nonce + tag`).
const AUTH_ENC_MIN_LEN: usize = AUTH_ENC_MAGIC.len() + 1 + AEAD_NONCE_LEN + AEAD_TAG_LEN;

/// Truncated lowercase hex length for [`account_hash`] (16 hex chars = 64 bits).
pub const ACCOUNT_HASH_HEX_LEN: usize = 16;

/// Hard maximum credential payload size in bytes (64 KiB).
pub const MAX_SECRET_BYTES: usize = 64 * 1024;

/// Current metadata record schema version.
pub const AUTH_METADATA_VERSION: u32 = 1;

/// Domain separation key for [`account_hash`].
const ACCOUNT_HASH_DOMAIN: &[u8] = b"beast-search:auth:account-hash:v1";

/// Domain separation key for [`AuthMetadata::record_mac`].
const RECORD_MAC_DOMAIN: &[u8] = b"beast-search:auth:record-mac:v1";

/// Maximum file size eligible for best-effort zero-overwrite before deletion (1 MiB).
const MAX_WIPE_FILE_BYTES: u64 = 1024 * 1024;

/// Errors produced by optional social authentication operations.
#[derive(Debug, Error)]
pub enum AuthError {
    /// No active OS keyring backend is available and plaintext fallback was not allowed.
    #[error("OS keyring is unavailable: {0}")]
    KeyringUnavailable(String),

    /// Supplied platform is not in [`SUPPORTED_AUTH_PLATFORMS`].
    #[error(
        "unsupported social auth platform '{0}' (supported: x, instagram, linkedin, facebook, tiktok)"
    )]
    UnsupportedPlatform(String),

    /// Explicit `--accept-tos` acknowledgement was not provided.
    #[error(
        "explicit Terms of Service acknowledgement (--accept-tos) is required before storing credentials for '{platform}'"
    )]
    TosNotAccepted {
        /// Canonical platform slug.
        platform: String,
    },

    /// Credential input was empty or whitespace-only.
    #[error("credential payload is empty")]
    EmptyCredential,

    /// Credential input exceeded [`MAX_SECRET_BYTES`].
    #[error("credential payload exceeds maximum size of {max_bytes} bytes")]
    CredentialTooLarge {
        /// Enforced byte limit.
        max_bytes: usize,
    },

    /// No stored auth record exists for the requested platform.
    #[error("no credentials configured for platform '{0}'")]
    NotConfigured(String),

    /// Integrity or account-hash verification failed.
    #[error("credential verification failed for '{platform}': {reason}")]
    VerificationFailed {
        /// Canonical platform slug.
        platform: String,
        /// Non-secret failure reason.
        reason: String,
    },

    /// Invalid CLI/caller input (mutually exclusive flags, non-UTF-8 secret, etc.).
    #[error("invalid auth input: {0}")]
    InvalidInput(String),

    /// Pluggable AEAD cipher backend error.
    #[error("cipher operation failed: {0}")]
    CipherError(String),

    /// Filesystem I/O error.
    #[error("auth storage I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Metadata JSON serialization/deserialization error.
    #[error("auth metadata serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

impl AuthError {
    /// Stable machine-readable error code for structured envelopes.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::KeyringUnavailable(_) => "KEYRING_UNAVAILABLE",
            Self::UnsupportedPlatform(_) => "UNSUPPORTED_PLATFORM",
            Self::TosNotAccepted { .. } => "TOS_NOT_ACCEPTED",
            Self::EmptyCredential => "EMPTY_CREDENTIAL",
            Self::CredentialTooLarge { .. } => "CREDENTIAL_TOO_LARGE",
            Self::NotConfigured(_) => "AUTH_NOT_CONFIGURED",
            Self::VerificationFailed { .. } => "AUTH_VERIFICATION_FAILED",
            Self::InvalidInput(_) => "INVALID_ARGS",
            Self::CipherError(_) => "AUTH_CIPHER_ERROR",
            Self::Io(_) => "AUTH_IO_ERROR",
            Self::Json(_) => "AUTH_SERIALIZATION_ERROR",
        }
    }
}

/// Overwrites a mutable byte slice with zeros using audited `zeroize`.
pub fn wipe_bytes(buf: &mut [u8]) {
    buf.zeroize();
}

/// Generates a 32-byte CSPRNG master key wrapped in [`Zeroizing`].
///
/// # Errors
///
/// Returns [`AuthError::CipherError`] if the OS CSPRNG fails.
pub fn generate_master_key() -> Result<Zeroizing<[u8; AEAD_KEY_LEN]>, AuthError> {
    let mut key = Zeroizing::new([0u8; AEAD_KEY_LEN]);
    getrandom::fill(&mut key[..])
        .map_err(|err| AuthError::CipherError(format!("OS CSPRNG unavailable: {err}")))?;
    Ok(key)
}

/// Generates a random 12-byte CSPRNG nonce for `ChaCha20-Poly1305`.
///
/// # Errors
///
/// Returns [`AuthError::CipherError`] if the OS CSPRNG fails.
pub fn generate_nonce() -> Result<[u8; AEAD_NONCE_LEN], AuthError> {
    let mut nonce = [0u8; AEAD_NONCE_LEN];
    getrandom::fill(&mut nonce)
        .map_err(|err| AuthError::CipherError(format!("OS CSPRNG unavailable: {err}")))?;
    Ok(nonce)
}

/// Sensitive credential wrapper that redacts `Debug`/`Display` and zeroizes memory on drop.
///
/// Intentionally does NOT implement `serde::Serialize` so raw secrets cannot be emitted
/// accidentally in JSON status responses.
pub struct SecretString {
    bytes: Zeroizing<Vec<u8>>,
}

impl SecretString {
    /// Wraps an owned or borrowed UTF-8 secret string.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            bytes: Zeroizing::new(value.into().into_bytes()),
        }
    }

    /// Wraps raw secret bytes.
    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self {
            bytes: Zeroizing::new(bytes),
        }
    }

    /// Validates UTF-8 and wraps raw secret bytes, wiping the buffer on error.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::InvalidInput`] if `bytes` is not valid UTF-8.
    pub fn from_utf8_bytes(mut bytes: Vec<u8>) -> Result<Self, AuthError> {
        if std::str::from_utf8(&bytes).is_err() {
            wipe_bytes(&mut bytes);
            return Err(AuthError::InvalidInput(
                "credential payload must be valid UTF-8".to_string(),
            ));
        }
        Ok(Self {
            bytes: Zeroizing::new(bytes),
        })
    }

    /// Returns the raw secret bytes (use sparingly; never log or serialize).
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Exposes the secret as `&str` if valid UTF-8.
    ///
    /// # Errors
    ///
    /// Returns `std::str::Utf8Error` if constructed from non-UTF-8 bytes.
    pub fn expose_secret(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.bytes)
    }

    /// Length of the wrapped secret in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Returns `true` when the wrapped secret has zero bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Explicitly overwrites and clears the wrapped secret in place.
    pub fn clear(&mut self) {
        self.bytes.zeroize();
        self.bytes.clear();
    }
}

impl Clone for SecretString {
    fn clone(&self) -> Self {
        Self {
            bytes: self.bytes.clone(),
        }
    }
}

impl std::fmt::Debug for SecretString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl std::fmt::Display for SecretString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Auth configuration container with redacted `Debug` output using `DebugStruct::field_with`.
///
/// Guarantees `{:?}` NEVER prints secret credential bytes or master key material.
#[derive(Clone)]
pub struct AuthConfig {
    /// Canonical platform name.
    pub platform: String,
    /// Local auth storage directory.
    pub auth_dir: PathBuf,
    /// Active storage backend mode.
    pub storage_mode: StorageMode,
    /// Explicit Terms of Service acknowledgement.
    pub accept_tos: bool,
    /// Explicit plaintext fallback opt-in.
    pub allow_plaintext_auth_file: bool,
    /// Optional secret credential payload (always redacted in `Debug`).
    pub secret: Option<SecretString>,
    /// Optional 32-byte AEAD master key (always redacted in `Debug`).
    pub master_key: Option<Zeroizing<[u8; AEAD_KEY_LEN]>>,
}

impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("platform", &self.platform)
            .field("auth_dir", &self.auth_dir)
            .field("storage_mode", &self.storage_mode)
            .field("accept_tos", &self.accept_tos)
            .field("allow_plaintext_auth_file", &self.allow_plaintext_auth_file)
            .field_with("secret", |fmt| {
                if self.secret.is_some() {
                    fmt.write_str("[REDACTED]")
                } else {
                    fmt.write_str("None")
                }
            })
            .field_with("master_key", |fmt| {
                if self.master_key.is_some() {
                    fmt.write_str("[REDACTED]")
                } else {
                    fmt.write_str("None")
                }
            })
            .finish()
    }
}

/// Computes RFC 2104 / RFC 4231 `HMAC-SHA256` using the audited `hmac` and `sha2` crates.
#[must_use]
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut mac = <HmacSha256 as MacKeyInit>::new_from_slice(key)
        .expect("HMAC-SHA256 accepts keys of any size");
    mac.update(message);
    let mut out = [0u8; 32];
    let bytes = mac.finalize().into_bytes();
    out.copy_from_slice(bytes.as_slice());
    out
}

/// Computes lowercase hexadecimal RFC 2104 `HMAC-SHA256`.
#[must_use]
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    let mut digest = hmac_sha256(key, message);
    let hex = to_hex_lower(&digest);
    wipe_bytes(&mut digest);
    hex
}

/// Computes a non-reversible truncated lowercase hex fingerprint for a credential secret.
///
/// Uses domain-separated `HMAC-SHA256` and returns only the first [`ACCOUNT_HASH_HEX_LEN`]
/// hex characters so raw credentials are never stored in status outputs or logs.
#[must_use]
pub fn account_hash(secret: &[u8]) -> String {
    let mut hex = hmac_sha256_hex(ACCOUNT_HASH_DOMAIN, secret);
    hex.truncate(ACCOUNT_HASH_HEX_LEN);
    hex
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

/// Pluggable OS keyring backend abstraction (allows linking `keyring` later with zero core deps).
pub trait KeyringBackend: Send + Sync {
    /// Returns `true` if a live OS keyring backend is available for storage operations.
    fn is_available(&self) -> bool;

    /// Stores `secret` under `(service, account)` in the OS keyring.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::KeyringUnavailable`] or backend-specific errors.
    fn store_secret(
        &self,
        service: &str,
        account: &str,
        secret: &SecretString,
    ) -> Result<(), AuthError>;

    /// Loads the stored secret for `(service, account)`, or `Ok(None)` if absent.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::KeyringUnavailable`] or backend-specific errors.
    fn load_secret(&self, service: &str, account: &str) -> Result<Option<SecretString>, AuthError>;

    /// Deletes `(service, account)` if present, returning `Ok(true)` if an entry was removed.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::KeyringUnavailable`] or backend-specific errors.
    fn delete_secret(&self, service: &str, account: &str) -> Result<bool, AuthError>;
}

/// Native OS keyring backend powered by `keyring` v4 (`v1` modular native stores).
///
/// Uses Windows Credential Manager on Windows, Keychain Services on macOS, and pure-Rust
/// `zbus` Secret Service on Linux/Unix (zero `sync-secret-service`/`libdbus-1-dev` C FFI).
/// Fails closed with [`AuthError::KeyringUnavailable`] when no store is available
/// (`NoDefaultStore`, `NoStorageAccess`, `PlatformFailure`, `NotSupportedByStore`).
#[derive(Debug, Default, Clone, Copy)]
pub struct OsKeyring;

impl OsKeyring {
    /// Creates a new [`OsKeyring`] handle.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// Maps a [`keyring::Error`] into a non-secret [`AuthError`].
fn map_keyring_error(err: keyring::Error) -> AuthError {
    match err {
        keyring::Error::NoDefaultStore => {
            AuthError::KeyringUnavailable("no default OS credential store is available".to_string())
        }
        keyring::Error::NoStorageAccess(_) => {
            AuthError::KeyringUnavailable("OS credential store access denied or locked".to_string())
        }
        keyring::Error::PlatformFailure(_) => {
            AuthError::KeyringUnavailable("OS credential store platform failure".to_string())
        }
        keyring::Error::NotSupportedByStore(_) => AuthError::KeyringUnavailable(
            "operation not supported by OS credential store".to_string(),
        ),
        keyring::Error::BadEncoding(mut bytes) => {
            wipe_bytes(&mut bytes);
            AuthError::InvalidInput("stored OS keyring entry is not valid UTF-8".to_string())
        }
        keyring::Error::BadDataFormat(mut bytes, _) => {
            wipe_bytes(&mut bytes);
            AuthError::CipherError("stored OS keyring entry has an invalid format".to_string())
        }
        keyring::Error::BadStoreFormat(_) => {
            AuthError::KeyringUnavailable("OS credential store format error".to_string())
        }
        keyring::Error::TooLong(_, limit) => AuthError::CredentialTooLarge {
            max_bytes: limit as usize,
        },
        keyring::Error::Invalid(param, _) => {
            AuthError::InvalidInput(format!("invalid OS keyring parameter: {param}"))
        }
        keyring::Error::Ambiguous(_) => {
            AuthError::KeyringUnavailable("ambiguous OS credential store entry".to_string())
        }
        keyring::Error::NoEntry => {
            AuthError::KeyringUnavailable("OS credential store entry not found".to_string())
        }
        _ => AuthError::KeyringUnavailable("OS credential store error".to_string()),
    }
}

impl KeyringBackend for OsKeyring {
    fn is_available(&self) -> bool {
        keyring::Entry::store_status().is_ok()
    }

    fn store_secret(
        &self,
        service: &str,
        account: &str,
        secret: &SecretString,
    ) -> Result<(), AuthError> {
        let entry = keyring::Entry::new(service, account).map_err(map_keyring_error)?;
        entry
            .set_secret(secret.as_bytes())
            .map_err(map_keyring_error)
    }

    fn load_secret(&self, service: &str, account: &str) -> Result<Option<SecretString>, AuthError> {
        let entry = keyring::Entry::new(service, account).map_err(map_keyring_error)?;
        match entry.get_secret() {
            Ok(bytes) => Ok(Some(SecretString::from_bytes(bytes))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring_error(err)),
        }
    }

    fn delete_secret(&self, service: &str, account: &str) -> Result<bool, AuthError> {
        let entry = keyring::Entry::new(service, account).map_err(map_keyring_error)?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(err) => Err(map_keyring_error(err)),
        }
    }
}

/// Default fail-closed keyring backend used when no OS keyring backend is injected (e.g. tests).
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultUnavailableKeyring;

impl KeyringBackend for DefaultUnavailableKeyring {
    fn is_available(&self) -> bool {
        false
    }

    fn store_secret(
        &self,
        _service: &str,
        _account: &str,
        _secret: &SecretString,
    ) -> Result<(), AuthError> {
        Err(AuthError::KeyringUnavailable(
            "no OS keyring backend is available in this build".to_string(),
        ))
    }

    fn load_secret(
        &self,
        _service: &str,
        _account: &str,
    ) -> Result<Option<SecretString>, AuthError> {
        Err(AuthError::KeyringUnavailable(
            "no OS keyring backend is available in this build".to_string(),
        ))
    }

    fn delete_secret(&self, _service: &str, _account: &str) -> Result<bool, AuthError> {
        Err(AuthError::KeyringUnavailable(
            "no OS keyring backend is available in this build".to_string(),
        ))
    }
}

/// Pluggable AEAD cipher backend abstraction (allows linking `chacha20poly1305` / `aes-gcm` later).
pub trait CipherBackend: Send + Sync {
    /// Human-readable backend name (e.g. `"chacha20poly1305"`, `"aes-256-gcm"`).
    fn name(&self) -> &'static str;

    /// Encrypts `plaintext` with associated data `aad`.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::CipherError`] if encryption fails or is unavailable.
    fn encrypt(
        &self,
        key: &[u8],
        nonce: &[u8],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, AuthError>;

    /// Decrypts `ciphertext` with associated data `aad`.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::CipherError`] if decryption or authentication fails.
    fn decrypt(
        &self,
        key: &[u8],
        nonce: &[u8],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, AuthError>;
}

/// Pure-Rust `ChaCha20-Poly1305` AEAD cipher backend (`chacha20poly1305` `0.11`).
#[derive(Debug, Default, Clone, Copy)]
pub struct ChaCha20Poly1305Cipher;

impl CipherBackend for ChaCha20Poly1305Cipher {
    fn name(&self) -> &'static str {
        "chacha20poly1305"
    }

    fn encrypt(
        &self,
        key: &[u8],
        nonce: &[u8],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, AuthError> {
        if key.len() != AEAD_KEY_LEN {
            return Err(AuthError::CipherError(format!(
                "invalid AEAD key length: expected {AEAD_KEY_LEN} bytes"
            )));
        }
        let nonce_arr = Nonce::try_from(nonce).map_err(|_| {
            AuthError::CipherError(format!(
                "invalid AEAD nonce length: expected {AEAD_NONCE_LEN} bytes"
            ))
        })?;
        let cipher = ChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| AuthError::CipherError("failed to initialize AEAD cipher".to_string()))?;
        cipher
            .encrypt(
                &nonce_arr,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| AuthError::CipherError("AEAD encryption failed".to_string()))
    }

    fn decrypt(
        &self,
        key: &[u8],
        nonce: &[u8],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, AuthError> {
        if key.len() != AEAD_KEY_LEN {
            return Err(AuthError::CipherError(format!(
                "invalid AEAD key length: expected {AEAD_KEY_LEN} bytes"
            )));
        }
        if ciphertext.len() < AEAD_TAG_LEN {
            return Err(AuthError::CipherError(
                "AEAD ciphertext is shorter than authentication tag".to_string(),
            ));
        }
        let nonce_arr = Nonce::try_from(nonce).map_err(|_| {
            AuthError::CipherError(format!(
                "invalid AEAD nonce length: expected {AEAD_NONCE_LEN} bytes"
            ))
        })?;
        let cipher = ChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| AuthError::CipherError("failed to initialize AEAD cipher".to_string()))?;
        cipher
            .decrypt(
                &nonce_arr,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| {
                AuthError::CipherError(
                    "AEAD decryption failed (authentication tag mismatch)".to_string(),
                )
            })
    }
}

/// Default fail-closed cipher backend used when no AEAD backend is injected (e.g. tests).
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableCipher;

impl CipherBackend for UnavailableCipher {
    fn name(&self) -> &'static str {
        "unavailable"
    }

    fn encrypt(
        &self,
        _key: &[u8],
        _nonce: &[u8],
        _plaintext: &[u8],
        _aad: &[u8],
    ) -> Result<Vec<u8>, AuthError> {
        Err(AuthError::CipherError(
            "no AEAD cipher backend is available in this build".to_string(),
        ))
    }

    fn decrypt(
        &self,
        _key: &[u8],
        _nonce: &[u8],
        _ciphertext: &[u8],
        _aad: &[u8],
    ) -> Result<Vec<u8>, AuthError> {
        Err(AuthError::CipherError(
            "no AEAD cipher backend is available in this build".to_string(),
        ))
    }
}

/// Storage backend recorded for a configured platform credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageMode {
    /// No credential configured.
    None,
    /// Stored inside an active OS keyring backend.
    Keyring,
    /// Sealed with `ChaCha20-Poly1305` in `<platform>.auth.enc` using a keyring-held master key.
    EncryptedFile,
    /// Stored in an explicitly opted-in restricted-permission local plaintext file.
    PlaintextFile,
}

impl StorageMode {
    /// Stable lowercase snake_case name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Keyring => "keyring",
            Self::EncryptedFile => "encrypted_file",
            Self::PlaintextFile => "plaintext_file",
        }
    }
}

/// Non-secret status payload returned by [`auth_status`].
///
/// Guarantees zero cookies, tokens, or raw secret strings are ever returned or logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthStatus {
    /// Canonical platform name.
    pub platform: String,
    /// Whether a credential record is configured for this platform.
    pub configured: bool,
    /// Truncated `HMAC-SHA256` fingerprint of the secret (`None` when unconfigured).
    pub account_hash: Option<String>,
    /// Active storage backend (`none`, `keyring`, or `plaintext_file`).
    pub storage_mode: StorageMode,
    /// Mandatory burner-account warning.
    pub warning: String,
    /// Additional loud warning when using plaintext fallback file storage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_warning: Option<String>,
    /// Unix epoch timestamp (seconds) of the last credential update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at_epoch_s: Option<u64>,
    /// Whether explicit ToS acknowledgement was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tos_accepted: Option<bool>,
}

/// Non-secret metadata persisted in `<auth_dir>/<platform>.meta.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthMetadata {
    /// Schema version (`AUTH_METADATA_VERSION`).
    pub version: u32,
    /// Canonical platform name.
    pub platform: String,
    /// Truncated `HMAC-SHA256` fingerprint of the secret.
    pub account_hash: String,
    /// Storage backend where the secret resides.
    pub storage_mode: StorageMode,
    /// Explicit `--accept-tos` consent flag.
    pub tos_accepted: bool,
    /// Unix epoch timestamp (seconds) when written.
    pub updated_at_epoch_s: u64,
    /// Domain-separated `HMAC-SHA256` integrity tag over metadata fields.
    pub record_mac: String,
}

/// Options controlling [`set_auth`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetAuthOptions {
    /// Must be `true` to acknowledge [`BURNER_WARNING`] and Terms of Service risks.
    pub accept_tos: bool,
    /// Explicitly permits local restricted-permission plaintext storage when keyring is unavailable.
    pub allow_plaintext_auth_file: bool,
}

/// Outcome returned by [`verify_auth_record`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyAuthResult {
    /// Canonical platform name.
    pub platform: String,
    /// Whether metadata MAC and stored secret fingerprint matched.
    pub valid: bool,
    /// Storage backend verified.
    pub storage_mode: StorageMode,
    /// Verified truncated account hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_hash: Option<String>,
    /// Mandatory burner-account warning.
    pub warning: String,
    /// Optional non-secret diagnostic detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Outcome returned by [`remove_auth`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveAuthResult {
    /// Canonical platform name.
    pub platform: String,
    /// Whether any metadata, plaintext file, or keyring entry was removed.
    pub removed: bool,
    /// Whether `<platform>.meta.json` was removed.
    pub removed_metadata: bool,
    /// Whether `<platform>.secret` was wiped and removed.
    pub removed_plaintext_file: bool,
    /// Whether an OS keyring entry was removed.
    pub removed_keyring_entry: bool,
    /// Optional non-secret warning (e.g. keyring unavailable during removal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// Validates and normalizes an optional read-only social platform name.
///
/// Accepts canonical names from [`SUPPORTED_AUTH_PLATFORMS`] plus `"twitter"` -> `"x"`
/// and `"insta"` -> `"instagram"`. Rejects `"youtube"`/`"yt"` and path-like strings.
///
/// # Errors
///
/// Returns [`AuthError::UnsupportedPlatform`] if `raw` is not supported.
pub fn normalize_platform(raw: &str) -> Result<String, AuthError> {
    let norm = raw.trim().to_ascii_lowercase();
    let canonical = match norm.as_str() {
        "x" | "twitter" => "x",
        "instagram" | "insta" => "instagram",
        "linkedin" => "linkedin",
        "facebook" => "facebook",
        "tiktok" => "tiktok",
        _ => return Err(AuthError::UnsupportedPlatform(raw.trim().to_string())),
    };
    Ok(canonical.to_string())
}

/// Returns `true` when `canonical` is one of the 5 built-in social platform slugs.
#[must_use]
pub fn is_social_platform(canonical: &str) -> bool {
    SUPPORTED_AUTH_PLATFORMS.contains(&canonical)
}

/// Validates a custom source identifier matching `[a-z0-9][a-z0-9_-]{0,63}` (case-insensitive,
/// normalized to lowercase).
///
/// Rejects empty strings, lengths > 64, path separators, traversal sequences, and disallowed
/// characters.
///
/// # Errors
///
/// Returns [`AuthError::InvalidInput`] if `raw` does not match the identifier syntax.
pub fn validate_source_id(raw: &str) -> Result<String, AuthError> {
    if raw.chars().any(char::is_control) {
        return Err(AuthError::InvalidInput(format!(
            "invalid source id '{raw}': control characters are not allowed"
        )));
    }
    let norm = raw.trim().to_ascii_lowercase();
    if norm.is_empty() || norm.len() > MAX_SOURCE_ID_LEN {
        return Err(AuthError::InvalidInput(format!(
            "invalid source id '{raw}': expected [a-z0-9][a-z0-9_-]{{0,63}}"
        )));
    }
    let mut chars = norm.chars();
    let Some(first) = chars.next() else {
        return Err(AuthError::InvalidInput(format!(
            "invalid source id '{raw}': must not be empty"
        )));
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(AuthError::InvalidInput(format!(
            "invalid source id '{raw}': must start with [a-z0-9]"
        )));
    }
    if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err(AuthError::InvalidInput(format!(
            "invalid source id '{raw}': allowed characters are [a-z0-9_-]"
        )));
    }
    Ok(norm)
}

/// Validates and normalizes either a built-in social platform slug (`x`, `instagram`, `linkedin`,
/// `facebook`, `tiktok` plus `"twitter"`/`"insta"` aliases) OR an explicit custom source credential
/// ID (`source:<id>` where `<id>` matches `[a-z0-9][a-z0-9_-]{0,63}`).
///
/// Bare unknown platform names (e.g. `"youtube"`, `"myspace"`, `"invalidplat"`) are rejected with
/// [`AuthError::UnsupportedPlatform`]. Empty or malformed identifiers are rejected with
/// [`AuthError::InvalidInput`].
///
/// # Errors
///
/// Returns [`AuthError::UnsupportedPlatform`] for disallowed or unknown bare platform names,
/// or [`AuthError::InvalidInput`] for empty or malformed identifiers.
pub fn normalize_credential_id(raw: &str) -> Result<String, AuthError> {
    let trimmed = raw.trim();
    let norm = trimmed.to_ascii_lowercase();
    match norm.as_str() {
        "x" | "twitter" => return Ok("x".to_string()),
        "instagram" | "insta" => return Ok("instagram".to_string()),
        "linkedin" => return Ok("linkedin".to_string()),
        "facebook" => return Ok("facebook".to_string()),
        "tiktok" => return Ok("tiktok".to_string()),
        "youtube" | "yt" => return Err(AuthError::UnsupportedPlatform(trimmed.to_string())),
        _ => {}
    }
    if let Some(suffix) = norm.strip_prefix(SOURCE_AUTH_PREFIX) {
        let id = validate_source_id(suffix)?;
        return Ok(format!("{SOURCE_AUTH_PREFIX}{id}"));
    }
    // Preserve INVALID_ARGS for empty or syntactically invalid bare strings (e.g. "../escape").
    validate_source_id(&norm)?;
    Err(AuthError::UnsupportedPlatform(trimmed.to_string()))
}

/// Maps a canonical credential ID to a cross-platform filesystem-safe filename stem.
///
/// Social slugs (`x`, `instagram`, etc.) remain unchanged; custom source IDs (`source:<id>`)
/// map to `source__<id>` so `:` is never used in Windows filenames.
#[must_use]
pub fn credential_file_stem(canonical: &str) -> String {
    if let Some(id) = canonical.strip_prefix(SOURCE_AUTH_PREFIX) {
        format!("source__{id}")
    } else {
        canonical.to_string()
    }
}

fn warning_for_credential(canonical: &str) -> &'static str {
    if is_social_platform(canonical) {
        BURNER_WARNING
    } else {
        CUSTOM_SOURCE_AUTH_WARNING
    }
}

/// Returns the non-secret metadata file path for `platform` inside `auth_dir`.
#[must_use]
pub fn metadata_path(auth_dir: &Path, platform: &str) -> PathBuf {
    auth_dir.join(format!("{}.meta.json", credential_file_stem(platform)))
}

/// Returns the plaintext fallback secret file path for `platform` inside `auth_dir`.
#[must_use]
pub fn plaintext_secret_path(auth_dir: &Path, platform: &str) -> PathBuf {
    auth_dir.join(format!("{}.secret", credential_file_stem(platform)))
}

/// Returns the AEAD-encrypted credential file path for `platform` inside `auth_dir`.
#[must_use]
pub fn encrypted_secret_path(auth_dir: &Path, platform: &str) -> PathBuf {
    auth_dir.join(format!("{}.auth.enc", credential_file_stem(platform)))
}

fn auth_enc_aad(platform: &str) -> String {
    format!("beast-search:auth-enc:v{AUTH_ENC_VERSION}:{platform}")
}

/// Seals `secret` into a versioned `auth.enc` envelope (`magic | version | nonce | ciphertext+tag`).
///
/// Generates a fresh random 12-byte nonce via [`generate_nonce`] and binds the AEAD AAD
/// to the schema version and canonical `platform` slug.
///
/// # Errors
///
/// Returns [`AuthError::CipherError`] if CSPRNG or AEAD encryption fails.
pub fn seal_auth_enc(
    master_key: &[u8; AEAD_KEY_LEN],
    platform: &str,
    secret: &SecretString,
    cipher: &dyn CipherBackend,
) -> Result<Vec<u8>, AuthError> {
    let nonce = generate_nonce()?;
    let aad = auth_enc_aad(platform);
    let ciphertext = cipher.encrypt(master_key, &nonce, secret.as_bytes(), aad.as_bytes())?;
    let mut envelope =
        Vec::with_capacity(AUTH_ENC_MAGIC.len() + 1 + AEAD_NONCE_LEN + ciphertext.len());
    envelope.extend_from_slice(AUTH_ENC_MAGIC);
    envelope.push(AUTH_ENC_VERSION);
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&ciphertext);
    Ok(envelope)
}

/// Opens and authenticates a versioned `auth.enc` envelope into a [`SecretString`].
///
/// # Errors
///
/// Returns [`AuthError::CipherError`] on malformed header, version mismatch, wrong key/AAD,
/// or ciphertext/tag tampering.
pub fn open_auth_enc(
    master_key: &[u8; AEAD_KEY_LEN],
    platform: &str,
    blob: &[u8],
    cipher: &dyn CipherBackend,
) -> Result<SecretString, AuthError> {
    if blob.len() < AUTH_ENC_MIN_LEN {
        return Err(AuthError::CipherError(
            "auth.enc payload is truncated".to_string(),
        ));
    }
    if &blob[..AUTH_ENC_MAGIC.len()] != AUTH_ENC_MAGIC {
        return Err(AuthError::CipherError(
            "auth.enc magic header mismatch".to_string(),
        ));
    }
    let version = blob[AUTH_ENC_MAGIC.len()];
    if version != AUTH_ENC_VERSION {
        return Err(AuthError::CipherError(format!(
            "unsupported auth.enc version {version}"
        )));
    }
    let nonce_start = AUTH_ENC_MAGIC.len() + 1;
    let ct_start = nonce_start + AEAD_NONCE_LEN;
    let nonce = &blob[nonce_start..ct_start];
    let ciphertext = &blob[ct_start..];
    let aad = auth_enc_aad(platform);
    let plaintext = cipher.decrypt(master_key, nonce, ciphertext, aad.as_bytes())?;
    Ok(SecretString::from_bytes(plaintext))
}

fn decode_master_key_hex(
    raw: &[u8],
    platform: &str,
) -> Result<Zeroizing<[u8; AEAD_KEY_LEN]>, AuthError> {
    let hex = std::str::from_utf8(raw).map_err(|_| AuthError::VerificationFailed {
        platform: platform.to_string(),
        reason: "auth.enc master key is not valid UTF-8 hex".to_string(),
    })?;
    let expected_hex_len = AEAD_KEY_LEN * 2;
    if hex.len() != expected_hex_len {
        return Err(AuthError::VerificationFailed {
            platform: platform.to_string(),
            reason: format!("stored master key has invalid length {}", hex.len()),
        });
    }
    let mut key = Zeroizing::new([0u8; AEAD_KEY_LEN]);
    let bytes = hex.as_bytes();
    for (idx, dst) in key.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[idx * 2]).ok_or_else(|| AuthError::VerificationFailed {
            platform: platform.to_string(),
            reason: "auth.enc master key contains non-hex characters".to_string(),
        })?;
        let lo = hex_nibble(bytes[idx * 2 + 1]).ok_or_else(|| AuthError::VerificationFailed {
            platform: platform.to_string(),
            reason: "auth.enc master key contains non-hex characters".to_string(),
        })?;
        *dst = (hi << 4) | lo;
    }
    Ok(key)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Loads the 32-byte AEAD master key (stored as 64-char lowercase hex) from `keyring`,
/// generating and storing a new CSPRNG key if absent.
///
/// # Errors
///
/// Returns [`AuthError::KeyringUnavailable`] if `keyring` is unavailable, or
/// [`AuthError::VerificationFailed`] if the stored key is not valid 64-char hex.
pub fn load_or_create_master_key(
    keyring: &dyn KeyringBackend,
) -> Result<Zeroizing<[u8; AEAD_KEY_LEN]>, AuthError> {
    if !keyring.is_available() {
        return Err(AuthError::KeyringUnavailable(
            "no OS keyring backend is available to hold the auth.enc master key".to_string(),
        ));
    }
    if let Some(existing) = keyring.load_secret(KEYRING_SERVICE_NAME, MASTER_KEY_ACCOUNT)? {
        return decode_master_key_hex(existing.as_bytes(), MASTER_KEY_ACCOUNT);
    }
    let key = generate_master_key()?;
    let encoded = Zeroizing::new(to_hex_lower(&key));
    let secret = SecretString::new(encoded.as_str());
    keyring.store_secret(KEYRING_SERVICE_NAME, MASTER_KEY_ACCOUNT, &secret)?;
    Ok(key)
}

fn load_existing_master_key(
    keyring: &dyn KeyringBackend,
    platform: &str,
) -> Result<Zeroizing<[u8; AEAD_KEY_LEN]>, AuthError> {
    if !keyring.is_available() {
        return Err(AuthError::KeyringUnavailable(
            "stored credential uses auth.enc encryption, but no OS keyring backend is available to unlock the master key"
                .to_string(),
        ));
    }
    let existing = keyring
        .load_secret(KEYRING_SERVICE_NAME, MASTER_KEY_ACCOUNT)?
        .ok_or_else(|| AuthError::VerificationFailed {
            platform: platform.to_string(),
            reason: "auth.enc master key is missing from OS keyring".to_string(),
        })?;
    decode_master_key_hex(existing.as_bytes(), platform)
}

fn now_epoch_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn compute_record_mac(
    platform: &str,
    account_hash: &str,
    storage_mode: StorageMode,
    tos_accepted: bool,
    updated_at_epoch_s: u64,
) -> String {
    let canonical = format!(
        "v={AUTH_METADATA_VERSION}\nplatform={platform}\naccount_hash={account_hash}\nstorage_mode={}\ntos_accepted={tos_accepted}\nupdated_at_epoch_s={updated_at_epoch_s}",
        storage_mode.as_str()
    );
    hmac_sha256_hex(RECORD_MAC_DOMAIN, canonical.as_bytes())
}

fn validate_secret(secret: &SecretString) -> Result<(), AuthError> {
    let bytes = secret.as_bytes();
    if bytes.len() > MAX_SECRET_BYTES {
        return Err(AuthError::CredentialTooLarge {
            max_bytes: MAX_SECRET_BYTES,
        });
    }
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Err(AuthError::EmptyCredential);
    }
    Ok(())
}

/// Best-effort file permission hardening (`0600` on Unix, current-user-SID `icacls` on Windows).
///
/// # Errors
///
/// Returns a diagnostic message string when permissions could not be restricted.
pub fn restrict_file_permissions(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|err| format!("chmod 0600 failed on {}: {err}", path.display()))
    }
    #[cfg(windows)]
    {
        let sid = current_windows_sid()
            .ok_or_else(|| "could not determine current Windows user SID via whoami".to_string())?;
        let grant = format!("*{sid}:(R,W)");
        let output = Command::new(windows_system_exe("icacls.exe"))
            .arg(path)
            .args(["/inheritance:r", "/grant:r", &grant])
            .output()
            .map_err(|err| format!("failed to invoke icacls: {err}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim()
            } else {
                stdout.trim()
            };
            Err(format!(
                "icacls exited with status {}: {detail}",
                output.status
            ))
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        Err("file permission hardening is not implemented on this target OS".to_string())
    }
}

/// Best-effort directory permission hardening (`0700` on Unix, current-user-SID `icacls` on Windows).
///
/// # Errors
///
/// Returns a diagnostic message string when permissions could not be restricted.
pub fn restrict_dir_permissions(dir: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
            .map_err(|err| format!("chmod 0700 failed on {}: {err}", dir.display()))
    }
    #[cfg(windows)]
    {
        let sid = current_windows_sid()
            .ok_or_else(|| "could not determine current Windows user SID via whoami".to_string())?;
        let grant = format!("*{sid}:(OI)(CI)(F)");
        let output = Command::new(windows_system_exe("icacls.exe"))
            .arg(dir)
            .args(["/inheritance:r", "/grant:r", &grant])
            .output()
            .map_err(|err| format!("failed to invoke icacls: {err}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim()
            } else {
                stdout.trim()
            };
            Err(format!(
                "icacls exited with status {}: {detail}",
                output.status
            ))
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        Err("directory permission hardening is not implemented on this target OS".to_string())
    }
}

#[cfg(windows)]
fn windows_system_exe(name: &str) -> PathBuf {
    if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")) {
        let candidate = PathBuf::from(root).join("System32").join(name);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(name)
}

#[cfg(windows)]
fn current_windows_sid() -> Option<String> {
    let output = Command::new(windows_system_exe("whoami.exe"))
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().find(|l| !l.trim().is_empty())?;
    let raw_sid = line.rsplit(',').next()?.trim().trim_matches('"');
    let rest = raw_sid.strip_prefix("S-1-")?;
    if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        Some(raw_sid.to_string())
    } else {
        None
    }
}

fn write_file_atomic_restricted(
    dest: &Path,
    bytes: &[u8],
    restrict_acl: bool,
) -> Result<Option<String>, AuthError> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let _ = restrict_dir_permissions(parent);

    let file_name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("auth");
    let tmp_path = parent.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        next_temp_nonce()
    ));

    let mut perm_warning = None;
    let write_res = (|| -> Result<(), AuthError> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if restrict_acl {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp_path)?;
        if restrict_acl && let Err(reason) = restrict_file_permissions(&tmp_path) {
            perm_warning = Some(reason);
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        rename_with_retry(&tmp_path, dest).map_err(|err| match err {
            crate::error::BeastError::Io(io_err) => AuthError::Io(io_err),
            other => AuthError::InvalidInput(other.to_string()),
        })?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = wipe_and_remove_file(&tmp_path);
    }
    write_res?;
    Ok(perm_warning)
}

fn wipe_and_remove_file(path: &Path) -> Result<bool, AuthError> {
    if !path.is_file() {
        return Ok(false);
    }
    if let Ok(meta) = fs::metadata(path)
        && meta.len() > 0
        && meta.len() <= MAX_WIPE_FILE_BYTES
        && let Ok(mut file) = OpenOptions::new().write(true).open(path)
    {
        let zeros = [0u8; 4096];
        let mut remaining = meta.len();
        while remaining > 0 {
            let chunk = remaining.min(zeros.len() as u64) as usize;
            if file.write_all(&zeros[..chunk]).is_err() {
                break;
            }
            remaining -= chunk as u64;
        }
        let _ = file.sync_all();
    }
    fs::remove_file(path)?;
    Ok(true)
}

fn read_secret_file(path: &Path) -> Result<SecretString, AuthError> {
    let file = File::open(path)?;
    let mut buf = Vec::new();
    let limit = (MAX_SECRET_BYTES as u64).saturating_add(1);
    file.take(limit).read_to_end(&mut buf)?;
    if buf.len() > MAX_SECRET_BYTES {
        wipe_bytes(&mut buf);
        return Err(AuthError::CredentialTooLarge {
            max_bytes: MAX_SECRET_BYTES,
        });
    }
    Ok(SecretString::from_bytes(buf))
}

fn load_metadata(auth_dir: &Path, platform: &str) -> Result<Option<AuthMetadata>, AuthError> {
    let path = metadata_path(auth_dir, platform);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)?;
    let meta: AuthMetadata = serde_json::from_str(&raw)?;
    Ok(Some(meta))
}

fn status_from_metadata(platform: String, meta: Option<AuthMetadata>) -> AuthStatus {
    let warn = warning_for_credential(&platform).to_string();
    match meta {
        Some(m) => {
            let storage_warning = matches!(m.storage_mode, StorageMode::PlaintextFile)
                .then(|| PLAINTEXT_STORAGE_WARNING.to_string());
            AuthStatus {
                platform,
                configured: true,
                account_hash: Some(m.account_hash),
                storage_mode: m.storage_mode,
                warning: warn,
                storage_warning,
                updated_at_epoch_s: Some(m.updated_at_epoch_s),
                tos_accepted: Some(m.tos_accepted),
            }
        }
        None => AuthStatus {
            platform,
            configured: false,
            account_hash: None,
            storage_mode: StorageMode::None,
            warning: warn,
            storage_warning: None,
            updated_at_epoch_s: None,
            tos_accepted: None,
        },
    }
}

/// Reads non-secret auth status for a single social platform or custom source credential ID
/// (never touches `.secret` or keyring).
///
/// # Errors
///
/// Returns [`AuthError::UnsupportedPlatform`], [`AuthError::InvalidInput`], [`AuthError::Io`],
/// or [`AuthError::Json`].
pub fn auth_status(auth_dir: &Path, platform: &str) -> Result<AuthStatus, AuthError> {
    let canonical = normalize_credential_id(platform)?;
    let meta = load_metadata(auth_dir, &canonical)?;
    Ok(status_from_metadata(canonical, meta))
}

/// Returns the non-secret `account_hash` fingerprint stored in metadata for `id`,
/// without touching keyring or secret files.
#[must_use]
pub fn credential_fingerprint(auth_dir: &Path, id: &str) -> Option<String> {
    let canonical = normalize_credential_id(id).ok()?;
    let meta = load_metadata(auth_dir, &canonical).ok().flatten()?;
    Some(meta.account_hash)
}

/// Lists non-secret auth status entries for all configured custom source credentials
/// (`source__*.meta.json`) in `auth_dir`, sorted by ID.
#[must_use]
pub fn list_custom_auth_statuses(auth_dir: &Path) -> Vec<AuthStatus> {
    let Ok(entries) = fs::read_dir(auth_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Some(stem) = name_str
            .strip_prefix("source__")
            .and_then(|s| s.strip_suffix(".meta.json"))
        else {
            continue;
        };
        let id = format!("{SOURCE_AUTH_PREFIX}{stem}");
        if let Ok(status) = auth_status(auth_dir, &id) {
            out.push(status);
        }
    }
    out.sort_by(|a, b| a.platform.cmp(&b.platform));
    out
}

/// Loads the stored secret for a social platform or custom source credential ID using the
/// default [`ChaCha20Poly1305Cipher`] backend.
///
/// Returns `Ok(None)` when no metadata record exists for `id`.
///
/// # Errors
///
/// Returns [`AuthError::KeyringUnavailable`] when metadata requires keyring/encrypted storage
/// and `keyring` is unavailable, or cipher/I/O errors on corrupted records.
pub fn load_secret_for_id(
    auth_dir: &Path,
    id: &str,
    keyring: &dyn KeyringBackend,
) -> Result<Option<SecretString>, AuthError> {
    load_secret_with_cipher(auth_dir, id, keyring, &ChaCha20Poly1305Cipher)
}

/// Loads the stored secret for a social platform or custom source credential ID using the
/// supplied [`CipherBackend`].
///
/// # Errors
///
/// Returns [`AuthError`] if `id` is invalid, keyring is unavailable, or decryption fails.
pub fn load_secret_with_cipher(
    auth_dir: &Path,
    id: &str,
    keyring: &dyn KeyringBackend,
    cipher: &dyn CipherBackend,
) -> Result<Option<SecretString>, AuthError> {
    let canonical = normalize_credential_id(id)?;
    let Some(meta) = load_metadata(auth_dir, &canonical)? else {
        return Ok(None);
    };
    let secret = match meta.storage_mode {
        StorageMode::Keyring => {
            if !keyring.is_available() {
                return Err(AuthError::KeyringUnavailable(
                    "stored credential uses OS keyring, but no keyring backend is available"
                        .to_string(),
                ));
            }
            keyring.load_secret(KEYRING_SERVICE_NAME, &canonical)?
        }
        StorageMode::EncryptedFile => {
            let enc_path = encrypted_secret_path(auth_dir, &canonical);
            if !enc_path.is_file() {
                return Ok(None);
            }
            let master_key = load_existing_master_key(keyring, &canonical)?;
            let blob = fs::read(&enc_path)?;
            Some(open_auth_enc(&master_key, &canonical, &blob, cipher)?)
        }
        StorageMode::PlaintextFile => {
            let secret_path = plaintext_secret_path(auth_dir, &canonical);
            if !secret_path.is_file() {
                return Ok(None);
            }
            Some(read_secret_file(&secret_path)?)
        }
        StorageMode::None => None,
    };
    Ok(secret)
}

/// Returns non-secret auth status entries for every platform in [`SUPPORTED_AUTH_PLATFORMS`].
#[must_use]
pub fn list_auth_statuses(auth_dir: &Path) -> Vec<AuthStatus> {
    SUPPORTED_AUTH_PLATFORMS
        .iter()
        .map(|&platform| match auth_status(auth_dir, platform) {
            Ok(status) => status,
            Err(err) => AuthStatus {
                platform: platform.to_string(),
                configured: false,
                account_hash: None,
                storage_mode: StorageMode::None,
                warning: BURNER_WARNING.to_string(),
                storage_warning: Some(format!("failed to read auth metadata: {err}")),
                updated_at_epoch_s: None,
                tos_accepted: None,
            },
        })
        .collect()
}

/// Stores an optional read-only social credential using fail-closed storage rules.
///
/// 1. Validates platform allowlist, explicit `--accept-tos`, and secret bounds.
/// 2. Prefers `keyring` whenever `keyring.is_available()` returns `true` (removing any stale
///    plaintext file for the platform).
/// 3. Otherwise **fails closed** with [`AuthError::KeyringUnavailable`] unless
///    `opts.allow_plaintext_auth_file == true`, in which case it writes a restricted-permission
///    plaintext file and includes [`PLAINTEXT_STORAGE_WARNING`] in the returned [`AuthStatus`].
///
/// # Errors
///
/// Returns [`AuthError`] on validation failure, missing ToS acceptance, unavailable keyring
/// without opt-in plaintext fallback, or storage I/O failure.
pub fn set_auth(
    auth_dir: &Path,
    platform: &str,
    secret: &SecretString,
    opts: SetAuthOptions,
    keyring: &dyn KeyringBackend,
) -> Result<AuthStatus, AuthError> {
    let canonical = normalize_credential_id(platform)?;
    let is_social = is_social_platform(&canonical);
    if is_social && !opts.accept_tos {
        return Err(AuthError::TosNotAccepted {
            platform: canonical,
        });
    }
    validate_secret(secret)?;

    let hash = account_hash(secret.as_bytes());
    let updated_at_epoch_s = now_epoch_s();
    let secret_path = plaintext_secret_path(auth_dir, &canonical);
    let meta_path = metadata_path(auth_dir, &canonical);

    let (storage_mode, perm_warning) = if keyring.is_available() {
        keyring.store_secret(KEYRING_SERVICE_NAME, &canonical, secret)?;
        (StorageMode::Keyring, None)
    } else if opts.allow_plaintext_auth_file {
        let perm_warn = write_file_atomic_restricted(&secret_path, secret.as_bytes(), true)?;
        (StorageMode::PlaintextFile, perm_warn)
    } else {
        return Err(AuthError::KeyringUnavailable(
            "no OS keyring backend is available; refusing to store credentials in plaintext without --allow-plaintext-auth-file"
                .to_string(),
        ));
    };

    let record_mac = compute_record_mac(
        &canonical,
        &hash,
        storage_mode,
        opts.accept_tos,
        updated_at_epoch_s,
    );
    let meta = AuthMetadata {
        version: AUTH_METADATA_VERSION,
        platform: canonical.clone(),
        account_hash: hash,
        storage_mode,
        tos_accepted: opts.accept_tos,
        updated_at_epoch_s,
        record_mac,
    };

    let meta_json = match serde_json::to_vec_pretty(&meta) {
        Ok(bytes) => bytes,
        Err(err) => {
            rollback_secret(storage_mode, &canonical, &secret_path, keyring);
            return Err(AuthError::Json(err));
        }
    };

    if let Err(err) = write_file_atomic_restricted(&meta_path, &meta_json, true) {
        rollback_secret(storage_mode, &canonical, &secret_path, keyring);
        return Err(err);
    }

    // If we upgraded from plaintext storage to an active OS keyring, wipe the stale file.
    if storage_mode == StorageMode::Keyring {
        let _ = wipe_and_remove_file(&secret_path);
    }

    let mut status = status_from_metadata(canonical, Some(meta));
    if storage_mode == StorageMode::PlaintextFile {
        let warning = match perm_warning {
            Some(detail) => format!("{PLAINTEXT_STORAGE_WARNING} (permission warning: {detail})"),
            None => PLAINTEXT_STORAGE_WARNING.to_string(),
        };
        status.storage_warning = Some(warning);
    }
    Ok(status)
}

/// Stores a credential encrypted with `ChaCha20-Poly1305` in `<auth_dir>/<platform>.auth.enc`,
/// holding only the 32-byte CSPRNG master key inside `keyring`.
///
/// Fails closed with [`AuthError::KeyringUnavailable`] if `keyring` is unavailable.
///
/// # Errors
///
/// Returns [`AuthError`] on validation failure, missing `--accept-tos`, unavailable keyring,
/// cipher error, or storage I/O failure.
pub fn set_auth_encrypted(
    auth_dir: &Path,
    platform: &str,
    secret: &SecretString,
    opts: SetAuthOptions,
    keyring: &dyn KeyringBackend,
    cipher: &dyn CipherBackend,
) -> Result<AuthStatus, AuthError> {
    let canonical = normalize_credential_id(platform)?;
    let is_social = is_social_platform(&canonical);
    if is_social && !opts.accept_tos {
        return Err(AuthError::TosNotAccepted {
            platform: canonical,
        });
    }
    validate_secret(secret)?;

    let master_key = load_or_create_master_key(keyring)?;
    let sealed = seal_auth_enc(&master_key, &canonical, secret, cipher)?;
    let hash = account_hash(secret.as_bytes());
    let updated_at_epoch_s = now_epoch_s();
    let enc_path = encrypted_secret_path(auth_dir, &canonical);
    let plain_path = plaintext_secret_path(auth_dir, &canonical);
    let meta_path = metadata_path(auth_dir, &canonical);

    let perm_warning = write_file_atomic_restricted(&enc_path, &sealed, true)?;
    let record_mac = compute_record_mac(
        &canonical,
        &hash,
        StorageMode::EncryptedFile,
        opts.accept_tos,
        updated_at_epoch_s,
    );
    let meta = AuthMetadata {
        version: AUTH_METADATA_VERSION,
        platform: canonical.clone(),
        account_hash: hash,
        storage_mode: StorageMode::EncryptedFile,
        tos_accepted: opts.accept_tos,
        updated_at_epoch_s,
        record_mac,
    };

    let meta_json = match serde_json::to_vec_pretty(&meta) {
        Ok(bytes) => bytes,
        Err(err) => {
            let _ = wipe_and_remove_file(&enc_path);
            return Err(AuthError::Json(err));
        }
    };
    if let Err(err) = write_file_atomic_restricted(&meta_path, &meta_json, true) {
        let _ = wipe_and_remove_file(&enc_path);
        return Err(err);
    }
    let _ = wipe_and_remove_file(&plain_path);
    let mut status = status_from_metadata(canonical, Some(meta));
    if let Some(detail) = perm_warning {
        status.storage_warning = Some(format!("permission warning: {detail}"));
    }
    Ok(status)
}

fn rollback_secret(
    storage_mode: StorageMode,
    platform: &str,
    secret_path: &Path,
    keyring: &dyn KeyringBackend,
) {
    match storage_mode {
        StorageMode::Keyring => {
            let _ = keyring.delete_secret(KEYRING_SERVICE_NAME, platform);
        }
        StorageMode::EncryptedFile => {
            if let Some(parent) = secret_path.parent() {
                let _ = wipe_and_remove_file(&encrypted_secret_path(parent, platform));
            }
        }
        StorageMode::PlaintextFile => {
            let _ = wipe_and_remove_file(secret_path);
        }
        StorageMode::None => {}
    }
}

/// Removes metadata, wipes any plaintext or encrypted secret file, and removes the OS keyring
/// entry if available.
///
/// # Errors
///
/// Returns [`AuthError::UnsupportedPlatform`] or [`AuthError::Io`] on local file removal failure.
pub fn remove_auth(
    auth_dir: &Path,
    platform: &str,
    keyring: &dyn KeyringBackend,
) -> Result<RemoveAuthResult, AuthError> {
    let canonical = normalize_credential_id(platform)?;
    let existing_meta = load_metadata(auth_dir, &canonical).ok().flatten();
    let expects_keyring = existing_meta
        .as_ref()
        .is_some_and(|m| m.storage_mode == StorageMode::Keyring);

    let removed_plaintext_file =
        wipe_and_remove_file(&plaintext_secret_path(auth_dir, &canonical))?;
    let removed_encrypted_file =
        wipe_and_remove_file(&encrypted_secret_path(auth_dir, &canonical))?;
    let meta_path = metadata_path(auth_dir, &canonical);
    let removed_metadata = if meta_path.is_file() {
        fs::remove_file(&meta_path)?;
        true
    } else {
        false
    };

    let mut removed_keyring_entry = false;
    let mut warning = None;
    if keyring.is_available() {
        match keyring.delete_secret(KEYRING_SERVICE_NAME, &canonical) {
            Ok(deleted) => removed_keyring_entry = deleted,
            Err(err) => {
                warning = Some(format!("failed to remove OS keyring entry: {err}"));
            }
        }
    } else if expects_keyring {
        warning = Some(
            "OS keyring is unavailable; local metadata was removed but the keyring entry may remain"
                .to_string(),
        );
    }

    Ok(RemoveAuthResult {
        platform: canonical,
        removed: removed_metadata
            || removed_plaintext_file
            || removed_encrypted_file
            || removed_keyring_entry,
        removed_metadata,
        removed_plaintext_file: removed_plaintext_file || removed_encrypted_file,
        removed_keyring_entry,
        warning,
    })
}

/// Verifies integrity of a stored auth record (`record_mac` + secret `account_hash`).
///
/// Fails closed with [`AuthError::KeyringUnavailable`] when metadata points to keyring or
/// `auth.enc` storage and no active keyring backend is available.
///
/// # Errors
///
/// Returns [`AuthError`] if unconfigured, malformed, tampered, or keyring is unavailable.
pub fn verify_auth_record(
    auth_dir: &Path,
    platform: &str,
    keyring: &dyn KeyringBackend,
) -> Result<VerifyAuthResult, AuthError> {
    verify_auth_record_with_cipher(auth_dir, platform, keyring, &ChaCha20Poly1305Cipher)
}

/// Verifies integrity of a stored auth record using the supplied [`CipherBackend`].
///
/// # Errors
///
/// Returns [`AuthError`] if unconfigured, malformed, tampered, or keyring is unavailable.
pub fn verify_auth_record_with_cipher(
    auth_dir: &Path,
    platform: &str,
    keyring: &dyn KeyringBackend,
    cipher: &dyn CipherBackend,
) -> Result<VerifyAuthResult, AuthError> {
    let canonical = normalize_credential_id(platform)?;
    let meta = load_metadata(auth_dir, &canonical)?
        .ok_or_else(|| AuthError::NotConfigured(canonical.clone()))?;

    if meta.version != AUTH_METADATA_VERSION {
        return Err(AuthError::VerificationFailed {
            platform: canonical,
            reason: format!("unsupported metadata version {}", meta.version),
        });
    }
    if meta.platform != canonical {
        return Err(AuthError::VerificationFailed {
            platform: canonical,
            reason: "metadata platform does not match requested platform".to_string(),
        });
    }
    if is_social_platform(&canonical) && !meta.tos_accepted {
        return Err(AuthError::VerificationFailed {
            platform: canonical,
            reason: "metadata does not record explicit ToS acceptance".to_string(),
        });
    }

    let expected_mac = compute_record_mac(
        &meta.platform,
        &meta.account_hash,
        meta.storage_mode,
        meta.tos_accepted,
        meta.updated_at_epoch_s,
    );
    if !constant_time_eq(meta.record_mac.as_bytes(), expected_mac.as_bytes()) {
        return Err(AuthError::VerificationFailed {
            platform: canonical,
            reason: "metadata integrity MAC mismatch".to_string(),
        });
    }

    let secret = match meta.storage_mode {
        StorageMode::Keyring => {
            if !keyring.is_available() {
                return Err(AuthError::KeyringUnavailable(
                    "stored credential uses OS keyring, but no keyring backend is available in this build"
                        .to_string(),
                ));
            }
            keyring
                .load_secret(KEYRING_SERVICE_NAME, &canonical)?
                .ok_or_else(|| AuthError::VerificationFailed {
                    platform: canonical.clone(),
                    reason: "OS keyring entry is missing".to_string(),
                })?
        }
        StorageMode::EncryptedFile => {
            let enc_path = encrypted_secret_path(auth_dir, &canonical);
            if !enc_path.is_file() {
                return Err(AuthError::VerificationFailed {
                    platform: canonical,
                    reason: "encrypted credential file is missing".to_string(),
                });
            }
            let master_key = load_existing_master_key(keyring, &canonical)?;
            let blob = fs::read(&enc_path)?;
            open_auth_enc(&master_key, &canonical, &blob, cipher)?
        }
        StorageMode::PlaintextFile => {
            let secret_path = plaintext_secret_path(auth_dir, &canonical);
            if !secret_path.is_file() {
                return Err(AuthError::VerificationFailed {
                    platform: canonical,
                    reason: "plaintext credential file is missing".to_string(),
                });
            }
            read_secret_file(&secret_path)?
        }
        StorageMode::None => {
            return Err(AuthError::VerificationFailed {
                platform: canonical,
                reason: "invalid storage mode 'none' in metadata".to_string(),
            });
        }
    };

    let actual_hash = account_hash(secret.as_bytes());
    if !constant_time_eq(actual_hash.as_bytes(), meta.account_hash.as_bytes()) {
        return Err(AuthError::VerificationFailed {
            platform: canonical,
            reason: "stored credential fingerprint does not match metadata".to_string(),
        });
    }

    Ok(VerifyAuthResult {
        platform: canonical.clone(),
        valid: true,
        storage_mode: meta.storage_mode,
        account_hash: Some(meta.account_hash),
        warning: warning_for_credential(&canonical).to_string(),
        detail: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aead_roundtrip_and_tamper_detection() {
        let cipher = ChaCha20Poly1305Cipher;
        let key = generate_master_key().expect("master key");
        let nonce = generate_nonce().expect("nonce");
        let plaintext = b"auth_token=super_secret_aead_value";
        let aad = b"beast-search:auth-enc:v1:x";

        let mut ct = cipher
            .encrypt(&key[..], &nonce, plaintext, aad)
            .expect("encrypt ok");
        let pt = cipher
            .decrypt(&key[..], &nonce, &ct, aad)
            .expect("decrypt ok");
        assert_eq!(pt, plaintext);

        // Tamper ciphertext byte
        ct[0] ^= 0x01;
        assert!(matches!(
            cipher.decrypt(&key[..], &nonce, &ct, aad),
            Err(AuthError::CipherError(_))
        ));
        ct[0] ^= 0x01;

        // Wrong AAD fails authentication
        assert!(matches!(
            cipher.decrypt(&key[..], &nonce, &ct, b"wrong-aad"),
            Err(AuthError::CipherError(_))
        ));

        // Wrong key fails authentication
        let wrong_key = generate_master_key().expect("wrong key");
        assert!(matches!(
            cipher.decrypt(&wrong_key[..], &nonce, &ct, aad),
            Err(AuthError::CipherError(_))
        ));
    }

    #[test]
    fn auth_enc_envelope_roundtrip_and_platform_binding() {
        let cipher = ChaCha20Poly1305Cipher;
        let key = generate_master_key().expect("master key");
        let secret = SecretString::new("sessionid=sealed_envelope_token");

        let mut blob = seal_auth_enc(&key, "instagram", &secret, &cipher).expect("seal ok");
        assert_eq!(&blob[..4], AUTH_ENC_MAGIC);
        assert_eq!(blob[4], AUTH_ENC_VERSION);

        let opened = open_auth_enc(&key, "instagram", &blob, &cipher).expect("open ok");
        assert_eq!(
            opened.expose_secret().unwrap(),
            "sessionid=sealed_envelope_token"
        );

        // Platform mismatch (AAD binding) fails
        assert!(matches!(
            open_auth_enc(&key, "x", &blob, &cipher),
            Err(AuthError::CipherError(_))
        ));

        // Tampered payload byte fails
        let last = blob.len() - 1;
        blob[last] ^= 0x80;
        assert!(matches!(
            open_auth_enc(&key, "instagram", &blob, &cipher),
            Err(AuthError::CipherError(_))
        ));
    }

    #[test]
    fn hmac_sha256_rfc4231_case_2() {
        assert_eq!(
            hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn auth_config_debug_redacts_secret_and_master_key() {
        let raw_secret = "ULTRA_SECRET_TOKEN_DO_NOT_PRINT_12345";
        let raw_key = Zeroizing::new([0xabu8; AEAD_KEY_LEN]);
        let cfg = AuthConfig {
            platform: "x".to_string(),
            auth_dir: PathBuf::from("/tmp/auth"),
            storage_mode: StorageMode::EncryptedFile,
            accept_tos: true,
            allow_plaintext_auth_file: false,
            secret: Some(SecretString::new(raw_secret)),
            master_key: Some(raw_key),
        };
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains(raw_secret), "Debug leaked secret: {dbg}");
        assert!(!dbg.contains("171"), "Debug leaked master key bytes: {dbg}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(dbg.contains("AuthConfig"));
    }

    #[test]
    fn os_keyring_error_mapping_never_leaks_secret_bytes() {
        let err = map_keyring_error(keyring::Error::NoDefaultStore);
        assert_eq!(err.code(), "KEYRING_UNAVAILABLE");

        let secret_bytes = b"RAW_SECRET_PAYLOAD_999".to_vec();
        let err = map_keyring_error(keyring::Error::BadEncoding(secret_bytes));
        assert!(!err.to_string().contains("RAW_SECRET_PAYLOAD_999"));
        assert_eq!(err.code(), "INVALID_ARGS");

        let secret_bytes = b"RAW_FORMAT_SECRET_888".to_vec();
        let err = map_keyring_error(keyring::Error::BadDataFormat(
            secret_bytes,
            Box::new(std::io::Error::other("boom")),
        ));
        assert!(!err.to_string().contains("RAW_FORMAT_SECRET_888"));
        assert_eq!(err.code(), "AUTH_CIPHER_ERROR");
    }

    #[test]
    fn generate_master_key_and_nonce_are_unique() {
        let k1 = generate_master_key().expect("k1");
        let k2 = generate_master_key().expect("k2");
        assert_ne!(&k1[..], &k2[..]);
        assert!(k1.iter().any(|&b| b != 0));

        let n1 = generate_nonce().expect("n1");
        let n2 = generate_nonce().expect("n2");
        assert_ne!(n1, n2);
    }

    #[test]
    fn wipe_bytes_zeroizes_memory() {
        let mut buf = vec![0x5au8; 64];
        wipe_bytes(&mut buf);
        assert!(buf.iter().all(|&b| b == 0));
    }

    #[test]
    fn custom_source_credential_ids_and_windows_safe_stems() {
        assert_eq!(normalize_credential_id("x").unwrap(), "x");
        assert_eq!(normalize_credential_id("twitter").unwrap(), "x");
        assert_eq!(normalize_credential_id("insta").unwrap(), "instagram");
        assert!(normalize_credential_id("youtube").is_err());
        assert!(normalize_credential_id("yt").is_err());
        assert_eq!(
            normalize_credential_id("source:my-api_01").unwrap(),
            "source:my-api_01"
        );
        assert_eq!(
            normalize_credential_id("source:My_Feed-2").unwrap(),
            "source:my_feed-2"
        );
        assert!(matches!(
            normalize_credential_id("myspace"),
            Err(AuthError::UnsupportedPlatform(_))
        ));
        assert!(matches!(
            normalize_credential_id("invalidplat"),
            Err(AuthError::UnsupportedPlatform(_))
        ));
        assert!(normalize_credential_id("../escape").is_err());
        assert!(normalize_credential_id("source:bad/slash").is_err());
        assert!(normalize_credential_id("-leading-dash").is_err());
        assert!(normalize_credential_id("").is_err());

        assert_eq!(credential_file_stem("x"), "x");
        assert_eq!(credential_file_stem("source:my-api"), "source__my-api");
        let dir = Path::new("/tmp/auth");
        assert_eq!(
            metadata_path(dir, "source:my-api"),
            PathBuf::from("/tmp/auth/source__my-api.meta.json")
        );
        assert_eq!(
            encrypted_secret_path(dir, "source:my-api"),
            PathBuf::from("/tmp/auth/source__my-api.auth.enc")
        );
    }

    #[test]
    fn custom_source_set_verify_load_and_fail_closed_keyring() {
        let dir = std::env::temp_dir().join(format!(
            "bs_auth_custom_src_{}_{}",
            std::process::id(),
            next_temp_nonce()
        ));
        let _ = fs::remove_dir_all(&dir);

        let secret = SecretString::new(concat!("sk_", "test_custom_byo_token"));
        // Fail-closed when keyring is unavailable and plaintext fallback not opted in.
        let err = set_auth(
            &dir,
            "source:my-news",
            &secret,
            SetAuthOptions {
                accept_tos: false,
                allow_plaintext_auth_file: false,
            },
            &DefaultUnavailableKeyring,
        )
        .expect_err("must fail closed without keyring");
        assert_eq!(err.code(), "KEYRING_UNAVAILABLE");

        // Social platform still requires --accept-tos.
        let tos_err = set_auth(
            &dir,
            "x",
            &secret,
            SetAuthOptions {
                accept_tos: false,
                allow_plaintext_auth_file: true,
            },
            &DefaultUnavailableKeyring,
        )
        .expect_err("social platform must require accept_tos");
        assert_eq!(tos_err.code(), "TOS_NOT_ACCEPTED");

        // Custom source works with explicit plaintext fallback without --accept-tos.
        let status = set_auth(
            &dir,
            "source:my-news",
            &secret,
            SetAuthOptions {
                accept_tos: false,
                allow_plaintext_auth_file: true,
            },
            &DefaultUnavailableKeyring,
        )
        .expect("custom source plaintext fallback ok");
        assert_eq!(status.platform, "source:my-news");
        assert!(status.configured);
        assert_eq!(status.storage_mode, StorageMode::PlaintextFile);
        assert!(status.storage_warning.is_some());

        let fp = credential_fingerprint(&dir, "source:my-news");
        assert_eq!(fp, status.account_hash);

        let loaded = load_secret_for_id(&dir, "source:my-news", &DefaultUnavailableKeyring)
            .expect("load ok")
            .expect("secret present");
        assert_eq!(
            loaded.expose_secret().unwrap(),
            concat!("sk_", "test_custom_byo_token")
        );

        let custom_list = list_custom_auth_statuses(&dir);
        assert_eq!(custom_list.len(), 1);
        assert_eq!(custom_list[0].platform, "source:my-news");

        let verified = verify_auth_record(&dir, "source:my-news", &DefaultUnavailableKeyring)
            .expect("verify ok");
        assert!(verified.valid);

        let removed =
            remove_auth(&dir, "source:my-news", &DefaultUnavailableKeyring).expect("remove ok");
        assert!(removed.removed);
        assert!(
            load_secret_for_id(&dir, "source:my-news", &DefaultUnavailableKeyring)
                .unwrap()
                .is_none()
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
