//! Read-only file intelligence: rich properties & magic-byte MIME spoof detection,
//! cross-platform drive enumeration, archive-as-folder listing, size-bucketed SHA-256
//! duplicate detection, pure-Rust threat/signature scanning, custom YARA-like rule loading,
//! optional AV scanner presence checks, and git status badge lookup.
//!
//! All operations in this module are strictly read-only by default.

use crate::error::{LocalError, Result};
use crate::security::is_sensitive_path;
use flate2::read::GzDecoder;
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Default maximum bytes to hash automatically during [`inspect_file_properties`] (64 MiB).
pub const DEFAULT_MAX_HASH_BYTES: u64 = 64 * 1024 * 1024;
/// Default maximum bytes read for quick-look UTF-8 text preview.
pub const DEFAULT_PREVIEW_BYTES: usize = 2048;
/// Default maximum archive entries listed by [`list_archive_entries`].
pub const DEFAULT_MAX_ARCHIVE_ENTRIES: usize = 5_000;
/// Default maximum bytes inspected for built-in and custom threat patterns (256 KiB).
pub const DEFAULT_MAX_SCAN_BYTES: usize = 256 * 1024;
/// Default maximum number of files scanned during duplicate detection.
pub const DEFAULT_MAX_DUPLICATE_FILES: usize = 50_000;
/// Default maximum single file size hashed during duplicate detection (512 MiB).
pub const DEFAULT_MAX_DUPLICATE_FILE_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum size of a single custom rule file loaded from disk (512 KiB).
const MAX_RULE_FILE_BYTES: u64 = 512 * 1024;
/// Maximum number of custom rules loaded from a directory.
const MAX_CUSTOM_RULES: usize = 256;
/// Maximum number of directory entries scanned when loading custom rules.
const MAX_RULE_DIR_ENTRIES: usize = 512;
/// Maximum decompressed bytes read when listing a `.tar.gz`/`.tgz` archive (64 MiB).
pub const MAX_TAR_GZ_DECOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;
/// Streaming I/O buffer size (64 KiB).
const STREAM_BUF_SIZE: usize = 64 * 1024;

// ---------------------------------------------------------------------------
// 1. Rich File Properties & Magic-Byte Spoof Detection
// ---------------------------------------------------------------------------

/// Options for [`inspect_file_properties`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilePropertiesOptions {
    /// Compute streaming SHA-256 hex digest when within `max_hash_bytes`.
    pub compute_sha256: bool,
    /// Skip hashing files larger than this byte threshold.
    pub max_hash_bytes: u64,
    /// Maximum UTF-8 bytes to include in `text_preview` (`0` disables preview).
    pub preview_bytes: usize,
}

impl Default for FilePropertiesOptions {
    fn default() -> Self {
        Self {
            compute_sha256: true,
            max_hash_bytes: DEFAULT_MAX_HASH_BYTES,
            preview_bytes: DEFAULT_PREVIEW_BYTES,
        }
    }
}

/// Timestamp represented as both Unix epoch seconds and UTC ISO-8601 string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTimestamp {
    /// Whole seconds since `1970-01-01T00:00:00Z`.
    pub unix_secs: u64,
    /// RFC-3339 / ISO-8601 UTC string (e.g. `2026-12-22T13:00:00Z`).
    pub iso8601: String,
}

/// Platform-normalized file permission and type flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFlags {
    pub readonly: bool,
    pub executable: bool,
    pub hidden: bool,
    pub is_dir: bool,
    pub is_file: bool,
    pub is_symlink: bool,
}

/// Result of pure-Rust magic-byte signature matching against a file header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicDetection {
    /// Canonical MIME type inferred from header bytes.
    pub mime: String,
    /// Human-readable format label (e.g. `PE/MZ`, `ELF`, `PDF`, `PNG`).
    pub format: String,
    /// Lowercase file extensions normally associated with this format.
    pub expected_extensions: Vec<String>,
    /// True for executable/binary code formats (PE, ELF, Mach-O, WASM).
    pub is_executable_format: bool,
}

/// Rich read-only metadata and content inspection snapshot for a single file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileProperties {
    pub path: PathBuf,
    pub file_name: String,
    pub extension: Option<String>,
    pub size_bytes: u64,
    pub created: Option<FileTimestamp>,
    pub modified: Option<FileTimestamp>,
    pub accessed: Option<FileTimestamp>,
    pub flags: FileFlags,
    pub detected_magic: Option<MagicDetection>,
    pub spoofed_extension: bool,
    pub spoof_reason: Option<String>,
    pub sha256: Option<String>,
    pub sha256_skipped_reason: Option<String>,
    pub text_preview: Option<String>,
}

/// Inspect file metadata, timestamps, flags, magic-byte MIME spoof detection,
/// optional streaming SHA-256 digest, and bounded UTF-8 text preview.
pub fn inspect_file_properties(
    path: &Path,
    options: &FilePropertiesOptions,
) -> Result<FileProperties> {
    if is_sensitive_path(path) {
        return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
    }
    let symlink_meta = fs::symlink_metadata(path)?;
    let meta = fs::metadata(path).unwrap_or_else(|_| symlink_meta.clone());

    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| !e.is_empty());

    let flags = FileFlags {
        readonly: meta.permissions().readonly(),
        executable: is_executable_flag(path, &meta),
        hidden: is_hidden_flag(path, &meta),
        is_dir: meta.is_dir(),
        is_file: meta.is_file(),
        is_symlink: symlink_meta.file_type().is_symlink(),
    };

    let created = meta.created().ok().and_then(system_time_to_timestamp);
    let modified = meta.modified().ok().and_then(system_time_to_timestamp);
    let accessed = meta.accessed().ok().and_then(system_time_to_timestamp);

    let mut detected_magic = None;
    let mut spoofed_extension = false;
    let mut spoof_reason = None;
    let mut sha256 = None;
    let mut sha256_skipped_reason = None;
    let mut text_preview = None;

    if meta.is_file() {
        let mut header = [0u8; 64];
        let mut header_len = 0usize;
        if let Ok(mut f) = File::open(path) {
            header_len = f.read(&mut header).unwrap_or(0);
        }
        detected_magic = detect_magic_bytes(&header[..header_len]);
        if let Some(ref magic) = detected_magic
            && let Some(reason) = check_extension_spoof(extension.as_deref(), magic)
        {
            spoofed_extension = true;
            spoof_reason = Some(reason);
        }

        if options.compute_sha256 {
            if meta.len() <= options.max_hash_bytes {
                sha256 = Some(sha256_file_hex(path)?);
            } else {
                sha256_skipped_reason = Some(format!(
                    "file size {} bytes exceeds max_hash_bytes ({} bytes)",
                    meta.len(),
                    options.max_hash_bytes
                ));
            }
        } else {
            sha256_skipped_reason = Some("sha256 disabled by options".to_string());
        }

        if options.preview_bytes > 0 {
            text_preview = read_bounded_utf8_preview(path, options.preview_bytes);
        }
    }

    Ok(FileProperties {
        path: path.to_path_buf(),
        file_name,
        extension,
        size_bytes: meta.len(),
        created,
        modified,
        accessed,
        flags,
        detected_magic,
        spoofed_extension,
        spoof_reason,
        sha256,
        sha256_skipped_reason,
        text_preview,
    })
}

