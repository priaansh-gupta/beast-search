//! OS-native fast-path hooks:
//! - macOS: `mdfind`
//! - Linux: `plocate`
//! - Windows: NTFS volume / USN Journal probe (`fsutil`)
//!
//! When an OS fast-path tool is unavailable or unprivileged, callers fall back
//! cleanly to `.gitignore`-aware parallel traversal via `ignore`.

use crate::security::is_sensitive_path;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Active OS fast-path backend selected for a search root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FastPathBackend {
    /// macOS Spotlight (`mdfind`).
    Mdfind,
    /// Linux `plocate`.
    Plocate,
    /// Windows NTFS volume / USN Journal probe.
    Ntfs,
    /// Cross-platform `ignore` parallel walker fallback.
    WalkFallback,
}

/// Result of probing OS fast-path availability for a root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FastPathProbe {
    /// Selected or preferred backend for this OS.
    pub backend: FastPathBackend,
    /// Whether the OS fast path is immediately usable without fallback.
    pub available: bool,
    /// Diagnostic reason if fallback is required.
    pub reason: Option<String>,
}

/// Result of attempting OS fast-path path discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastPathOutcome {
    /// Backend that produced `paths`.
    pub backend: FastPathBackend,
    /// Non-sensitive paths returned by the fast path, if it succeeded.
    pub paths: Option<Vec<PathBuf>>,
    /// Diagnostic reason when falling back.
    pub fallback_reason: Option<String>,
}

/// Probe whether an OS fast-path hook is available for `root`.
#[must_use]
pub fn probe_fast_path(root: &Path) -> FastPathProbe {
    os_impl::probe(root)
}

/// Attempt to discover candidate file paths under `root` matching `query`
/// via the OS-native fast-path hook.
///
/// Always filters out sensitive paths before returning.
#[must_use]
pub fn try_fast_path_paths(root: &Path, query: &str, limit: usize) -> FastPathOutcome {
    let mut outcome = os_impl::query_paths(root, query, limit);
    if let Some(paths) = outcome.paths.as_mut() {
        paths.retain(|p| !is_sensitive_path(p));
    }
    outcome
}

/// Parse newline-delimited path output (used by `mdfind` and `plocate`),
/// restricting results to `root` and excluding sensitive paths.
#[must_use]
pub fn parse_line_paths(stdout: &str, root: &Path, limit: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        if path.starts_with(root) && !is_sensitive_path(&path) {
            out.push(path);
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

#[cfg(target_os = "macos")]
mod os_impl {
    use super::{FastPathBackend, FastPathOutcome, FastPathProbe, parse_line_paths};
    use std::path::Path;
    use std::process::Command;

    pub(super) fn probe(_root: &Path) -> FastPathProbe {
        let available = Command::new("mdfind")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success());
        FastPathProbe {
            backend: if available {
                FastPathBackend::Mdfind
            } else {
                FastPathBackend::WalkFallback
            },
            available,
            reason: (!available).then(|| "mdfind binary not available".to_string()),
        }
    }

    pub(super) fn query_paths(root: &Path, query: &str, limit: usize) -> FastPathOutcome {
        let trimmed = query.trim();
        if trimmed.is_empty() || limit == 0 {
            return FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some("empty query or zero limit".to_string()),
            };
        }

        match Command::new("mdfind")
            .arg("-onlyin")
            .arg(root)
            .arg(trimmed)
            .output()
        {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let paths = parse_line_paths(&stdout, root, limit);
                FastPathOutcome {
                    backend: FastPathBackend::Mdfind,
                    paths: Some(paths),
                    fallback_reason: None,
                }
            }
            Ok(out) => FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some(format!("mdfind exited with {}", out.status)),
            },
            Err(err) => FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some(err.to_string()),
            },
        }
    }
}

#[cfg(target_os = "linux")]
mod os_impl {
    use super::{FastPathBackend, FastPathOutcome, FastPathProbe, parse_line_paths};
    use std::path::Path;
    use std::process::Command;

