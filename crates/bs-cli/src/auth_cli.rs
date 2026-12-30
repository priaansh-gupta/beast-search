#![forbid(unsafe_code)]
//! CLI handlers for `bs auth` (`status`, `set`, `remove`, `verify`).
//!
//! Enforces fail-closed keyring handling, explicit `--accept-tos`, loud burner-account
//! and plaintext fallback warnings, zero secret display, and nested
//! [`bs_core::error_envelope::ErrorEnvelope`] error formatting.

use std::io::{self, Read};
use std::path::Path;

use bs_core::auth::{
    AuthError, AuthStatus, BURNER_WARNING, KeyringBackend, MAX_SECRET_BYTES, OsKeyring,
    RemoveAuthResult, SUPPORTED_AUTH_PLATFORMS, SecretString, SetAuthOptions, StorageMode,
    VerifyAuthResult, auth_status, default_auth_dir, is_social_platform, list_auth_statuses,
    list_custom_auth_statuses, remove_auth, set_auth, verify_auth_record, wipe_bytes,
};
use bs_core::error::{BeastError, Result};
use bs_core::error_envelope::ErrorEnvelope;

/// Maps an [`AuthError`] into a canonical non-retryable nested [`ErrorEnvelope`].
#[must_use]
pub fn auth_error_envelope(err: &AuthError) -> ErrorEnvelope {
    match err {
        AuthError::KeyringUnavailable(_) => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            "OS keyring is unavailable or inaccessible. Do not retry identically. Use a dedicated burner account only; if you accept restricted-permission local plaintext storage, re-run with --accept-tos --allow-plaintext-auth-file.",
        )
        .with_field("allow_plaintext_auth_file")
        .with_retry_example("bs auth set <platform> --stdin --accept-tos --allow-plaintext-auth-file")
        .with_exit_code(2),

        AuthError::TosNotAccepted { platform } => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            format!(
                "{BURNER_WARNING} Pass --accept-tos to explicitly acknowledge these risks."
            ),
        )
        .with_field("accept_tos")
        .with_retry_example(format!("bs auth set {platform} --stdin --accept-tos"))
        .with_exit_code(2),

        AuthError::UnsupportedPlatform(_) => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            format!(
                "Choose one of the social platforms ({}) or a custom source ID (`source:<id>` matching [a-z0-9][a-z0-9_-]{{0,63}}).",
                SUPPORTED_AUTH_PLATFORMS.join(", ")
            ),
        )
        .with_field("platform")
        .with_retry_example("bs auth status --json")
        .with_exit_code(2),

        AuthError::EmptyCredential => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            "Provide a non-empty credential via --stdin or --from-env <ENV_VAR>.",
        )
        .with_field("secret")
        .with_exit_code(2),

        AuthError::CredentialTooLarge { max_bytes } => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            format!("Supply a credential payload no larger than {max_bytes} bytes."),
        )
        .with_field("secret")
        .with_exit_code(2),

        AuthError::NotConfigured(platform) => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            format!("Configure credentials first with `bs auth set {platform} --stdin --accept-tos`."),
        )
        .with_field("platform")
        .with_exit_code(1),

        AuthError::VerificationFailed { .. } => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            "Re-store or remove the corrupted credential record before retrying.",
        )
        .with_exit_code(1),

        AuthError::InvalidInput(_) => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            "Pass exactly one of --stdin or --from-env <ENV_VAR> (raw CLI secret args are rejected).",
        )
        .with_exit_code(2),

        AuthError::CipherError(_) | AuthError::Io(_) | AuthError::Json(_) => ErrorEnvelope::new(
            err.code(),
            err.to_string(),
            false,
            "Inspect local auth directory permissions and metadata before retrying.",
        )
        .with_exit_code(1),
    }
}

/// Formats an [`AuthError`] cleanly for human-readable stderr output.
#[must_use]
pub fn format_auth_error_human(err: &AuthError) -> String {
    let env = auth_error_envelope(err);
    format!(
        "[{}] {}\nhint: {}",
        env.error.code, env.error.message, env.error.hint
    )
}

