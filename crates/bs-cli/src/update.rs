#![forbid(unsafe_code)]
//! Self-update command (`bs update` / `bs upgrade`) fetching verified GitHub Releases.

use std::io::{Cursor, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use bs_core::BeastFetcher;
use bs_core::error::{BeastError, Result};
use bs_core::http_util::read_reader_capped;
use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::cli::McpModeArg;
use crate::install_mcp::{McpClient, install_mcp_configs_for_clients};
use crate::interactive::status_line;
use crate::uninstall::{InstalledState, inspect_installed_beast_clients};

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/priaansh-gupta/beast-search/releases/latest";
const RELEASE_DOWNLOAD_BASE: &str =
    "https://github.com/priaansh-gupta/beast-search/releases/download";
const MAX_SHA256_BYTES: usize = 16 * 1024;
const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
const MAX_EXTRACTED_BINARY_BYTES: usize = 128 * 1024 * 1024;

static UPDATE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
}

/// Executes `bs update` / `bs upgrade`.
pub async fn run_update(check_only: bool, target_tag: Option<String>, as_json: bool) -> Result<()> {
    let no_sync = std::env::var_os("BS_UPDATE_NO_SYNC").is_some_and(|v| {
        let s = v.to_string_lossy();
        let t = s.trim();
        !t.is_empty() && t != "0" && !t.eq_ignore_ascii_case("false")
    });
    run_update_with_sync(check_only, target_tag, as_json, no_sync).await
}

/// Executes `bs update` with explicit opt-out (`no_sync`) for refreshing installed IDE configs.
pub async fn run_update_with_sync(
    check_only: bool,
    target_tag: Option<String>,
    as_json: bool,
    no_sync: bool,
) -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let fetcher = BeastFetcher::new()?;

    let latest_tag = match target_tag {
        Some(tag) => normalize_and_validate_tag(&tag)?,
        None => {
            status_line(as_json, "update", "checking GitHub Releases...");
            let raw = fetch_latest_tag(&fetcher).await?;
            normalize_and_validate_tag(&raw)?
        }
    };
    let latest_ver = latest_tag.strip_prefix('v').unwrap_or(&latest_tag);

    if !is_newer_version(current, latest_ver) {
        if as_json {
            let payload = serde_json::json!({
                "current": current,
                "latest": latest_ver,
                "latest_tag": latest_tag,
                "update_available": false,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&payload).unwrap_or_default()
            );
        } else {
            println!("Beast Search is already up to date (v{current}).");
        }
        return Ok(());
    }

    if check_only {
        if as_json {
            let payload = serde_json::json!({
                "current": current,
                "latest": latest_ver,
                "latest_tag": latest_tag,
                "update_available": true,
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&payload).unwrap_or_default()
            );
        } else {
            println!("Update available: v{current} -> {latest_tag}");
        }
        return Ok(());
    }

    let (asset_name, bin_name, is_zip) = platform_asset()?;
    let archive_url = format!("{RELEASE_DOWNLOAD_BASE}/{latest_tag}/{asset_name}");
    let sha_url = format!("{archive_url}.sha256");

    status_line(
        as_json,
        "update",
        &format!("downloading {latest_tag} ({asset_name})..."),
    );
    let sha_bytes = download_bytes(&fetcher, &sha_url, MAX_SHA256_BYTES).await?;
    let expected_sha = parse_sha256_file(&String::from_utf8_lossy(&sha_bytes))?;
    let archive_bytes = download_bytes(&fetcher, &archive_url, MAX_ARCHIVE_BYTES).await?;

    status_line(as_json, "update", "verifying SHA-256 checksum...");

    let actual_sha = sha256_hex(&archive_bytes);
    if actual_sha != expected_sha {
        return Err(BeastError::Config(format!(
            "SHA-256 mismatch for {asset_name}: expected {expected_sha}, got {actual_sha}"
        )));
    }

    let new_binary = if is_zip {
        extract_from_zip(&archive_bytes, bin_name)?
    } else {
        extract_from_tar_gz(&archive_bytes, bin_name)?
    };

    let exe_path = std::env::current_exe()?;
    if let Some(managed) = detect_managed_install(&exe_path) {
        return Err(BeastError::Config(format!(
            "`bs` is managed by {} at '{}'. Run `{}` to upgrade.",
            managed.manager,
            exe_path.display(),
            managed.upgrade_cmd
        )));
    }
    let target_path = target_install_path(&exe_path, &latest_tag);
    let is_wrapper_cache = target_path != exe_path;
    if is_wrapper_cache && let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    replace_executable(&target_path, &new_binary)?;
    let synced_clients = if no_sync {
        Vec::new()
    } else {
        match sync_installed_beast_clients_in(&target_path, None, None) {
            Ok(clients) => clients,
            Err(err) => {
                if !as_json {
                    eprintln!("warning: updated binary, but failed to sync IDE plugins: {err}");
                }
                Vec::new()
            }
        }
    };
    if as_json {
        let synced_names: Vec<String> = synced_clients.iter().map(ToString::to_string).collect();
        let payload = serde_json::json!({
            "current": current,
            "latest": latest_ver,
            "latest_tag": latest_tag,
            "updated": true,
            "path": target_path,
            "wrapper_cache_install": is_wrapper_cache,
            "synced_clients": synced_names,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_default()
        );
    } else {
        if is_wrapper_cache {
            println!(
                "Updated cached wrapper binary: v{current} -> {latest_tag} ({})",
                target_path.display()
            );
        } else {
            println!("Updated bs: v{current} -> {latest_tag}");
        }
        if !synced_clients.is_empty() {
            let names: Vec<String> = synced_clients.iter().map(ToString::to_string).collect();
            println!("Synced existing IDE install(s): {}", names.join(", "));
        }
    }
    Ok(())
}