/// Detect file format and MIME type from leading magic bytes.
#[must_use]
pub fn detect_magic_bytes(header: &[u8]) -> Option<MagicDetection> {
    let mk = |mime: &str, format: &str, exts: &[&str], exec: bool| MagicDetection {
        mime: mime.to_string(),
        format: format.to_string(),
        expected_extensions: exts.iter().map(|s| (*s).to_string()).collect(),
        is_executable_format: exec,
    };

    if header.starts_with(b"\x7fELF") {
        return Some(mk(
            "application/x-elf",
            "ELF",
            &["elf", "so", "bin", "o", "out"],
            true,
        ));
    }
    if header.starts_with(b"MZ") {
        return Some(mk(
            "application/vnd.microsoft.portable-executable",
            "PE/MZ",
            &["exe", "dll", "sys", "scr", "ocx", "efi", "drv", "cpl"],
            true,
        ));
    }
    if header.len() >= 4 {
        let m = &header[..4];
        if matches!(
            m,
            b"\xfe\xed\xfa\xce"
                | b"\xfe\xed\xfa\xcf"
                | b"\xce\xfa\xed\xfe"
                | b"\xcf\xfa\xed\xfe"
                | b"\xca\xfe\xba\xbe"
                | b"\xbe\xba\xfe\xca"
        ) {
            return Some(mk(
                "application/x-mach-binary",
                "Mach-O",
                &["macho", "dylib", "bundle", "o", "bin", "app"],
                true,
            ));
        }
    }
    if header.starts_with(b"\x00asm") {
        return Some(mk("application/wasm", "WASM", &["wasm"], true));
    }
    if header.starts_with(b"%PDF-") {
        return Some(mk("application/pdf", "PDF", &["pdf"], false));
    }
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(mk("image/png", "PNG", &["png"], false));
    }
    if header.starts_with(b"\xff\xd8\xff") {
        return Some(mk(
            "image/jpeg",
            "JPEG",
            &["jpg", "jpeg", "jpe", "jfif"],
            false,
        ));
    }
    if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        return Some(mk("image/gif", "GIF", &["gif"], false));
    }
    if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return Some(mk("image/webp", "WebP", &["webp"], false));
    }
    if header.starts_with(b"PK\x03\x04")
        || header.starts_with(b"PK\x05\x06")
        || header.starts_with(b"PK\x07\x08")
    {
        return Some(mk(
            "application/zip",
            "ZIP",
            &[
                "zip", "jar", "war", "ear", "whl", "apk", "ipa", "epub", "docx", "xlsx", "pptx",
                "odt", "ods", "odp", "vsix", "nupkg", "xpi",
            ],
            false,
        ));
    }
    if header.starts_with(b"\x1f\x8b") {
        return Some(mk(
            "application/gzip",
            "GZIP",
            &["gz", "tgz", "svgz"],
            false,
        ));
    }
    if header.starts_with(b"Rar!\x1a\x07") {
        return Some(mk("application/vnd.rar", "RAR", &["rar", "cbr"], false));
    }
    if header.starts_with(b"7z\xbc\xaf\x27\x1c") {
        return Some(mk(
            "application/x-7z-compressed",
            "7z",
            &["7z", "cb7"],
            false,
        ));
    }
    if header.starts_with(b"SQLite format 3\0") {
        return Some(mk(
            "application/vnd.sqlite3",
            "SQLite",
            &["sqlite", "sqlite3", "db", "db3", "s3db"],
            false,
        ));
    }

    // Textual XML / SVG detection (allowing optional UTF-8 BOM and leading ASCII whitespace).
    let trimmed = header
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(header)
        .iter()
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(16)
        .collect::<Vec<u8>>();
    let lower = trimmed
        .iter()
        .map(u8::to_ascii_lowercase)
        .collect::<Vec<u8>>();
    if lower.starts_with(b"<svg") {
        return Some(mk("image/svg+xml", "SVG", &["svg", "xml"], false));
    }
    if lower.starts_with(b"<?xml") {
        return Some(mk(
            "application/xml",
            "XML",
            &[
                "xml", "svg", "xhtml", "rss", "atom", "plist", "csproj", "xaml", "kml", "gpx",
                "html", "htm", "xsl", "xslt", "xsd",
            ],
            false,
        ));
    }

    None
}

/// Compare lowercase file extension against detected magic signature.
/// Returns a human-readable spoof reason when mismatched.
#[must_use]
pub fn check_extension_spoof(ext: Option<&str>, magic: &MagicDetection) -> Option<String> {
    let ext = ext?;
    let lower = ext.trim_start_matches('.').to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if magic.expected_extensions.iter().any(|e| e == &lower) {
        return None;
    }
    // Allow `.bin` or `.dat` only when not claiming a specific non-binary extension.
    if matches!(lower.as_str(), "bin" | "dat") {
        return None;
    }
    Some(format!(
        "header matches {} ({}) but file extension is '.{lower}'",
        magic.format, magic.mime
    ))
}

/// Compute lowercase hex SHA-256 digest of a file via streaming reads.
pub fn sha256_file_hex(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; STREAM_BUF_SIZE];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(bytes_to_lower_hex(&hasher.finalize()))
}

/// Read up to `max_bytes` from `path` as a UTF-8 preview.
/// Returns `None` if the sample appears binary (contains NUL bytes).
#[must_use]
pub fn read_bounded_utf8_preview(path: &Path, max_bytes: usize) -> Option<String> {
    if max_bytes == 0 {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; max_bytes];
    let n = file.read(&mut buf).ok()?;
    if n == 0 {
        return Some(String::new());
    }
    buf.truncate(n);
    if buf.contains(&0) {
        return None;
    }
    let lossy = String::from_utf8_lossy(&buf);
    Some(truncate_utf8_str(&lossy, max_bytes).to_string())
}

// ---------------------------------------------------------------------------
// 2. Multi-Drive Enumeration
// ---------------------------------------------------------------------------

/// Mounted drive or volume root discovered on the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveInfo {
    pub path: PathBuf,
    pub label: Option<String>,
    pub kind: String,
}

/// Enumerate mounted drive/volume roots in a cross-platform read-only way.
///
/// - Windows: probes `A:\`..`Z:\` existing roots.
/// - macOS: `/` and entries under `/Volumes/*`.
/// - Linux/other Unix: `/`, entries under `/mnt/*` and `/media/*`.
#[must_use]
pub fn list_mounted_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();

    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let root = PathBuf::from(format!("{}:\\", letter as char));
            if fs::metadata(&root).is_ok() {
                drives.push(DriveInfo {
                    path: root,
                    label: Some(format!("{}:", letter as char)),
                    kind: "drive".to_string(),
                });
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        drives.push(DriveInfo {
            path: PathBuf::from("/"),
            label: Some("/".to_string()),
            kind: "root".to_string(),
        });
        push_mount_children(Path::new("/Volumes"), "volume", &mut drives);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        drives.push(DriveInfo {
            path: PathBuf::from("/"),
            label: Some("/".to_string()),
            kind: "root".to_string(),
        });
        push_mount_children(Path::new("/mnt"), "mount", &mut drives);
        push_mount_children(Path::new("/media"), "media", &mut drives);
    }

    drives
}

#[cfg(unix)]
fn push_mount_children(base: &Path, kind: &str, out: &mut Vec<DriveInfo>) {
    let Ok(rd) = fs::read_dir(base) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let label = entry.file_name().to_string_lossy().into_owned();
            out.push(DriveInfo {
                path,
                label: Some(label),
                kind: kind.to_string(),
            });
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Archive-as-Folder Read-Only Listing
// ---------------------------------------------------------------------------

/// Supported archive formats for read-only metadata listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveFormat {
    Zip,
    Tar,
    TarGz,
}

/// Single entry inside an archive listing (never extracted to disk).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub name: String,
    pub size_bytes: u64,
    pub compressed_size_bytes: Option<u64>,
    pub is_dir: bool,
    pub suspicious_path: bool,
    pub suspicious_reasons: Vec<String>,
}

/// Read-only listing result returned by [`list_archive_entries`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveListing {
    pub path: PathBuf,
    pub format: ArchiveFormat,
    pub entries: Vec<ArchiveEntry>,
    pub total_entries_seen: usize,
    pub truncated: bool,
    pub suspicious_entry_count: usize,
}

/// List archive entries (`zip`, `tar`, `tar.gz`/`tgz`) **without extracting anything to disk**.
///
/// Caps returned entries at `max_entries` (pass `DEFAULT_MAX_ARCHIVE_ENTRIES` for the default 5,000 cap).
pub fn list_archive_entries(path: &Path, max_entries: usize) -> Result<ArchiveListing> {
    let cap = if max_entries == 0 {
        DEFAULT_MAX_ARCHIVE_ENTRIES
    } else {
        max_entries
    };
    let format = detect_archive_format(path)?;
    match format {
        ArchiveFormat::Zip => list_zip_entries(path, cap),
        ArchiveFormat::Tar => list_tar_entries(path, cap, false),
        ArchiveFormat::TarGz => list_tar_entries(path, cap, true),
    }
}

fn detect_archive_format(path: &Path) -> Result<ArchiveFormat> {
    let mut header = [0u8; 8];
    let n = File::open(path)?.read(&mut header).unwrap_or(0);
    let h = &header[..n];
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") || h.starts_with(b"PK\x07\x08")
    {
        return Ok(ArchiveFormat::Zip);
    }
    if h.starts_with(b"\x1f\x8b") {
        return Ok(ArchiveFormat::TarGz);
    }

    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        return Ok(ArchiveFormat::TarGz);
    }
    if name.ends_with(".tar") {
        return Ok(ArchiveFormat::Tar);
    }
    if matches!(
        path.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref(),
        Some("zip" | "jar" | "whl" | "docx" | "xlsx" | "pptx" | "epub" | "apk" | "vsix")
    ) {
        return Ok(ArchiveFormat::Zip);
    }

    Err(LocalError::IndexError(format!(
        "unsupported archive format: {}",
        path.display()
    )))
}