/// Reads a credential strictly from `--stdin` or `--from-env` (never from raw CLI arguments).
///
/// # Errors
///
/// Returns [`AuthError`] when both or neither sources are selected, the env var is unset,
/// stdin exceeds [`MAX_SECRET_BYTES`], or the payload is invalid UTF-8 / empty.
pub fn read_secret_from_sources<R, F>(
    from_stdin: bool,
    from_env: Option<&str>,
    stdin_reader: R,
    env_lookup: F,
) -> std::result::Result<SecretString, AuthError>
where
    R: Read,
    F: Fn(&str) -> Option<String>,
{
    match (from_stdin, from_env) {
        (true, Some(_)) => Err(AuthError::InvalidInput(
            "choose either --stdin or --from-env, not both".to_string(),
        )),
        (false, None) => Err(AuthError::InvalidInput(
            "missing credential source: pass --stdin or --from-env <ENV_VAR>".to_string(),
        )),
        (true, None) => {
            let mut buf = Vec::new();
            let limit = (MAX_SECRET_BYTES as u64).saturating_add(1);
            stdin_reader.take(limit).read_to_end(&mut buf)?;
            if buf.len() > MAX_SECRET_BYTES {
                wipe_bytes(&mut buf);
                return Err(AuthError::CredentialTooLarge {
                    max_bytes: MAX_SECRET_BYTES,
                });
            }
            while matches!(buf.last(), Some(b'\n' | b'\r')) {
                buf.pop();
            }
            let secret = SecretString::from_utf8_bytes(buf)?;
            if secret.as_bytes().iter().all(|b| b.is_ascii_whitespace()) {
                return Err(AuthError::EmptyCredential);
            }
            Ok(secret)
        }
        (false, Some(raw_name)) => {
            let name = raw_name.trim();
            if name.is_empty() {
                return Err(AuthError::InvalidInput(
                    "environment variable name for --from-env must not be empty".to_string(),
                ));
            }
            let value = env_lookup(name).ok_or_else(|| {
                AuthError::InvalidInput(format!("environment variable '{name}' is not set"))
            })?;
            let secret = SecretString::new(value);
            if secret.len() > MAX_SECRET_BYTES {
                return Err(AuthError::CredentialTooLarge {
                    max_bytes: MAX_SECRET_BYTES,
                });
            }
            if secret.as_bytes().iter().all(|b| b.is_ascii_whitespace()) {
                return Err(AuthError::EmptyCredential);
            }
            Ok(secret)
        }
    }
}

fn format_status_human(status: &AuthStatus) -> String {
    let hash_part = status.account_hash.as_deref().unwrap_or("-");
    let mut lines = vec![format!(
        "{}: configured={} storage_mode={} account_hash={hash_part}",
        status.platform,
        status.configured,
        status.storage_mode.as_str()
    )];
    if let Some(ref warn) = status.storage_warning {
        lines.push(warn.clone());
    }
    lines.join("\n")
}

fn format_statuses_human(statuses: &[AuthStatus]) -> String {
    let mut lines = Vec::with_capacity(statuses.len() + 1);
    lines.push(BURNER_WARNING.to_string());
    for s in statuses {
        lines.push(format_status_human(s));
    }
    lines.join("\n")
}

fn format_verify_human(res: &VerifyAuthResult) -> String {
    let hash_part = res.account_hash.as_deref().unwrap_or("-");
    format!(
        "{}\n{}: valid={} storage_mode={} account_hash={hash_part}",
        res.warning,
        res.platform,
        res.valid,
        res.storage_mode.as_str()
    )
}

fn format_remove_human(res: &RemoveAuthResult) -> String {
    let mut line = format!(
        "{}: removed={} metadata={} plaintext_file={} keyring_entry={}",
        res.platform,
        res.removed,
        res.removed_metadata,
        res.removed_plaintext_file,
        res.removed_keyring_entry
    );
    if let Some(ref warn) = res.warning {
        line.push('\n');
        line.push_str(warn);
    }
    line
}

/// Testable handler for `bs auth status`.
///
/// # Errors
///
/// Returns [`AuthError`] if `platform` is unsupported or metadata cannot be read/parsed.
pub fn handle_auth_status(
    auth_dir: &Path,
    platform: Option<&str>,
    as_json: bool,
) -> std::result::Result<String, AuthError> {
    if let Some(plat) = platform {
        let status = auth_status(auth_dir, plat)?;
        if as_json {
            Ok(serde_json::to_string_pretty(&status)?)
        } else {
            Ok(format!(
                "{}\n{}",
                status.warning,
                format_status_human(&status)
            ))
        }
    } else {
        let mut statuses = list_auth_statuses(auth_dir);
        statuses.extend(list_custom_auth_statuses(auth_dir));
        if as_json {
            Ok(serde_json::to_string_pretty(&statuses)?)
        } else {
            Ok(format_statuses_human(&statuses))
        }
    }
}

/// Testable handler for `bs auth set`.
///
/// # Errors
///
/// Returns [`AuthError`] on missing `--accept-tos`, invalid platform/secret, fail-closed
/// `KEYRING_UNAVAILABLE`, or storage I/O failure.
pub fn handle_auth_set(
    auth_dir: &Path,
    platform: &str,
    secret: &SecretString,
    accept_tos: bool,
    allow_plaintext_auth_file: bool,
    as_json: bool,
    keyring: &dyn KeyringBackend,
) -> std::result::Result<String, AuthError> {
    let opts = SetAuthOptions {
        accept_tos,
        allow_plaintext_auth_file,
    };
    let status = set_auth(auth_dir, platform, secret, opts, keyring)?;
    if as_json {
        Ok(serde_json::to_string_pretty(&status)?)
    } else {
        let header = if is_social_platform(&status.platform) {
            BURNER_WARNING
        } else {
            &status.warning
        };
        let mut out = format!("{header}\n{}", format_status_human(&status));
        if status.storage_mode == StorageMode::PlaintextFile && status.storage_warning.is_none() {
            out.push('\n');
            out.push_str(bs_core::auth::PLAINTEXT_STORAGE_WARNING);
        }
        Ok(out)
    }
}

