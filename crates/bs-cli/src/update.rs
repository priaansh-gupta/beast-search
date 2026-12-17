#![forbid(unsafe_code)]
//! Self-update command (`bs update` / `bs upgrade`) fetching verified GitHub Releases.

use std::io::{Cursor, Read};
use std::path::Path;

use bs_core::BeastFetcher;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{FetchRequest, Fetcher, ImpersonateProfile};
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::interactive::status_line;

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/priaansh-gupta/beast-search/releases/latest";
const RELEASE_DOWNLOAD_BASE: &str =
    "https://github.com/priaansh-gupta/beast-search/releases/download";

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
}

/// Executes `bs update` / `bs upgrade`.
pub async fn run_update(check_only: bool, target_tag: Option<String>) -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let fetcher = BeastFetcher::new()?;

    let latest_tag = match target_tag {
        Some(tag) => normalize_tag(&tag),
        None => {
            status_line(false, "update", "checking GitHub Releases...");
            fetch_latest_tag(&fetcher).await?
        }
    };
    let latest_ver = latest_tag.strip_prefix('v').unwrap_or(&latest_tag);

    if !is_newer_version(current, latest_ver) {
        println!("Beast Search is already up to date (v{current}).");
        return Ok(());
    }

    if check_only {
        println!("Update available: v{current} -> {latest_tag}");
        return Ok(());
    }

    let (asset_name, bin_name, is_zip) = platform_asset()?;
    let archive_url = format!("{RELEASE_DOWNLOAD_BASE}/{latest_tag}/{asset_name}");
    let sha_url = format!("{archive_url}.sha256");

    status_line(
        false,
        "update",
        &format!("downloading {latest_tag} ({asset_name})..."),
    );
    let sha_bytes = download_bytes(&fetcher, &sha_url).await?;
    let expected_sha = parse_sha256_file(&String::from_utf8_lossy(&sha_bytes))?;
    let archive_bytes = download_bytes(&fetcher, &archive_url).await?;

    status_line(false, "update", "verifying SHA-256 checksum...");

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
    replace_executable(&exe_path, &new_binary)?;
    println!("Updated bs: v{current} -> {latest_tag}");
    Ok(())
}

fn normalize_tag(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('v') {
        trimmed.to_string()
    } else {
        format!("v{trimmed}")
    }
}

async fn fetch_latest_tag(fetcher: &BeastFetcher) -> Result<String> {
    let mut req = FetchRequest::get(LATEST_RELEASE_API);
    req.impersonate = ImpersonateProfile::None;
    req.stealthy_headers = false;
    req.solve_challenges = false;
    req.allow_fallbacks = false;
    req.headers.push((
        "Accept".to_string(),
        "application/vnd.github+json".to_string(),
    ));
    req.headers.push((
        "User-Agent".to_string(),
        format!("beast-search/{}", env!("CARGO_PKG_VERSION")),
    ));
    let resp = fetcher.fetch(req).await?;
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

async fn download_bytes(fetcher: &BeastFetcher, url: &str) -> Result<Vec<u8>> {
    let mut req = FetchRequest::get(url);
    req.impersonate = ImpersonateProfile::None;
    req.stealthy_headers = false;
    req.solve_challenges = false;
    req.allow_fallbacks = false;
    req.allow_binary = true;
    req.max_bytes = 64 * 1024 * 1024;
    req.timeout_ms = 60_000;
    let resp = fetcher.fetch(req).await?;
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
        let mut entry = entry_res?;
        let path = entry.path()?;
        if path.file_name().and_then(|n| n.to_str()) == Some(bin_name) {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            return Ok(buf);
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
        let mut file = zip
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
            let mut buf = Vec::new();
            file.read_to_end(&mut buf)?;
            return Ok(buf);
        }
    }
    Err(BeastError::Config(format!(
        "zip archive did not contain `{bin_name}`"
    )))
}

fn replace_executable(exe_path: &Path, new_bytes: &[u8]) -> Result<()> {
    let parent = exe_path
        .parent()
        .ok_or_else(|| BeastError::Config("cannot resolve executable directory".into()))?;
    let staging = parent.join(".bs-update.tmp");
    std::fs::write(&staging, new_bytes)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(&staging, exe_path)?;
    }

    #[cfg(windows)]
    {
        let backup: std::path::PathBuf = exe_path.with_extension("exe.old");
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(exe_path, &backup)?;
        if let Err(err) = std::fs::rename(&staging, exe_path) {
            let _ = std::fs::rename(&backup, exe_path);
            return Err(err.into());
        }
        let _ = std::fs::remove_file(&backup);
    }

    Ok(())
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
}