fn list_zip_entries(path: &Path, max_entries: usize) -> Result<ArchiveListing> {
    let file = File::open(path)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| LocalError::IndexError(format!("invalid zip archive: {e}")))?;

    let total_entries_seen = archive.len();
    let truncated = total_entries_seen > max_entries;
    let to_read = total_entries_seen.min(max_entries);

    let mut entries = Vec::with_capacity(to_read);
    let mut suspicious_entry_count = 0usize;

    for idx in 0..to_read {
        let entry = archive
            .by_index_raw(idx)
            .map_err(|e| LocalError::IndexError(format!("zip entry error at {idx}: {e}")))?;
        let name = entry
            .name()
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(entry.name_raw()).into_owned());
        let suspicious_reasons = check_suspicious_archive_path(&name);
        let suspicious_path = !suspicious_reasons.is_empty();
        if suspicious_path {
            suspicious_entry_count += 1;
        }
        entries.push(ArchiveEntry {
            name,
            size_bytes: entry.size(),
            compressed_size_bytes: Some(entry.compressed_size()),
            is_dir: entry.is_dir(),
            suspicious_path,
            suspicious_reasons,
        });
    }

    Ok(ArchiveListing {
        path: path.to_path_buf(),
        format: ArchiveFormat::Zip,
        entries,
        total_entries_seen,
        truncated,
        suspicious_entry_count,
    })
}

fn list_tar_entries(path: &Path, max_entries: usize, gzipped: bool) -> Result<ArchiveListing> {
    list_tar_entries_with_limit(path, max_entries, gzipped, MAX_TAR_GZ_DECOMPRESSED_BYTES)
}

struct LimitedReader<R> {
    inner: R,
    remaining: u64,
    hit_limit: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl<R: Read> Read for LimitedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            let mut probe = [0u8; 1];
            match self.inner.read(&mut probe) {
                Ok(0) => return Ok(0),
                Ok(_) => {
                    self.hit_limit
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    return Ok(0);
                }
                Err(e) => return Err(e),
            }
        }
        let max_len = buf.len().min(self.remaining as usize);
        let n = self.inner.read(&mut buf[..max_len])?;
        self.remaining = self.remaining.saturating_sub(n as u64);
        Ok(n)
    }
}

fn list_tar_entries_with_limit(
    path: &Path,
    max_entries: usize,
    gzipped: bool,
    max_decompressed_bytes: u64,
) -> Result<ArchiveListing> {
    let file = File::open(path)?;
    let hit_limit = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reader: Box<dyn Read> = if gzipped {
        Box::new(LimitedReader {
            inner: GzDecoder::new(BufReader::new(file)),
            remaining: max_decompressed_bytes,
            hit_limit: std::sync::Arc::clone(&hit_limit),
        })
    } else {
        Box::new(BufReader::new(file))
    };
    let mut archive = tar::Archive::new(reader);

    let mut entries = Vec::new();
    let mut total_entries_seen = 0usize;
    let mut truncated = false;
    let mut suspicious_entry_count = 0usize;

    let tar_entries = archive
        .entries()
        .map_err(|e| LocalError::IndexError(format!("invalid tar archive: {e}")))?;

    for entry_res in tar_entries {
        if hit_limit.load(std::sync::atomic::Ordering::Relaxed) {
            truncated = true;
            break;
        }
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                if hit_limit.load(std::sync::atomic::Ordering::Relaxed) {
                    truncated = true;
                    break;
                }
                return Err(LocalError::IndexError(format!("tar entry error: {e}")));
            }
        };
        total_entries_seen += 1;
        if entries.len() >= max_entries {
            truncated = true;
            break;
        }
        let header = entry.header();
        let name = entry.path_bytes().iter().copied().collect::<Vec<u8>>();
        let name_str = String::from_utf8_lossy(&name).into_owned();
        let size_bytes = header.size().unwrap_or(0);
        let is_dir = header.entry_type().is_dir();

        let suspicious_reasons = check_suspicious_archive_path(&name_str);
        let suspicious_path = !suspicious_reasons.is_empty();
        if suspicious_path {
            suspicious_entry_count += 1;
        }
        entries.push(ArchiveEntry {
            name: name_str,
            size_bytes,
            compressed_size_bytes: None,
            is_dir,
            suspicious_path,
            suspicious_reasons,
        });
    }

    if hit_limit.load(std::sync::atomic::Ordering::Relaxed) {
        truncated = true;
    }

    Ok(ArchiveListing {
        path: path.to_path_buf(),
        format: if gzipped {
            ArchiveFormat::TarGz
        } else {
            ArchiveFormat::Tar
        },
        entries,
        total_entries_seen,
        truncated,
        suspicious_entry_count,
    })
}

/// Detect zip-slip / tar-slip path hazards inside an archive entry name.
#[must_use]
pub fn check_suspicious_archive_path(name: &str) -> Vec<String> {
    let mut reasons = Vec::new();
    if name.contains('\0') {
        reasons.push("null_byte".to_string());
    }
    if name.starts_with('/') || name.starts_with('\\') {
        reasons.push("absolute_path".to_string());
    } else if name.len() >= 2
        && name.as_bytes()[0].is_ascii_alphabetic()
        && name.as_bytes()[1] == b':'
    {
        reasons.push("windows_drive_prefix".to_string());
    }
    if name.split(['/', '\\']).any(|seg| seg == "..") {
        reasons.push("parent_traversal".to_string());
    }
    reasons
}

// ---------------------------------------------------------------------------
// 4. Size-Bucketed SHA-256 Duplicate File Finder
// ---------------------------------------------------------------------------

/// Options for [`find_duplicates`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateOptions {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub min_file_bytes: u64,
    pub include_hidden: bool,
}

impl Default for DuplicateOptions {
    fn default() -> Self {
        Self {
            max_files: DEFAULT_MAX_DUPLICATE_FILES,
            max_file_bytes: DEFAULT_MAX_DUPLICATE_FILE_BYTES,
            min_file_bytes: 1,
            include_hidden: false,
        }
    }
}

/// A group of byte-identical files sharing the same size and SHA-256 digest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size_bytes: u64,
    pub wasted_bytes: u64,
    pub paths: Vec<PathBuf>,
}

/// Summary returned by [`find_duplicates`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DuplicateReport {
    pub scanned_files: usize,
    pub hashed_files: usize,
    pub skipped_files: usize,
    pub duplicate_groups: Vec<DuplicateGroup>,
    pub total_wasted_bytes: u64,
}

/// Find exact duplicate files across `roots` using size bucketing first, then
/// streaming SHA-256 only on size collisions. Strictly read-only.
pub fn find_duplicates(roots: &[PathBuf], options: &DuplicateOptions) -> Result<DuplicateReport> {
    let mut size_buckets: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned_files = 0usize;
    let mut skipped_files = 0usize;

    for root in roots {
        if scanned_files >= options.max_files {
            break;
        }
        if !root.is_dir() {
            return Err(LocalError::InvalidRoot(root.clone()));
        }
        let mut builder = WalkBuilder::new(root);
        builder.hidden(!options.include_hidden);
        builder.follow_links(false);

        for entry in builder.build().flatten() {
            if scanned_files >= options.max_files {
                break;
            }
            let path = entry.path();
            if is_sensitive_path(path) {
                skipped_files += 1;
                continue;
            }
            let Ok(ft) = entry.file_type().ok_or(()) else {
                continue;
            };
            if !ft.is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                skipped_files += 1;
                continue;
            };
            let len = meta.len();
            if len < options.min_file_bytes || len > options.max_file_bytes {
                skipped_files += 1;
                continue;
            }
            scanned_files += 1;
            size_buckets
                .entry(len)
                .or_default()
                .push(path.to_path_buf());
        }
    }

    let mut hashed_files = 0usize;
    let mut duplicate_groups = Vec::new();
    let mut total_wasted_bytes = 0u64;

    for (size_bytes, paths) in size_buckets {
        if paths.len() < 2 {
            continue;
        }
        let mut hash_buckets: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in paths {
            match sha256_file_hex(&p) {
                Ok(digest) => {
                    hashed_files += 1;
                    hash_buckets.entry(digest).or_default().push(p);
                }
                Err(_) => {
                    skipped_files += 1;
                }
            }
        }
        for (sha256, mut dup_paths) in hash_buckets {
            if dup_paths.len() < 2 {
                continue;
            }
            dup_paths.sort();
            let wasted_bytes = size_bytes.saturating_mul((dup_paths.len() - 1) as u64);
            total_wasted_bytes = total_wasted_bytes.saturating_add(wasted_bytes);
            duplicate_groups.push(DuplicateGroup {
                sha256,
                size_bytes,
                wasted_bytes,
                paths: dup_paths,
            });
        }
    }

    duplicate_groups.sort_by(|a, b| {
        b.wasted_bytes
            .cmp(&a.wasted_bytes)
            .then_with(|| a.sha256.cmp(&b.sha256))
    });

    Ok(DuplicateReport {
        scanned_files,
        hashed_files,
        skipped_files,
        duplicate_groups,
        total_wasted_bytes,
    })
}