/// Non-destructively refreshes already-installed `beast-search` clients/plugins.
///
/// Skips uninstalled clients and malformed JSON configs, preserving all sibling entries.
fn sync_installed_beast_clients_in(
    binary_path: &Path,
    home_override: Option<&Path>,
    appdata_override: Option<&Path>,
) -> Result<Vec<McpClient>> {
    let inspected = inspect_installed_beast_clients(home_override, appdata_override)?;
    let installed: Vec<McpClient> = inspected
        .into_iter()
        .filter(|info| info.state == InstalledState::Installed)
        .map(|info| info.client)
        .collect();
    if installed.is_empty() {
        return Ok(Vec::new());
    }
    install_mcp_configs_for_clients(
        &installed,
        binary_path,
        McpModeArg::Lean,
        &[],
        false,
        home_override,
        appdata_override,
    )?;
    Ok(installed)
}

/// Executes `bs update` with an optional post-update `--setup` hook.
///
/// Coordinator wiring hook: once `runtime_fetch` and `cli.rs` `--setup` flag are
/// connected, pass the setup callback (e.g. local runtime asset refresh and MCP
/// config refresh) so it runs only after a successful binary update.
pub async fn run_update_with_setup<F>(
    check_only: bool,
    target_tag: Option<String>,
    as_json: bool,
    setup: bool,
    on_setup: F,
) -> Result<()>
where
    F: FnOnce() -> Result<()>,
{
    run_update(check_only, target_tag, as_json).await?;
    if setup && !check_only {
        on_setup()?;
    }
    Ok(())
}

struct ManagedInstall {
    manager: &'static str,
    upgrade_cmd: &'static str,
}

fn detect_managed_install(exe_path: &Path) -> Option<ManagedInstall> {
    detect_managed_install_with(
        exe_path,
        cfg!(target_os = "linux"),
        Path::new("/.dockerenv").exists(),
    )
}