/// Testable handler for `bs auth remove`.
///
/// # Errors
///
/// Returns [`AuthError`] if `platform` is unsupported or file removal fails.
pub fn handle_auth_remove(
    auth_dir: &Path,
    platform: &str,
    as_json: bool,
    keyring: &dyn KeyringBackend,
) -> std::result::Result<String, AuthError> {
    let res = remove_auth(auth_dir, platform, keyring)?;
    if as_json {
        Ok(serde_json::to_string_pretty(&res)?)
    } else {
        Ok(format_remove_human(&res))
    }
}

/// Testable handler for `bs auth verify`.
///
/// # Errors
///
/// Returns [`AuthError`] if unconfigured, tampered, or keyring is unavailable.
pub fn handle_auth_verify(
    auth_dir: &Path,
    platform: &str,
    as_json: bool,
    keyring: &dyn KeyringBackend,
) -> std::result::Result<String, AuthError> {
    let res = verify_auth_record(auth_dir, platform, keyring)?;
    if as_json {
        Ok(serde_json::to_string_pretty(&res)?)
    } else {
        Ok(format_verify_human(&res))
    }
}

fn emit_auth_error(err: AuthError, as_json: bool) -> BeastError {
    if as_json {
        let env = auth_error_envelope(&err);
        BeastError::Config(env.to_json_string())
    } else {
        BeastError::Config(format_auth_error_human(&err))
    }
}

/// Executes `bs auth status` against [`default_auth_dir`].
///
/// # Errors
///
/// Returns [`BeastError::Config`] (after emitting nested JSON error when `as_json` is `true`).
pub fn run_auth_status(platform: Option<String>, as_json: bool) -> Result<()> {
    let auth_dir = default_auth_dir();
    match handle_auth_status(&auth_dir, platform.as_deref(), as_json) {
        Ok(out) => {
            println!("{out}");
            Ok(())
        }
        Err(err) => Err(emit_auth_error(err, as_json)),
    }
}

/// Executes `bs auth set` against [`default_auth_dir`] with [`OsKeyring`].
///
/// # Errors
///
/// Returns [`BeastError::Config`] (after emitting nested JSON error when `as_json` is `true`).
pub fn run_auth_set(
    platform: String,
    accept_tos: bool,
    allow_plaintext_auth_file: bool,
    from_stdin: bool,
    from_env: Option<String>,
    as_json: bool,
) -> Result<()> {
    let canonical = match bs_core::auth::normalize_platform(&platform) {
        Ok(p) => p,
        Err(err) => return Err(emit_auth_error(err, as_json)),
    };
    let secret =
        match read_secret_from_sources(from_stdin, from_env.as_deref(), io::stdin(), |name| {
            std::env::var(name).ok()
        }) {
            Ok(sec) => sec,
            Err(err) => return Err(emit_auth_error(err, as_json)),
        };

    let auth_dir = default_auth_dir();
    let keyring = OsKeyring::new();
    match handle_auth_set(
        &auth_dir,
        &canonical,
        &secret,
        accept_tos,
        allow_plaintext_auth_file,
        as_json,
        &keyring,
    ) {
        Ok(out) => {
            println!("{out}");
            Ok(())
        }
        Err(err) => Err(emit_auth_error(err, as_json)),
    }
}

/// Executes `bs auth remove` against [`default_auth_dir`] with [`OsKeyring`].
///
/// # Errors
///
/// Returns [`BeastError::Config`] (after emitting nested JSON error when `as_json` is `true`).
pub fn run_auth_remove(platform: String, as_json: bool) -> Result<()> {
    let auth_dir = default_auth_dir();
    let keyring = OsKeyring::new();
    match handle_auth_remove(&auth_dir, &platform, as_json, &keyring) {
        Ok(out) => {
            println!("{out}");
            Ok(())
        }
        Err(err) => Err(emit_auth_error(err, as_json)),
    }
}

/// Executes `bs auth verify` against [`default_auth_dir`] with [`OsKeyring`].
///
/// # Errors
///
/// Returns [`BeastError::Config`] (after emitting nested JSON error when `as_json` is `true`).
pub fn run_auth_verify(platform: String, as_json: bool) -> Result<()> {
    let auth_dir = default_auth_dir();
    let keyring = OsKeyring::new();
    match handle_auth_verify(&auth_dir, &platform, as_json, &keyring) {
        Ok(out) => {
            println!("{out}");
            Ok(())
        }
        Err(err) => Err(emit_auth_error(err, as_json)),
    }
}