// ---------------------------------------------------------------------------
// 5. Threat & Signature Scan + Custom YARA-like Rules + AV Presence + Git Badge
// ---------------------------------------------------------------------------

/// Severity level for a threat finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreatSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// Individual finding produced by [`scan_file_threats`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatFinding {
    pub rule_id: String,
    pub severity: ThreatSeverity,
    pub category: String,
    pub description: String,
    pub evidence: Option<String>,
}

/// Optional locally installed AV scanner detected via read-only path check.
/// Never auto-executed and never uploads file contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableAvScanner {
    pub name: String,
    pub executable: PathBuf,
    pub read_only_check: bool,
}

/// Simple parsed YARA-like rule pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulePattern {
    Text { needle: Vec<u8>, nocase: bool },
    Hex { bytes: Vec<Option<u8>> },
}

/// Minimal pure-Rust YARA-like rule loaded from `sources/yara/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRule {
    pub name: String,
    pub patterns: Vec<RulePattern>,
    pub require_all: bool,
}

/// Options for [`scan_file_threats`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatScanOptions {
    pub max_scan_bytes: usize,
    pub compute_sha256: bool,
    pub max_hash_bytes: u64,
    /// Optional directory containing custom YARA-like `*.yar` / `*.yara` / `*.rule` files.
    pub custom_rules_dir: Option<PathBuf>,
    /// Detect presence of optional local AV scanners (`clamscan`, `MpCmdRun.exe`).
    pub check_external_scanners: bool,
}

impl Default for ThreatScanOptions {
    fn default() -> Self {
        Self {
            max_scan_bytes: DEFAULT_MAX_SCAN_BYTES,
            compute_sha256: true,
            max_hash_bytes: DEFAULT_MAX_HASH_BYTES,
            custom_rules_dir: None,
            check_external_scanners: true,
        }
    }
}

/// Result of [`scan_file_threats`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatScanReport {
    pub path: PathBuf,
    pub sha256: Option<String>,
    pub detected_magic: Option<MagicDetection>,
    pub spoofed_extension: bool,
    pub double_extension: bool,
    pub findings: Vec<ThreatFinding>,
    pub clean: bool,
    pub custom_rules_loaded: usize,
    pub external_scanners_available: Vec<AvailableAvScanner>,
}

const EICAR_SIGNATURE: &[u8] =
    b"X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*";

const DOUBLE_EXT_BAIT: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "jpg", "jpeg", "png", "gif", "txt", "csv",
    "zip", "rar", "mp3", "mp4", "md", "rtf",
];

const DOUBLE_EXT_EXEC: &[&str] = &[
    "exe", "scr", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "msi",
    "pif", "com", "cpl", "lnk", "dll", "sh",
];

/// Perform a strictly read-only pure-Rust threat & signature scan on `path`.
pub fn scan_file_threats(path: &Path, options: &ThreatScanOptions) -> Result<ThreatScanReport> {
    if is_sensitive_path(path) {
        return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
    }
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(LocalError::InvalidRoot(path.to_path_buf()));
    }

    let mut findings = Vec::new();
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| !e.is_empty());

    // Read bounded prefix for magic detection & pattern scanning.
    let read_len = (meta.len().min(options.max_scan_bytes as u64)) as usize;
    let mut sample = vec![0u8; read_len];
    let n = File::open(path)?.read(&mut sample).unwrap_or(0);
    sample.truncate(n);

    let header = &sample[..sample.len().min(64)];
    let detected_magic = detect_magic_bytes(header);

    // Check 1: Magic-byte MIME spoof detection
    let mut spoofed_extension = false;
    if let Some(ref magic) = detected_magic
        && let Some(reason) = check_extension_spoof(extension.as_deref(), magic)
    {
        spoofed_extension = true;
        findings.push(ThreatFinding {
            rule_id: "magic_extension_spoof".to_string(),
            severity: if magic.is_executable_format {
                ThreatSeverity::Critical
            } else {
                ThreatSeverity::High
            },
            category: "spoofing".to_string(),
            description: format!("Extension mismatch: {reason}"),
            evidence: Some(magic.format.clone()),
        });
    }

    // Check 2: Double-extension disguise (e.g. `invoice.pdf.exe`)
    let double_extension = detect_double_extension(&file_name);
    if double_extension {
        findings.push(ThreatFinding {
            rule_id: "double_extension_trick".to_string(),
            severity: ThreatSeverity::High,
            category: "spoofing".to_string(),
            description: format!("Suspicious double extension filename: '{file_name}'"),
            evidence: Some(file_name.clone()),
        });
    }

    // Check 3: Built-in pure-Rust signatures
    run_builtin_signatures(&sample, &mut findings);

    // Check 4: Optional custom YARA-like rules from user directory
    let custom_rules = options
        .custom_rules_dir
        .as_deref()
        .map(load_custom_rules_from_dir)
        .unwrap_or_default();
    let custom_rules_loaded = custom_rules.len();
    for rule in &custom_rules {
        if rule_matches(rule, &sample) {
            findings.push(ThreatFinding {
                rule_id: format!("custom:{}", rule.name),
                severity: ThreatSeverity::High,
                category: "custom_rule".to_string(),
                description: format!("Matched custom rule '{}'", rule.name),
                evidence: None,
            });
        }
    }

    let sha256 = if options.compute_sha256 && meta.len() <= options.max_hash_bytes {
        Some(sha256_file_hex(path)?)
    } else {
        None
    };

    let external_scanners_available = if options.check_external_scanners {
        detect_available_av_scanners()
    } else {
        Vec::new()
    };

    let clean = findings.is_empty();
    Ok(ThreatScanReport {
        path: path.to_path_buf(),
        sha256,
        detected_magic,
        spoofed_extension,
        double_extension,
        findings,
        clean,
        custom_rules_loaded,
        external_scanners_available,
    })
}

fn detect_double_extension(file_name: &str) -> bool {
    let parts: Vec<&str> = file_name.split('.').collect();
    if parts.len() < 3 {
        return false;
    }
    let last = parts[parts.len() - 1].to_ascii_lowercase();
    let prev = parts[parts.len() - 2].to_ascii_lowercase();
    DOUBLE_EXT_EXEC.contains(&last.as_str()) && DOUBLE_EXT_BAIT.contains(&prev.as_str())
}

fn run_builtin_signatures(sample: &[u8], findings: &mut Vec<ThreatFinding>) {
    if contains_bytes(sample, EICAR_SIGNATURE) {
        findings.push(ThreatFinding {
            rule_id: "eicar_test_signature".to_string(),
            severity: ThreatSeverity::Critical,
            category: "signature".to_string(),
            description: "Matched EICAR standard antivirus test signature".to_string(),
            evidence: Some("EICAR-STANDARD-ANTIVIRUS-TEST-FILE".to_string()),
        });
    }

    let lower: Vec<u8> = sample.iter().map(u8::to_ascii_lowercase).collect();

    if contains_bytes(&lower, b"powershell")
        && (contains_bytes(&lower, b"-enc ")
            || contains_bytes(&lower, b"-encodedcommand")
            || contains_bytes(&lower, b"downloadstring")
            || contains_bytes(&lower, b"iex("))
    {
        findings.push(ThreatFinding {
            rule_id: "suspicious_powershell_cradle".to_string(),
            severity: ThreatSeverity::High,
            category: "script".to_string(),
            description: "PowerShell encoded command or download-and-execute pattern detected"
                .to_string(),
            evidence: Some("powershell".to_string()),
        });
    }

    if (contains_bytes(&lower, b"curl ") || contains_bytes(&lower, b"wget "))
        && (contains_bytes(&lower, b"| sh")
            || contains_bytes(&lower, b"|sh")
            || contains_bytes(&lower, b"| bash")
            || contains_bytes(&lower, b"|bash"))
    {
        findings.push(ThreatFinding {
            rule_id: "shell_pipe_to_interpreter".to_string(),
            severity: ThreatSeverity::Medium,
            category: "script".to_string(),
            description: "Remote download piped directly into shell interpreter".to_string(),
            evidence: Some("curl/wget | sh".to_string()),
        });
    }

    if contains_bytes(&lower, b"wscript.shell")
        || contains_bytes(&lower, b"createobject(\"wscript")
        || (contains_bytes(&lower, b"autoopen") && contains_bytes(&lower, b"shell("))
    {
        findings.push(ThreatFinding {
            rule_id: "suspicious_script_host_macro".to_string(),
            severity: ThreatSeverity::High,
            category: "macro".to_string(),
            description: "Suspicious Windows Script Host or Office AutoOpen macro marker detected"
                .to_string(),
            evidence: None,
        });
    }

    if contains_bytes(sample, b"VirtualAlloc")
        && (contains_bytes(sample, b"WriteProcessMemory")
            || contains_bytes(sample, b"CreateRemoteThread"))
    {
        findings.push(ThreatFinding {
            rule_id: "pe_process_injection_api".to_string(),
            severity: ThreatSeverity::High,
            category: "binary_heuristic".to_string(),
            description: "PE contains process injection API strings (VirtualAlloc + WriteProcessMemory/CreateRemoteThread)".to_string(),
            evidence: Some("VirtualAlloc".to_string()),
        });
    }

    if contains_bytes(&lower, b"ld_preload") && contains_bytes(&lower, b"/dev/tcp/") {
        findings.push(ThreatFinding {
            rule_id: "elf_preload_reverse_shell".to_string(),
            severity: ThreatSeverity::High,
            category: "binary_heuristic".to_string(),
            description: "ELF/script combines LD_PRELOAD with /dev/tcp/ reverse shell indicator"
                .to_string(),
            evidence: Some("LD_PRELOAD + /dev/tcp/".to_string()),
        });
    }

    if contains_bytes(&lower, b"eval(atob(") {
        findings.push(ThreatFinding {
            rule_id: "js_eval_atob_obfuscation".to_string(),
            severity: ThreatSeverity::Medium,
            category: "script".to_string(),
            description: "Obfuscated JavaScript eval(atob(...)) execution pattern detected"
                .to_string(),
            evidence: Some("eval(atob(".to_string()),
        });
    }
}