fn detect_managed_install_with(
    exe_path: &Path,
    is_linux: bool,
    has_dockerenv: bool,
) -> Option<ManagedInstall> {
    if is_linux && has_dockerenv {
        return Some(ManagedInstall {
            manager: "Docker",
            upgrade_cmd: "docker pull ghcr.io/priaansh-gupta/beast-search:latest",
        });
    }
    let normalized = exe_path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    if normalized.contains("/cellar/beast-search/") {
        return Some(ManagedInstall {
            manager: "Homebrew",
            upgrade_cmd: "brew upgrade beast-search",
        });
    }
    if normalized.contains("/scoop/apps/beast-search/") {
        return Some(ManagedInstall {
            manager: "Scoop",
            upgrade_cmd: "scoop update beast-search",
        });
    }
    if normalized.contains("/microsoft/winget/packages/") || normalized.contains("/winget/links/") {
        return Some(ManagedInstall {
            manager: "Winget",
            upgrade_cmd: "winget upgrade priaansh-gupta.beast-search",
        });
    }
    if is_linux && normalized == "/usr/bin/bs" {
        return Some(ManagedInstall {
            manager: "system package manager (AUR)",
            upgrade_cmd: "paru -Syu beast-search",
        });
    }
    None
}

fn target_install_path(current_exe: &Path, latest_tag: &str) -> std::path::PathBuf {
    let Some(version_dir) = current_exe.parent() else {
        return current_exe.to_path_buf();
    };
    let Some(cache_root) = version_dir.parent() else {
        return current_exe.to_path_buf();
    };
    let Some(exe_name) = current_exe.file_name() else {
        return current_exe.to_path_buf();
    };
    let is_cache_root = cache_root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("beast-search"));
    let is_version_dir = version_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| {
            n.starts_with(['v', 'V']) && n.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        });
    if is_cache_root && is_version_dir {
        cache_root.join(latest_tag).join(exe_name)
    } else {
        current_exe.to_path_buf()
    }
}

fn normalize_and_validate_tag(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    let tag = if trimmed.starts_with('v') {
        trimmed.to_string()
    } else {
        format!("v{trimmed}")
    };
    let rest = tag.strip_prefix('v').unwrap_or("");
    let valid_start = rest.as_bytes().first().is_some_and(u8::is_ascii_digit);
    let valid_chars = rest
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !valid_start || !valid_chars || tag.contains("..") {
        return Err(BeastError::Config(format!(
            "invalid release tag '{raw}': expected v<semver> containing only [A-Za-z0-9._-]"
        )));
    }
    Ok(tag)
}

fn is_transient_http_status(status: u16) -> bool {
    matches!(status, 409 | 429 | 500..=599)
}

async fn retry_transient_async<T, F, Fut>(
    max_attempts: usize,
    base_backoff: std::time::Duration,
    mut op: F,
    mut is_transient_value: impl FnMut(&T) -> bool,
    mut on_exhausted: impl FnMut(T) -> Result<T>,
) -> Result<T>
where
    F: FnMut(usize) -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let attempts = max_attempts.max(1);
    for attempt in 1..=attempts {
        match op(attempt).await {
            Ok(val) if is_transient_value(&val) && attempt < attempts => {
                if !base_backoff.is_zero() {
                    tokio::time::sleep(base_backoff * attempt as u32).await;
                }
            }
            Ok(val) if is_transient_value(&val) => return on_exhausted(val),
            Ok(val) => return Ok(val),
            Err(err)
                if attempt < attempts
                    && matches!(
                        err,
                        BeastError::Transport(_)
                            | BeastError::Timeout
                            | BeastError::DnsResolutionFailed { .. }
                    ) =>
            {
                if !base_backoff.is_zero() {
                    tokio::time::sleep(base_backoff * attempt as u32).await;
                }
            }
            Err(err) => return Err(err),
        }
    }
    unreachable!("max_attempts is clamped to >= 1")
}

async fn fetch_with_retry(
    fetcher: &BeastFetcher,
    build_req: impl Fn() -> FetchRequest,
    context: &str,
) -> Result<bs_core::traits::FetchResponse> {
    retry_transient_async(
        3,
        std::time::Duration::from_millis(250),
        |_attempt| fetcher.fetch(build_req()),
        |resp| is_transient_http_status(resp.status),
        |resp| {
            Err(BeastError::Config(format!(
                "{context} failed with HTTP {}",
                resp.status
            )))
        },
    )
    .await
}