    pub(super) fn probe(_root: &Path) -> FastPathProbe {
        let available = Command::new("plocate")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success());
        FastPathProbe {
            backend: if available {
                FastPathBackend::Plocate
            } else {
                FastPathBackend::WalkFallback
            },
            available,
            reason: (!available).then(|| "plocate binary not available".to_string()),
        }
    }

    pub(super) fn query_paths(root: &Path, query: &str, limit: usize) -> FastPathOutcome {
        let trimmed = query.trim();
        if trimmed.is_empty() || limit == 0 {
            return FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some("empty query or zero limit".to_string()),
            };
        }

        let limit_str = limit.to_string();
        match Command::new("plocate")
            .args(["-i", "--limit", &limit_str, trimmed])
            .output()
        {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let paths = parse_line_paths(&stdout, root, limit);
                FastPathOutcome {
                    backend: FastPathBackend::Plocate,
                    paths: Some(paths),
                    fallback_reason: None,
                }
            }
            Ok(out) => FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some(format!("plocate exited with {}", out.status)),
            },
            Err(err) => FastPathOutcome {
                backend: FastPathBackend::WalkFallback,
                paths: None,
                fallback_reason: Some(err.to_string()),
            },
        }
    }
}

/// Extract a Windows drive root (such as `C:\`) from `path` if present.
#[cfg(any(windows, test))]
#[must_use]
fn extract_drive_root(path: &Path) -> Option<PathBuf> {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let bytes = stripped.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        return Some(PathBuf::from(format!("{drive}:\\")));
    }
    None
}

/// Parse `fsutil fsinfo volumeinfo` and optional `fsutil usn queryjournal` output.
#[cfg(any(windows, test))]
#[must_use]
fn parse_ntfs_probe_output(
    volume_info_stdout: &str,
    usn_query_stdout: Option<&str>,
    usn_query_stderr: Option<&str>,
) -> FastPathProbe {
    let filesystem = volume_info_stdout
        .lines()
        .find_map(|line| {
            let (key, value) = line.trim().split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case("File System Name")
                .then(|| value.trim().to_string())
        })
        .unwrap_or_else(|| "Unknown".to_string());

    if !filesystem.eq_ignore_ascii_case("NTFS") {
        return FastPathProbe {
            backend: FastPathBackend::WalkFallback,
            available: false,
            reason: Some(format!("volume filesystem is '{filesystem}', not NTFS")),
        };
    }

    let usn_ok = usn_query_stdout
        .is_some_and(|out| out.contains("Usn Journal ID") || out.contains("Next Usn"));
    if usn_ok {
        return FastPathProbe {
            backend: FastPathBackend::Ntfs,
            available: true,
            reason: None,
        };
    }

    let reason = usn_query_stderr
        .filter(|s| !s.trim().is_empty())
        .or_else(|| usn_query_stdout.filter(|s| !s.trim().is_empty()))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "USN journal query did not report an active journal".to_string());

    FastPathProbe {
        backend: FastPathBackend::WalkFallback,
        available: false,
        reason: Some(reason),
    }
}

#[cfg(windows)]
mod os_impl {
    use super::{
        FastPathBackend, FastPathOutcome, FastPathProbe, extract_drive_root,
        parse_ntfs_probe_output,
    };
    use std::path::Path;
    use std::process::Command;

    pub(super) fn probe(root: &Path) -> FastPathProbe {
        let candidate = if root.is_absolute() {
            root.to_path_buf()
        } else {
            match std::env::current_dir() {
                Ok(cwd) => cwd.join(root),
                Err(err) => {
                    return FastPathProbe {
                        backend: FastPathBackend::WalkFallback,
                        available: false,
                        reason: Some(err.to_string()),
                    };
                }
            }
        };

        let Some(drive_root) = extract_drive_root(&candidate) else {
            return FastPathProbe {
                backend: FastPathBackend::WalkFallback,
                available: false,
                reason: Some(format!(
                    "could not determine Windows drive root for {}",
                    candidate.display()
                )),
            };
        };

        let drive_arg = drive_root.to_string_lossy();
        let drive_trimmed = drive_arg.trim_end_matches('\\');

        let vol_stdout = match Command::new("fsutil")
            .args(["fsinfo", "volumeinfo", drive_trimmed])
            .output()
        {
            Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
            Err(err) => {
                return FastPathProbe {
                    backend: FastPathBackend::WalkFallback,
                    available: false,
                    reason: Some(err.to_string()),
                };
            }
        };

        let (usn_stdout, usn_stderr) = match Command::new("fsutil")
            .args(["usn", "queryjournal", drive_trimmed])
            .output()
        {
            Ok(output) => (
                Some(String::from_utf8_lossy(&output.stdout).into_owned()),
                Some(String::from_utf8_lossy(&output.stderr).into_owned()),
            ),
            Err(err) => (None, Some(err.to_string())),
        };

        parse_ntfs_probe_output(&vol_stdout, usn_stdout.as_deref(), usn_stderr.as_deref())
    }