/// Load simple YARA-like keyword/hex rules from `dir` (e.g. `sources/yara/`).
#[must_use]
pub fn load_custom_rules_from_dir(dir: &Path) -> Vec<CustomRule> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut rules = Vec::new();
    for entry in rd.flatten().take(MAX_RULE_DIR_ENTRIES) {
        if rules.len() >= MAX_CUSTOM_RULES {
            break;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "yar" | "yara" | "rule") {
            continue;
        }
        if meta.len() > MAX_RULE_FILE_BYTES {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for rule in parse_yara_like_rules(&text) {
            rules.push(rule);
            if rules.len() >= MAX_CUSTOM_RULES {
                break;
            }
        }
    }
    rules
}

/// Parse a lightweight subset of YARA-like rules supporting text strings
/// (`$a = "keyword" [nocase]`), hex patterns (`$b = { 4D 5A ?? 00 }`), and
/// `any of them` / `all of them` conditions.
#[must_use]
pub fn parse_yara_like_rules(source: &str) -> Vec<CustomRule> {
    let mut rules = Vec::new();
    let mut rest = source;
    while let Some(rule_pos) = rest.find("rule ") {
        let after_rule = &rest[rule_pos + 5..];
        let Some(open_brace) = after_rule.find('{') else {
            break;
        };
        let name = after_rule[..open_brace].trim().to_string();
        let body_start = &after_rule[open_brace + 1..];
        let Some(close_brace) = find_matching_rule_end(body_start) else {
            break;
        };
        let body = &body_start[..close_brace];
        rest = &body_start[close_brace + 1..];

        let mut patterns = Vec::new();
        let mut require_all = false;
        let mut in_condition = false;

        for line in body.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            if trimmed.eq_ignore_ascii_case("strings:") {
                in_condition = false;
                continue;
            }
            if trimmed.eq_ignore_ascii_case("condition:") {
                in_condition = true;
                continue;
            }
            if in_condition {
                let lc = trimmed.to_ascii_lowercase();
                if lc.contains("all of them") {
                    require_all = true;
                } else if lc.contains("any of them") {
                    require_all = false;
                }
                continue;
            }
            if trimmed.starts_with('$')
                && let Some((_, rhs)) = trimmed.split_once('=')
            {
                let rhs = rhs.trim();
                if let Some(after_q) = rhs.strip_prefix('"')
                    && let Some(end_q) = after_q.rfind('"')
                {
                    let val = &after_q[..end_q];
                    let tail = after_q[end_q + 1..].to_ascii_lowercase();
                    let nocase = tail.contains("nocase");
                    if !val.is_empty() {
                        patterns.push(RulePattern::Text {
                            needle: val.as_bytes().to_vec(),
                            nocase,
                        });
                    }
                } else if let Some(inner) = rhs.strip_prefix('{').and_then(|s| s.strip_suffix('}'))
                    && let Some(bytes) = parse_hex_pattern(inner)
                    && !bytes.is_empty()
                {
                    patterns.push(RulePattern::Hex { bytes });
                }
            }
        }

        if !name.is_empty() && !patterns.is_empty() {
            rules.push(CustomRule {
                name,
                patterns,
                require_all,
            });
        }
    }
    rules
}

fn find_matching_rule_end(s: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut in_quote = false;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn parse_hex_pattern(inner: &str) -> Option<Vec<Option<u8>>> {
    let mut out = Vec::new();
    for tok in inner.split_whitespace() {
        if tok == "??" || tok == "?" {
            out.push(None);
        } else if tok.len() == 2 {
            let b = u8::from_str_radix(tok, 16).ok()?;
            out.push(Some(b));
        } else {
            return None;
        }
    }
    Some(out)
}

fn rule_matches(rule: &CustomRule, data: &[u8]) -> bool {
    let mut matched = 0usize;
    for pat in &rule.patterns {
        let hit = match pat {
            RulePattern::Text { needle, nocase } => {
                if *nocase {
                    let needle_lc: Vec<u8> = needle.iter().map(u8::to_ascii_lowercase).collect();
                    let data_lc: Vec<u8> = data.iter().map(u8::to_ascii_lowercase).collect();
                    contains_bytes(&data_lc, &needle_lc)
                } else {
                    contains_bytes(data, needle)
                }
            }
            RulePattern::Hex { bytes } => contains_hex_pattern(data, bytes),
        };
        if hit {
            matched += 1;
            if !rule.require_all {
                return true;
            }
        } else if rule.require_all {
            return false;
        }
    }
    if rule.require_all {
        matched == rule.patterns.len()
    } else {
        matched > 0
    }
}

/// Detect locally installed optional AV scanners (`clamscan`, Windows Defender `MpCmdRun.exe`).
/// Strictly read-only existence check: never executes the scanner or uploads anything.
#[must_use]
pub fn detect_available_av_scanners() -> Vec<AvailableAvScanner> {
    let mut found = Vec::new();

    if let Some(path) = find_on_path(if cfg!(windows) {
        "clamscan.exe"
    } else {
        "clamscan"
    }) {
        found.push(AvailableAvScanner {
            name: "clamscan".to_string(),
            executable: path,
            read_only_check: true,
        });
    }

    #[cfg(windows)]
    {
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            let defender = PathBuf::from(pf)
                .join("Windows Defender")
                .join("MpCmdRun.exe");
            if defender.is_file() {
                found.push(AvailableAvScanner {
                    name: "windows_defender".to_string(),
                    executable: defender,
                    read_only_check: true,
                });
            }
        }
    }

    found
}

fn find_on_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Optional read-only `git status --porcelain` badge lookup for `path`.
/// Returns `None` when not inside a git worktree or when `git` is unavailable.
#[must_use]
pub fn git_status_badge(path: &Path) -> Option<String> {
    let dir = if path.is_dir() { path } else { path.parent()? };
    let mut cmd = Command::new("git");
    cmd.arg("-c")
        .arg("core.fsmonitor=false")
        .arg("-c")
        .arg("core.pager=cat")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .arg("status")
        .arg("--porcelain");
    if path.is_file() {
        cmd.arg("--").arg(path.file_name()?);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first_line = stdout.lines().next()?.trim_end();
    if first_line.len() >= 2 {
        Some(first_line[..2].trim().to_string())
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// 6. Hard Safety Invariant: Dry-Run Plan + Double-Confirm Token Structs
// ---------------------------------------------------------------------------

/// Destructive filesystem operation category (never executed silently in `bs-local`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileActionKind {
    Delete,
    Move,
    Quarantine,
    Overwrite,
}

/// Explicit dry-run plan describing a proposed mutating action.
/// `bs-local` does not execute these plans automatically.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileActionPlan {
    pub kind: FileActionKind,
    pub target: PathBuf,
    pub destination: Option<PathBuf>,
    pub reason: String,
    pub dry_run: bool,
}

/// Double-confirmation token required by callers before any mutating action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionConfirmToken {
    pub token: String,
    pub confirmed_twice: bool,
}