async fn fetch_latest_tag(fetcher: &BeastFetcher) -> Result<String> {
    let ua = format!("beast-search/{}", env!("CARGO_PKG_VERSION"));
    let resp = fetch_with_retry(
        fetcher,
        || {
            let mut req = FetchRequest::get(LATEST_RELEASE_API);
            req.impersonate = ImpersonateProfile::None;
            req.stealthy_headers = false;
            req.solve_challenges = false;
            req.allow_fallbacks = false;
            req.headers.push((
                "Accept".to_string(),
                "application/vnd.github+json".to_string(),
            ));
            req.headers.push(("User-Agent".to_string(), ua.clone()));
            req
        },
        "GitHub release check",
    )
    .await?;
    if resp.status >= 400 {
        return Err(BeastError::Config(format!(
            "GitHub release check failed with HTTP {}",
            resp.status
        )));
    }
    let parsed: GitHubRelease = serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::Config(format!("invalid release JSON: {e}")))?;
    Ok(parsed.tag_name)
}

async fn download_bytes(fetcher: &BeastFetcher, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    let ua = format!("beast-search/{}", env!("CARGO_PKG_VERSION"));
    let resp = fetch_with_retry(
        fetcher,
        || {
            let mut req = FetchRequest::get(url);
            req.impersonate = ImpersonateProfile::None;
            req.stealthy_headers = false;
            req.solve_challenges = false;
            req.allow_fallbacks = false;
            req.allow_binary = true;
            req.max_bytes = max_bytes;
            req.timeout_ms = 60_000;
            req.headers.push(("User-Agent".to_string(), ua.clone()));
            req
        },
        &format!("download failed ({url})"),
    )
    .await?;
    if resp.status >= 400 {
        return Err(BeastError::Config(format!(
            "download failed ({url}): HTTP {}",
            resp.status
        )));
    }
    Ok(resp.body.to_vec())
}

fn platform_asset() -> Result<(&'static str, &'static str, bool)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok(("bs-x86_64-unknown-linux-musl.tar.gz", "bs", false)),
        ("linux", "aarch64") => Ok(("bs-aarch64-unknown-linux-musl.tar.gz", "bs", false)),
        ("macos", "aarch64") => Ok(("bs-aarch64-apple-darwin.tar.gz", "bs", false)),
        ("macos", "x86_64") => Ok(("bs-x86_64-apple-darwin.tar.gz", "bs", false)),
        ("windows", "x86_64") => Ok(("bs-x86_64-pc-windows-msvc.zip", "bs.exe", true)),
        (os, arch) => Err(BeastError::Config(format!(
            "no prebuilt release binary for {os}/{arch}; use `cargo install bs-cli` instead"
        ))),
    }
}

/// Compares `current` and `candidate` semantic version strings (`X.Y.Z`).
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> Option<(u64, u64, u64)> {
        let clean = s.trim().trim_start_matches('v').split('-').next()?;
        let mut parts = clean.split('.');
        let maj = parts.next()?.parse().ok()?;
        let min = parts.next()?.parse().ok()?;
        let pat = parts.next()?.parse().ok()?;
        Some((maj, min, pat))
    };
    matches!((parse(current), parse(candidate)), (Some(c), Some(n)) if n > c)
}

/// Extracts the lowercase 64-char hex digest from a `.sha256` file line.
pub fn parse_sha256_file(contents: &str) -> Result<String> {
    let token = contents
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err(BeastError::Config("invalid .sha256 checksum file".into()))
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn extract_from_tar_gz(archive: &[u8], bin_name: &str) -> Result<Vec<u8>> {
    let gz = GzDecoder::new(Cursor::new(archive));
    let mut tar = tar::Archive::new(gz);
    for entry_res in tar.entries()? {
        let entry = entry_res?;
        let path = entry.path()?;
        if path.file_name().and_then(|n| n.to_str()) == Some(bin_name) {
            return read_reader_capped(entry, MAX_EXTRACTED_BINARY_BYTES);
        }
    }
    Err(BeastError::Config(format!(
        "archive did not contain `{bin_name}`"
    )))
}

fn extract_from_zip(archive: &[u8], bin_name: &str) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|e| BeastError::Config(format!("invalid zip archive: {e}")))?;
    for idx in 0..zip.len() {
        let file = zip
            .by_index(idx)
            .map_err(|e| BeastError::Config(format!("zip entry error: {e}")))?;
        let name = file
            .name()
            .map_err(|e| BeastError::Config(format!("zip entry name error: {e}")))?;
        let name_match = Path::new(name.as_ref())
            .file_name()
            .and_then(|n| n.to_str())
            == Some(bin_name);
        if name_match {
            return read_reader_capped(file, MAX_EXTRACTED_BINARY_BYTES);
        }
    }
    Err(BeastError::Config(format!(
        "zip archive did not contain `{bin_name}`"
    )))
}