    pub(super) fn query_paths(root: &Path, _query: &str, _limit: usize) -> FastPathOutcome {
        let info = probe(root);
        let fallback_reason = if info.available {
            "safe NTFS adapter delegates full enumeration to parallel walker".to_string()
        } else {
            info.reason
                .unwrap_or_else(|| "NTFS fast path unavailable".to_string())
        };
        FastPathOutcome {
            backend: FastPathBackend::WalkFallback,
            paths: None,
            fallback_reason: Some(fallback_reason),
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod os_impl {
    use super::{FastPathBackend, FastPathOutcome, FastPathProbe};
    use std::path::Path;

    pub(super) fn probe(_root: &Path) -> FastPathProbe {
        FastPathProbe {
            backend: FastPathBackend::WalkFallback,
            available: false,
            reason: Some("no OS-specific fast-path hook for this platform".to_string()),
        }
    }

    pub(super) fn query_paths(_root: &Path, _query: &str, _limit: usize) -> FastPathOutcome {
        FastPathOutcome {
            backend: FastPathBackend::WalkFallback,
            paths: None,
            fallback_reason: Some("no OS-specific fast-path hook for this platform".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_line_paths_filters_root_and_sensitive_entries() {
        let root = Path::new("/workspace/repo");
        let stdout = "\
/workspace/repo/src/lib.rs
/workspace/repo/.git/HEAD
/workspace/repo/.env.local
/other/place/file.rs
/workspace/repo/README.md
";
        let paths = parse_line_paths(stdout, root, 10);
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/workspace/repo/src/lib.rs"),
                PathBuf::from("/workspace/repo/README.md"),
            ]
        );
    }

    #[test]
    fn ntfs_helpers_parse_drive_roots_and_probe_outputs() {
        assert_eq!(
            extract_drive_root(Path::new(r"c:\Users\dev\repo")),
            Some(PathBuf::from(r"C:\"))
        );
        assert_eq!(
            extract_drive_root(Path::new(r"\\?\D:\workspace\project")),
            Some(PathBuf::from(r"D:\"))
        );
        assert_eq!(extract_drive_root(Path::new("/usr/local/bin")), None);

        let ntfs_ok = parse_ntfs_probe_output(
            "Volume Name : Windows\r\nFile System Name : NTFS\r\n",
            Some("Usn Journal ID   : 0x01db\r\nNext Usn         : 0x100\r\n"),
            None,
        );
        assert_eq!(ntfs_ok.backend, FastPathBackend::Ntfs);
        assert!(ntfs_ok.available);

        let denied = parse_ntfs_probe_output(
            "File System Name : NTFS\n",
            None,
            Some("Error: Access is denied."),
        );
        assert_eq!(denied.backend, FastPathBackend::WalkFallback);
        assert!(!denied.available);
        assert_eq!(denied.reason.as_deref(), Some("Error: Access is denied."));

        let exfat = parse_ntfs_probe_output("File System Name : exFAT\n", None, None);
        assert_eq!(exfat.backend, FastPathBackend::WalkFallback);
        assert!(!exfat.available);
    }

    #[test]
    fn probe_fast_path_never_panics_on_current_platform() {
        let cwd = std::env::current_dir().unwrap();
        let probe = probe_fast_path(&cwd);
        // Either an OS fast-path or WalkFallback is reported cleanly.
        assert!(matches!(
            probe.backend,
            FastPathBackend::Mdfind
                | FastPathBackend::Plocate
                | FastPathBackend::Ntfs
                | FastPathBackend::WalkFallback
        ));
    }
}