impl ActionConfirmToken {
    /// Returns `true` only when a non-empty token is present and confirmed twice.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.confirmed_twice && !self.token.trim().is_empty()
    }
}

// ---------------------------------------------------------------------------
// 7. Pure-Rust Doc-Field Extraction & EXIF/XMP/ICC Header Presence Detection
// ---------------------------------------------------------------------------

/// Default byte cap when reading a text document for field extraction (256 KiB).
pub const MAX_DOC_FIELD_EXTRACT_BYTES: usize = 256 * 1024;
/// Default byte cap when probing image headers for EXIF/XMP/ICC presence (256 KiB).
pub const MAX_METADATA_PROBE_BYTES: usize = 256 * 1024;
/// Maximum number of extracted values retained per field category.
const MAX_EXTRACTED_ITEMS: usize = 64;

/// Structured metadata fields extracted from plain text documents without external deps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedDocFields {
    /// Deduplicated date strings (`YYYY-MM-DD`, `YYYY/MM/DD`, `DD.MM.YYYY`).
    pub dates: Vec<String>,
    /// Deduplicated correspondent/author/sender values from header-style lines.
    pub correspondents: Vec<String>,
    /// Deduplicated tags from `Tags:`/`Keywords:` lines and `#hashtag` tokens.
    pub tags: Vec<String>,
}

/// Extract dates, correspondents/authors, and tags from UTF-8 text (bounded & safe).
#[must_use]
pub fn extract_doc_fields(text: &str) -> ExtractedDocFields {
    let mut out = ExtractedDocFields::default();
    let bounded = truncate_utf8_str(text, MAX_DOC_FIELD_EXTRACT_BYTES);

    for line in bounded.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once(':') {
            let key_lc = key.trim().to_ascii_lowercase();
            let val_trimmed = val.trim();
            if !val_trimmed.is_empty() {
                if matches!(
                    key_lc.as_str(),
                    "from" | "author" | "correspondent" | "sender" | "by"
                ) {
                    push_unique_bounded(&mut out.correspondents, val_trimmed.to_string());
                } else if matches!(key_lc.as_str(), "tags" | "keywords" | "tag") {
                    for part in val_trimmed.split([',', ';']) {
                        let tag = part.trim().trim_start_matches('#').to_ascii_lowercase();
                        if !tag.is_empty() {
                            push_unique_bounded(&mut out.tags, tag);
                        }
                    }
                }
            }
        }

        // Extract #hashtags
        for token in trimmed.split_whitespace() {
            if let Some(rest) = token.strip_prefix('#') {
                let tag: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                if tag.len() >= 2 && tag.chars().any(|c| c.is_ascii_alphabetic()) {
                    push_unique_bounded(&mut out.tags, tag.to_ascii_lowercase());
                }
            }
        }

        // Extract YYYY-MM-DD / YYYY/MM/DD / DD.MM.YYYY date patterns
        extract_dates_from_line(trimmed, &mut out.dates);
    }

    out
}

/// Read up to `max_bytes` from `path` (denying sensitive paths and binary NUL data)
/// and extract document fields.
pub fn extract_doc_fields_from_file(path: &Path, max_bytes: usize) -> Result<ExtractedDocFields> {
    if is_sensitive_path(path) {
        return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
    }
    let cap = if max_bytes == 0 {
        MAX_DOC_FIELD_EXTRACT_BYTES
    } else {
        max_bytes.min(MAX_DOC_FIELD_EXTRACT_BYTES)
    };
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; cap];
    let n = file.read(&mut buf)?;
    buf.truncate(n);
    if buf.contains(&0) {
        return Ok(ExtractedDocFields::default());
    }
    let text = String::from_utf8_lossy(&buf);
    Ok(extract_doc_fields(&text))
}

fn push_unique_bounded(target: &mut Vec<String>, item: String) {
    if target.len() >= MAX_EXTRACTED_ITEMS || item.is_empty() {
        return;
    }
    if !target.iter().any(|existing| existing == &item) {
        target.push(item);
    }
}

fn extract_dates_from_line(line: &str, out: &mut Vec<String>) {
    let bytes = line.as_bytes();
    if bytes.len() < 10 {
        return;
    }
    let mut i = 0usize;
    while i + 10 <= bytes.len() && out.len() < MAX_EXTRACTED_ITEMS {
        let win = &bytes[i..i + 10];
        let is_iso_like = is_digits(&win[0..4])
            && matches!(win[4], b'-' | b'/')
            && is_digits(&win[5..7])
            && win[7] == win[4]
            && is_digits(&win[8..10]);
        let is_dmy_dot = is_digits(&win[0..2])
            && win[2] == b'.'
            && is_digits(&win[3..5])
            && win[5] == b'.'
            && is_digits(&win[6..10]);

        let left_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        let right_ok = i + 10 == bytes.len() || !bytes[i + 10].is_ascii_alphanumeric();

        if left_ok && right_ok && (is_iso_like || is_dmy_dot) {
            let valid = if is_iso_like {
                let month = parse_two_digits(&win[5..7]);
                let day = parse_two_digits(&win[8..10]);
                (1..=12).contains(&month) && (1..=31).contains(&day)
            } else {
                let day = parse_two_digits(&win[0..2]);
                let month = parse_two_digits(&win[3..5]);
                (1..=12).contains(&month) && (1..=31).contains(&day)
            };
            if valid {
                let candidate = String::from_utf8_lossy(win).into_owned();
                push_unique_bounded(out, candidate);
                i += 10;
                continue;
            }
        }
        i += 1;
    }
}

fn is_digits(slice: &[u8]) -> bool {
    slice.iter().all(u8::is_ascii_digit)
}

fn parse_two_digits(slice: &[u8]) -> u8 {
    (slice[0] - b'0') * 10 + (slice[1] - b'0')
}

/// Presence flags for embedded EXIF, XMP, and ICC color-profile metadata headers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageMetadataPresence {
    /// Whether an EXIF metadata block was detected.
    pub has_exif: bool,
    /// Whether an XMP metadata packet was detected.
    pub has_xmp: bool,
    /// Whether an ICC color profile block was detected.
    pub has_icc: bool,
    /// Detected image container format (`JPEG`, `PNG`, `WebP`), if recognized.
    pub format: Option<String>,
}

/// Pure-Rust bounded header parser detecting EXIF, XMP, and ICC presence in JPEG, PNG, and WebP.
#[must_use]
pub fn detect_image_metadata_presence(raw: &[u8]) -> ImageMetadataPresence {
    let data = &raw[..raw.len().min(MAX_METADATA_PROBE_BYTES)];
    let mut out = ImageMetadataPresence::default();

    if data.starts_with(b"\xff\xd8\xff") {
        out.format = Some("JPEG".to_string());
        scan_jpeg_segments(data, &mut out);
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        out.format = Some("PNG".to_string());
        scan_png_chunks(data, &mut out);
    } else if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        out.format = Some("WebP".to_string());
        scan_webp_chunks(data, &mut out);
    }

    if !out.has_xmp && contains_bytes(data, b"<x:xmpmeta") {
        out.has_xmp = true;
    }

    out
}

/// Probe up to [`MAX_METADATA_PROBE_BYTES`] from `path` for EXIF/XMP/ICC metadata presence.
pub fn probe_image_metadata_file(path: &Path) -> Result<ImageMetadataPresence> {
    if is_sensitive_path(path) {
        return Err(LocalError::SensitivePathDenied(path.to_path_buf()));
    }
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; MAX_METADATA_PROBE_BYTES];
    let n = file.read(&mut buf)?;
    buf.truncate(n);
    Ok(detect_image_metadata_presence(&buf))
}