#[cfg(any(windows, test))]
fn unique_backup_path(exe_path: &Path, pid: u32, seq: u64) -> std::path::PathBuf {
    let file_name = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bs.exe");
    exe_path.with_file_name(format!("{file_name}.old.{pid}.{seq}"))
}

#[cfg(any(windows, test))]
fn sweep_stale_backups(parent: &Path, exe_file_name: &str) {
    let prefix = format!("{exe_file_name}.old");
    let dot_prefix = format!("{prefix}.");
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && (s == prefix || s.starts_with(&dot_prefix))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn replace_executable(exe_path: &Path, new_bytes: &[u8]) -> Result<()> {
    let parent = exe_path
        .parent()
        .ok_or_else(|| BeastError::Config("cannot resolve executable directory".into()))?;
    let seq = UPDATE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let staging = parent.join(format!(".bs-update.{}.{seq}.tmp", std::process::id()));

    let write_res = (|| -> Result<()> {
        let mut file = std::fs::File::create(&staging)?;
        file.write_all(new_bytes)?;
        file.sync_all()?;
        drop(file);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755))?;
            std::fs::rename(&staging, exe_path)?;
        }

        #[cfg(windows)]
        {
            let exe_name = exe_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("bs.exe");
            sweep_stale_backups(parent, exe_name);
            let backup = unique_backup_path(exe_path, std::process::id(), seq);
            let backed_up = if exe_path.exists() {
                let mut last_err = None;
                let mut renamed = false;
                for attempt in 0..8u64 {
                    match std::fs::rename(exe_path, &backup) {
                        Ok(()) => {
                            renamed = true;
                            break;
                        }
                        Err(err)
                            if bs_core::fs_atomic::is_transient_windows_lock(&err)
                                && attempt < 7 =>
                        {
                            last_err = Some(err);
                            std::thread::sleep(std::time::Duration::from_millis(
                                10 * (1 << attempt.min(5)),
                            ));
                        }
                        Err(err) => {
                            last_err = Some(err);
                            break;
                        }
                    }
                }
                if !renamed && let Some(err) = last_err {
                    if err.kind() == std::io::ErrorKind::PermissionDenied
                        || err.raw_os_error() == Some(5)
                    {
                        return Err(BeastError::Config(format!(
                            "could not replace '{}' ({err}). Close running `bs` / MCP server processes and retry, or upgrade via `npm i -g @priaansh-gupta/beast-search`.",
                            exe_path.display()
                        )));
                    }
                    return Err(err.into());
                }
                true
            } else {
                false
            };
            let mut stage_err = None;
            let mut staged = false;
            for attempt in 0..8u64 {
                match std::fs::rename(&staging, exe_path) {
                    Ok(()) => {
                        staged = true;
                        break;
                    }
                    Err(err)
                        if bs_core::fs_atomic::is_transient_windows_lock(&err) && attempt < 7 =>
                    {
                        stage_err = Some(err);
                        std::thread::sleep(std::time::Duration::from_millis(
                            10 * (1 << attempt.min(5)),
                        ));
                    }
                    Err(err) => {
                        stage_err = Some(err);
                        break;
                    }
                }
            }
            if !staged && let Some(err) = stage_err {
                if backed_up {
                    let _ = std::fs::rename(&backup, exe_path);
                }
                return Err(err.into());
            }
            if backed_up {
                let _ = std::fs::remove_file(&backup);
            }
        }
        Ok(())
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    write_res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_and_sha256_helpers_work() {
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.1", "0.2.0"));
        assert!(!is_newer_version("0.1.1", "0.1.1"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));

        let sum = sha256_hex(b"hello");
        assert_eq!(sum.len(), 64);
        assert_eq!(
            parse_sha256_file(&format!("{sum}  bs.tar.gz\n")).unwrap(),
            sum
        );
        assert!(parse_sha256_file("not-a-hash").is_err());
    }

    #[test]
    fn validates_release_tags_against_path_injection() {
        assert_eq!(normalize_and_validate_tag("0.2.0").unwrap(), "v0.2.0");
        assert_eq!(
            normalize_and_validate_tag("v0.2.0-rc.1").unwrap(),
            "v0.2.0-rc.1"
        );
        for bad in [
            "../evil",
            "v0.2.0/foo",
            "v0.2.0?x=1",
            "v0.2.0#frag",
            "v..1",
            "latest",
        ] {
            assert!(
                normalize_and_validate_tag(bad).is_err(),
                "should reject {bad}"
            );
        }
    }

    #[test]
    fn unique_backup_path_and_stale_sweep_work() {
        let dir = std::env::temp_dir().join(format!("bs-update-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let exe = dir.join("bs.exe");

        let b1 = unique_backup_path(&exe, 1234, 0);
        let b2 = unique_backup_path(&exe, 1234, 1);
        assert_ne!(b1, b2);
        assert!(
            b1.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("bs.exe.old.1234.")
        );
        assert!(
            b2.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("bs.exe.old.1234.")
        );

        let stale = dir.join("bs.exe.old");
        let keep = dir.join("other.txt");
        let keep_older = dir.join("bs.exe.older");
        std::fs::write(&stale, b"old").unwrap();
        std::fs::write(&b1, b"old1").unwrap();
        std::fs::write(&keep, b"keep").unwrap();
        std::fs::write(&keep_older, b"keep-older").unwrap();

        sweep_stale_backups(&dir, "bs.exe");
        assert!(!stale.exists());
        assert!(!b1.exists());
        assert!(keep.exists());
        assert!(keep_older.exists(), "must not delete bs.exe.older");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn retry_transient_async_retries_http_and_errors_up_to_limit() {
        assert!(is_transient_http_status(409));
        assert!(is_transient_http_status(429));
        assert!(is_transient_http_status(503));
        assert!(!is_transient_http_status(404));

        let mut calls = 0usize;
        let result = retry_transient_async(
            3,
            std::time::Duration::from_millis(0),
            |attempt| {
                calls += 1;
                async move {
                    match attempt {
                        1 => Ok(503u16),
                        2 => Err(BeastError::Transport("transient reset".into())),
                        _ => Ok(200u16),
                    }
                }
            },
            |status| is_transient_http_status(*status),
            |status| Err(BeastError::Config(format!("HTTP {status}"))),
        )
        .await
        .unwrap();
        assert_eq!(result, 200);
        assert_eq!(calls, 3);

        let mut exhausted_calls = 0usize;
        let err = retry_transient_async(
            3,
            std::time::Duration::from_millis(0),
            |_| {
                exhausted_calls += 1;
                async move { Ok(429u16) }
            },
            |status| is_transient_http_status(*status),
            |status| Err(BeastError::Config(format!("exhausted HTTP {status}"))),
        )
        .await
        .unwrap_err();
        assert_eq!(exhausted_calls, 3);
        assert!(err.to_string().contains("429"));
    }

    #[test]
    fn target_install_path_uses_versioned_cache_dir_for_cached_binary() {
        let cached = Path::new("/home/user/.cache/beast-search/v0.4.5/bs");
        assert_eq!(
            target_install_path(cached, "v0.4.9"),
            std::path::PathBuf::from("/home/user/.cache/beast-search/v0.4.9/bs")
        );

        let system_bin = Path::new("/usr/local/bin/bs");
        assert_eq!(
            target_install_path(system_bin, "v0.4.9"),
            std::path::PathBuf::from("/usr/local/bin/bs")
        );

        #[cfg(windows)]
        {
            let win_localappdata =
                Path::new(r"C:\Users\alice\AppData\Local\beast-search\v0.5.1\bs.exe");
            assert_eq!(
                target_install_path(win_localappdata, "v0.5.2"),
                std::path::PathBuf::from(
                    r"C:\Users\alice\AppData\Local\beast-search\v0.5.2\bs.exe"
                )
            );
        }
    }

    #[test]
    fn detects_managed_package_installs() {
        assert_eq!(
            detect_managed_install_with(
                Path::new("/opt/homebrew/Cellar/beast-search/0.5.1/bin/bs"),
                false,
                false
            )
            .map(|m| m.upgrade_cmd),
            Some("brew upgrade beast-search")
        );
        assert_eq!(
            detect_managed_install_with(
                Path::new(r"C:\Users\alice\scoop\apps\beast-search\current\bs.exe"),
                false,
                false
            )
            .map(|m| m.upgrade_cmd),
            Some("scoop update beast-search")
        );
        assert_eq!(
            detect_managed_install_with(
                Path::new(
                    r"C:\Users\alice\AppData\Local\Microsoft\WinGet\Packages\priaansh-gupta.beast-search_Microsoft.Winget.Source\bs.exe"
                ),
                false,
                false
            )
            .map(|m| m.upgrade_cmd),
            Some("winget upgrade priaansh-gupta.beast-search")
        );
        assert_eq!(
            detect_managed_install_with(Path::new("/usr/bin/bs"), true, false)
                .map(|m| m.upgrade_cmd),
            Some("paru -Syu beast-search")
        );
        assert_eq!(
            detect_managed_install_with(Path::new("/usr/local/bin/bs"), true, true)
                .map(|m| m.upgrade_cmd),
            Some("docker pull ghcr.io/priaansh-gupta/beast-search:latest")
        );
        assert!(
            detect_managed_install_with(
                Path::new("/home/alice/.cache/beast-search/v0.5.1/bs"),
                true,
                false
            )
            .is_none()
        );
    }

    #[test]
    fn replace_executable_handles_existing_and_new_targets() {
        let dir = std::env::temp_dir().join(format!(
            "bs-replace-exe-test-{}-{}",
            std::process::id(),
            UPDATE_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::create_dir_all(&dir);

        // Brand-new non-existing versioned target
        let new_target = dir.join("v0.4.10").join("bs.exe");
        std::fs::create_dir_all(new_target.parent().unwrap()).unwrap();
        assert!(!new_target.exists());
        replace_executable(&new_target, b"new-bin-v1").unwrap();
        assert_eq!(std::fs::read(&new_target).unwrap(), b"new-bin-v1");

        // Existing target replacement
        replace_executable(&new_target, b"new-bin-v2").unwrap();
        assert_eq!(std::fs::read(&new_target).unwrap(), b"new-bin-v2");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_installed_beast_clients_refreshes_only_installed_and_preserves_siblings() {
        let tmp = tempfile::tempdir().unwrap();
        let cursor_path = tmp.path().join(".cursor").join("mcp.json");
        std::fs::create_dir_all(cursor_path.parent().unwrap()).unwrap();
        std::fs::write(
            &cursor_path,
            r#"{"mcpServers":{"other":{"command":"other-bin"},"beast-search":{"command":"/old/bs","args":["mcp","--mode","full"]}}}"#,
        )
        .unwrap();

        let synced = sync_installed_beast_clients_in(
            Path::new("/new/bs"),
            Some(tmp.path()),
            Some(tmp.path()),
        )
        .unwrap();
        assert_eq!(synced, vec![McpClient::Cursor]);

        let updated: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cursor_path).unwrap()).unwrap();
        assert_eq!(
            updated["mcpServers"]["other"]["command"],
            serde_json::json!("other-bin")
        );
        assert_eq!(
            updated["mcpServers"]["beast-search"]["command"],
            serde_json::json!("/new/bs")
        );
        assert_eq!(
            updated["mcpServers"]["beast-search"]["args"],
            serde_json::json!(["mcp"])
        );
        assert!(!tmp.path().join(".codex").join("config.toml").exists());
    }
}