fn scan_jpeg_segments(data: &[u8], out: &mut ImageMetadataPresence) {
    let mut pos = 2usize;
    let mut segments = 0usize;
    while pos + 4 <= data.len() && segments < 256 {
        segments += 1;
        if data[pos] != 0xFF {
            break;
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;
        // Start of Scan (0xDA) or End of Image (0xD9) ends header metadata region.
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        // Standalone markers without length field.
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 {
            break;
        }
        let payload_start = pos + 2;
        let payload_end = pos.saturating_add(seg_len).min(data.len());
        let payload = &data[payload_start..payload_end];

        if marker == 0xE1 {
            if payload.starts_with(b"Exif\0\0") {
                out.has_exif = true;
            } else if payload.starts_with(b"http://ns.adobe.com/xap/1.0/\0") {
                out.has_xmp = true;
            }
        } else if marker == 0xE2 && payload.starts_with(b"ICC_PROFILE\0") {
            out.has_icc = true;
        }

        pos = pos.saturating_add(seg_len);
    }
}

fn scan_png_chunks(data: &[u8], out: &mut ImageMetadataPresence) {
    let mut pos = 8usize;
    let mut chunks = 0usize;
    while pos + 8 <= data.len() && chunks < 512 {
        chunks += 1;
        let len =
            u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        let chunk_type = &data[pos + 4..pos + 8];
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(len).min(data.len());
        let payload = &data[payload_start..payload_end];

        match chunk_type {
            b"eXIf" => out.has_exif = true,
            b"iCCP" => out.has_icc = true,
            b"iTXt" if payload.starts_with(b"XML:com.adobe.xmp") => out.has_xmp = true,
            b"IEND" => break,
            _ => {}
        }

        let Some(next) = payload_start
            .checked_add(len)
            .and_then(|v| v.checked_add(4))
        else {
            break;
        };
        if next > data.len() {
            break;
        }
        pos = next;
    }
}

fn scan_webp_chunks(data: &[u8], out: &mut ImageMetadataPresence) {
    let mut pos = 12usize;
    let mut chunks = 0usize;
    while pos + 8 <= data.len() && chunks < 512 {
        chunks += 1;
        let fourcc = &data[pos..pos + 4];
        let len = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        match fourcc {
            b"EXIF" => out.has_exif = true,
            b"XMP " => out.has_xmp = true,
            b"ICCP" => out.has_icc = true,
            _ => {}
        }
        let padded = len.saturating_add(len & 1);
        let Some(next) = pos.checked_add(8).and_then(|v| v.checked_add(padded)) else {
            break;
        };
        if next > data.len() {
            break;
        }
        pos = next;
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn is_executable_flag(path: &Path, meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = path;
        meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    {
        if !meta.is_file() {
            return false;
        }
        matches!(
            path.extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .as_deref(),
            Some("exe" | "com" | "bat" | "cmd" | "ps1" | "scr" | "msi")
        )
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, meta);
        false
    }
}

fn is_hidden_flag(path: &Path, meta: &fs::Metadata) -> bool {
    let dot_hidden = path
        .file_name()
        .map(|n| n.to_string_lossy().starts_with('.'))
        .unwrap_or(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        dot_hidden || (meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        dot_hidden
    }
}

fn system_time_to_timestamp(t: SystemTime) -> Option<FileTimestamp> {
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(FileTimestamp {
        unix_secs: secs,
        iso8601: format_unix_iso8601_utc(secs),
    })
}

/// Convert Unix epoch seconds to `YYYY-MM-DDTHH:MM:SSZ` without external crates
/// (Howard Hinnant's civil-from-days algorithm).
#[must_use]
pub fn format_unix_iso8601_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn bytes_to_lower_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn truncate_utf8_str(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn contains_hex_pattern(haystack: &[u8], pattern: &[Option<u8>]) -> bool {
    if pattern.is_empty() {
        return true;
    }
    haystack.windows(pattern.len()).any(|w| {
        w.iter()
            .zip(pattern.iter())
            .all(|(b, p)| p.is_none_or(|expected| *b == expected))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn spoofed_extension_pe_as_jpg_and_pdf_is_flagged() {
        let dir = tempdir().unwrap();
        let fake_jpg = dir.path().join("vacation.jpg");
        fs::write(&fake_jpg, b"MZ\x90\x00\x03\x00\x00\x00FAKE_PE_HEADER").unwrap();

        let props = inspect_file_properties(&fake_jpg, &FilePropertiesOptions::default()).unwrap();
        assert!(props.spoofed_extension);
        assert_eq!(
            props.detected_magic.as_ref().map(|m| m.format.as_str()),
            Some("PE/MZ")
        );
        assert!(props.spoof_reason.as_deref().unwrap_or("").contains(".jpg"));
        assert!(props.sha256.as_deref().is_some_and(|h| h.len() == 64));
        assert!(props.modified.is_some());

        let fake_pdf = dir.path().join("notes.pdf");
        fs::write(&fake_pdf, b"\x7fELF\x02\x01\x01\x00FAKE_ELF").unwrap();
        let elf_props =
            inspect_file_properties(&fake_pdf, &FilePropertiesOptions::default()).unwrap();
        assert!(elf_props.spoofed_extension);
        assert_eq!(
            elf_props.detected_magic.as_ref().map(|m| m.format.as_str()),
            Some("ELF")
        );

        let real_pdf = dir.path().join("real.pdf");
        fs::write(&real_pdf, b"%PDF-1.7\n%hello\n").unwrap();
        let ok_props =
            inspect_file_properties(&real_pdf, &FilePropertiesOptions::default()).unwrap();
        assert!(!ok_props.spoofed_extension);
        assert!(
            ok_props
                .text_preview
                .as_deref()
                .unwrap_or("")
                .contains("%PDF-1.7")
        );
    }

    #[test]
    fn magic_bytes_cover_core_formats() {
        assert_eq!(
            detect_magic_bytes(b"\x89PNG\r\n\x1a\n").unwrap().format,
            "PNG"
        );
        assert_eq!(
            detect_magic_bytes(b"\xff\xd8\xff\xe0").unwrap().format,
            "JPEG"
        );
        assert_eq!(detect_magic_bytes(b"GIF89a").unwrap().format, "GIF");
        assert_eq!(
            detect_magic_bytes(b"RIFF\x00\x00\x00\x00WEBP")
                .unwrap()
                .format,
            "WebP"
        );
        assert_eq!(
            detect_magic_bytes(b"\x00asm\x01\x00\x00\x00")
                .unwrap()
                .format,
            "WASM"
        );
        assert_eq!(
            detect_magic_bytes(b"SQLite format 3\0").unwrap().format,
            "SQLite"
        );
        assert_eq!(
            detect_magic_bytes(b"<?xml version=\"1.0\"?>")
                .unwrap()
                .format,
            "XML"
        );
        assert_eq!(
            detect_magic_bytes(b"  <svg xmlns=\"\">").unwrap().format,
            "SVG"
        );
        assert_eq!(
            detect_magic_bytes(b"7z\xbc\xaf\x27\x1c").unwrap().format,
            "7z"
        );
        assert_eq!(
            detect_magic_bytes(b"Rar!\x1a\x07\x01").unwrap().format,
            "RAR"
        );
        assert_eq!(
            detect_magic_bytes(b"\x1f\x8b\x08\x00").unwrap().format,
            "GZIP"
        );
        assert_eq!(
            detect_magic_bytes(b"\xfe\xed\xfa\xcf").unwrap().format,
            "Mach-O"
        );
    }

    #[test]
    fn mounted_drives_returns_at_least_one_root() {
        let drives = list_mounted_drives();
        assert!(!drives.is_empty());
        assert!(drives.iter().all(|d| d.path.exists()));
    }

    #[test]
    fn zip_listing_reads_metadata_and_flags_zip_slip_without_extracting() {
        let dir = tempdir().unwrap();
        let zip_path = dir.path().join("sample.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("docs/readme.txt", opts).unwrap();
            zw.write_all(b"hello archive").unwrap();
            zw.start_file("../evil.txt", opts).unwrap();
            zw.write_all(b"zip slip").unwrap();
            zw.start_file("/etc/passwd", opts).unwrap();
            zw.write_all(b"abs path").unwrap();
            zw.finish().unwrap();
        }

        let listing = list_archive_entries(&zip_path, DEFAULT_MAX_ARCHIVE_ENTRIES).unwrap();
        assert_eq!(listing.format, ArchiveFormat::Zip);
        assert_eq!(listing.entries.len(), 3);
        assert!(!listing.truncated);
        assert_eq!(listing.suspicious_entry_count, 2);
        assert!(!listing.entries[0].suspicious_path);
        assert!(
            listing.entries[1]
                .suspicious_reasons
                .contains(&"parent_traversal".to_string())
        );
        assert!(
            listing.entries[2]
                .suspicious_reasons
                .contains(&"absolute_path".to_string())
        );
        // Verify nothing was extracted to disk.
        assert!(!dir.path().join("docs").exists());
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn zip_listing_enforces_entry_cap() {
        let dir = tempdir().unwrap();
        let zip_path = dir.path().join("many.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            for i in 0..5 {
                zw.start_file(format!("f{i}.txt"), opts).unwrap();
                zw.write_all(b"x").unwrap();
            }
            zw.finish().unwrap();
        }

        let listing = list_archive_entries(&zip_path, 2).unwrap();
        assert_eq!(listing.entries.len(), 2);
        assert_eq!(listing.total_entries_seen, 5);
        assert!(listing.truncated);
    }

    #[test]
    fn tar_gz_listing_works_and_flags_traversal() {
        let dir = tempdir().unwrap();
        let tgz_path = dir.path().join("bundle.tar.gz");
        {
            let file = File::create(&tgz_path).unwrap();
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
            let mut builder = tar::Builder::new(enc);
            let data = b"tar content";
            let mut hdr = tar::Header::new_gnu();
            hdr.set_size(data.len() as u64);
            hdr.set_cksum();
            builder
                .append_data(&mut hdr, "src/lib.rs", &data[..])
                .unwrap();
            builder.finish().unwrap();
        }

        let listing = list_archive_entries(&tgz_path, 10).unwrap();
        assert_eq!(listing.format, ArchiveFormat::TarGz);
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].name, "src/lib.rs");
        assert_eq!(listing.entries[0].size_bytes, 11);
        assert!(!listing.entries[0].suspicious_path);
    }

    #[test]
    fn duplicate_finder_buckets_by_size_and_hashes_matches() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), b"duplicate payload!").unwrap();
        fs::write(dir.path().join("b.txt"), b"duplicate payload!").unwrap();
        fs::write(dir.path().join("c.txt"), b"unique length").unwrap();
        fs::write(dir.path().join("d.txt"), b"different payload!").unwrap();

        let report =
            find_duplicates(&[dir.path().to_path_buf()], &DuplicateOptions::default()).unwrap();
        assert_eq!(report.scanned_files, 4);
        // Only the 3 files sharing length 18 bytes should be hashed (unique-size c.txt skipped).
        assert_eq!(report.hashed_files, 3);
        assert_eq!(report.duplicate_groups.len(), 1);
        assert_eq!(report.duplicate_groups[0].paths.len(), 2);
        assert_eq!(report.total_wasted_bytes, 18);
    }

    #[test]
    fn threat_scan_detects_spoof_double_ext_eicar_and_custom_rule() {
        let dir = tempdir().unwrap();
        let rules_dir = dir.path().join("yara");
        fs::create_dir_all(&rules_dir).unwrap();
        fs::write(
            rules_dir.join("test.yar"),
            r#"
rule CustomBeacon {
    strings:
        $a = "c2_heartbeat" nocase
        $b = { DE AD ?? EF }
    condition:
        all of them
}
"#,
        )
        .unwrap();

        let suspect = dir.path().join("invoice.pdf.exe");
        let mut payload = Vec::new();
        payload.extend_from_slice(b"MZ\x90\x00");
        payload.extend_from_slice(b" ");
        payload.extend_from_slice(EICAR_SIGNATURE);
        payload.extend_from_slice(b" C2_HEARTBEAT ");
        payload.extend_from_slice(&[0xDE, 0xAD, 0x42, 0xEF]);
        fs::write(&suspect, &payload).unwrap();

        let report = scan_file_threats(
            &suspect,
            &ThreatScanOptions {
                custom_rules_dir: Some(rules_dir),
                check_external_scanners: true,
                ..Default::default()
            },
        )
        .unwrap();

        assert!(!report.clean);
        assert!(report.double_extension);
        assert_eq!(report.custom_rules_loaded, 1);
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"double_extension_trick"));
        assert!(ids.contains(&"eicar_test_signature"));
        assert!(ids.contains(&"custom:CustomBeacon"));

        let clean_file = dir.path().join("notes.txt");
        fs::write(&clean_file, b"just normal meeting notes").unwrap();
        let clean_report = scan_file_threats(&clean_file, &ThreatScanOptions::default()).unwrap();
        assert!(clean_report.clean);
    }

    #[test]
    fn confirm_token_requires_double_confirmation() {
        let invalid = ActionConfirmToken {
            token: "abc".to_string(),
            confirmed_twice: false,
        };
        assert!(!invalid.is_valid());
        let empty = ActionConfirmToken {
            token: "  ".to_string(),
            confirmed_twice: true,
        };
        assert!(!empty.is_valid());
        let valid = ActionConfirmToken {
            token: "confirm-123".to_string(),
            confirmed_twice: true,
        };
        assert!(valid.is_valid());
    }

    #[test]
    fn iso8601_formatter_matches_known_dates() {
        assert_eq!(format_unix_iso8601_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(
            format_unix_iso8601_utc(1_700_000_000),
            "2023-11-14T22:13:20Z"
        );
    }

    #[test]
    fn tar_gz_listing_truncates_when_decompressed_limit_exceeded() {
        use flate2::Compression;
        use flate2::write::GzEncoder;

        let dir = tempfile::tempdir().unwrap();
        let archive_path = dir.path().join("bomb.tar.gz");
        let file = File::create(&archive_path).unwrap();
        let gz = GzEncoder::new(file, Compression::fast());
        let mut builder = tar::Builder::new(gz);
        let payload = vec![b'A'; 16 * 1024];
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "big.txt", payload.as_slice())
            .unwrap();
        let gz = builder.into_inner().unwrap();
        gz.finish().unwrap();

        let listing = list_tar_entries_with_limit(&archive_path, 100, true, 4 * 1024).unwrap();
        assert!(listing.truncated, "decompression limit must set truncated");
    }

    #[test]
    fn extract_doc_fields_parses_dates_correspondents_and_tags() {
        let sample = "\
From: Alice Example <alice@example.org>
Tags: invoice, Q4-2026, #finance
Date: 2026-12-28
Follow-up on 29.12.2026 and 2026/01/15 #rust_lang
";
        let fields = extract_doc_fields(sample);
        assert_eq!(
            fields.correspondents,
            vec!["Alice Example <alice@example.org>"]
        );
        assert!(fields.dates.contains(&"2026-12-28".to_string()));
        assert!(fields.dates.contains(&"29.12.2026".to_string()));
        assert!(fields.dates.contains(&"2026/01/15".to_string()));
        assert!(fields.tags.contains(&"invoice".to_string()));
        assert!(fields.tags.contains(&"q4-2026".to_string()));
        assert!(fields.tags.contains(&"finance".to_string()));
        assert!(fields.tags.contains(&"rust_lang".to_string()));
    }

    #[test]
    fn detect_image_metadata_presence_handles_jpeg_png_and_webp() {
        // Minimal JPEG with APP1 Exif, APP1 XMP, APP2 ICC, and SOS
        let mut jpeg = vec![0xFF, 0xD8];
        let mut push_seg = |marker: u8, payload: &[u8]| {
            let len = (payload.len() + 2) as u16;
            jpeg.push(0xFF);
            jpeg.push(marker);
            jpeg.extend_from_slice(&len.to_be_bytes());
            jpeg.extend_from_slice(payload);
        };
        push_seg(0xE1, b"Exif\0\0II*\0");
        push_seg(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta/>");
        push_seg(0xE2, b"ICC_PROFILE\0\x01\x01");
        jpeg.extend_from_slice(&[0xFF, 0xDA]);

        let jpeg_meta = detect_image_metadata_presence(&jpeg);
        assert_eq!(jpeg_meta.format.as_deref(), Some("JPEG"));
        assert!(jpeg_meta.has_exif);
        assert!(jpeg_meta.has_xmp);
        assert!(jpeg_meta.has_icc);

        // Minimal PNG with eXIf, iCCP, and iTXt XMP chunks
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut push_png = |ctype: &[u8; 4], payload: &[u8]| {
            png.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            png.extend_from_slice(ctype);
            png.extend_from_slice(payload);
            png.extend_from_slice(&[0, 0, 0, 0]);
        };
        push_png(b"eXIf", b"II*\0");
        push_png(b"iCCP", b"sRGB\0\0");
        push_png(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x/>");
        push_png(b"IEND", b"");

        let png_meta = detect_image_metadata_presence(&png);
        assert_eq!(png_meta.format.as_deref(), Some("PNG"));
        assert!(png_meta.has_exif);
        assert!(png_meta.has_xmp);
        assert!(png_meta.has_icc);

        // Minimal WebP with EXIF, XMP , ICCP chunks
        let mut webp = b"RIFF\x00\x00\x00\x00WEBP".to_vec();
        let mut push_webp = |fourcc: &[u8; 4], payload: &[u8]| {
            webp.extend_from_slice(fourcc);
            webp.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            webp.extend_from_slice(payload);
            if payload.len() & 1 == 1 {
                webp.push(0);
            }
        };
        push_webp(b"EXIF", b"exif");
        push_webp(b"XMP ", b"xmp");
        push_webp(b"ICCP", b"icc");

        let webp_meta = detect_image_metadata_presence(&webp);
        assert_eq!(webp_meta.format.as_deref(), Some("WebP"));
        assert!(webp_meta.has_exif);
        assert!(webp_meta.has_xmp);
        assert!(webp_meta.has_icc);
    }
}
