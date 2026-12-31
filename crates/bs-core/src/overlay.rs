#![forbid(unsafe_code)]
//! Shared fail-safe TOML/JSON overlay loader, validator, URL hygiene, and OPML 2.0 helpers.
//!
//! Precedence order (lowest to highest):
//! `embedded defaults < <sources_dir>/<name>.json < <sources_dir>/<name>.toml < CLI/env overrides`.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use serde::de::DeserializeOwned;
use url::Url;

use crate::download_verify::sha256_hex;
use crate::ssrf::validate_public_http_url;

/// Environment variable overriding the default sources overlay directory.
pub const BS_SOURCES_DIR_ENV: &str = "BS_SOURCES_DIR";

/// Maximum accepted overlay file size (2 MiB).
pub const MAX_OVERLAY_BYTES: usize = 2 * 1024 * 1024;

/// Maximum accepted entries per overlay file.
pub const MAX_OVERLAY_ENTRIES: usize = 5_000;

/// Tracking query parameters removed by [`strip_tracking_params`].
const EXTRA_TRACKING_PARAMS: &[&str] = &[
    "fbclid", "gclid", "mc_eid", "ref", "dclid", "gbraid", "wbraid", "msclkid", "mc_cid", "igshid",
    "ref_src", "ref_url", "mkt_tok",
];

/// Severity of an overlay diagnostic message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlaySeverity {
    /// Non-fatal issue (skipped malformed entry, unknown key, unknown disable ID, truncation).
    Warning,
    /// Fatal issue in strict validation mode (syntax error, SSRF URL, oversized file, etc.).
    Error,
}

/// Structured warning or error produced while loading or validating an overlay file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayDiagnostic {
    /// Warning vs error severity.
    pub severity: OverlaySeverity,
    /// Source file path if applicable.
    pub file: Option<PathBuf>,
    /// Zero-based entry index within the overlay collection if applicable.
    pub entry_index: Option<usize>,
    /// Entry identifier if known.
    pub entry_id: Option<String>,
    /// Field name associated with the diagnostic if known.
    pub field: Option<String>,
    /// Human-readable message describing the issue.
    pub message: String,
}

impl OverlayDiagnostic {
    fn warning(file: Option<&Path>, message: impl Into<String>) -> Self {
        Self {
            severity: OverlaySeverity::Warning,
            file: file.map(PathBuf::from),
            entry_index: None,
            entry_id: None,
            field: None,
            message: message.into(),
        }
    }

    fn error(file: Option<&Path>, message: impl Into<String>) -> Self {
        Self {
            severity: OverlaySeverity::Error,
            file: file.map(PathBuf::from),
            entry_index: None,
            entry_id: None,
            field: None,
            message: message.into(),
        }
    }

    fn with_entry(mut self, index: usize, id: Option<String>) -> Self {
        self.entry_index = Some(index);
        self.entry_id = id;
        self
    }

    fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }
}

/// Aggregated result of strict overlay validation (`bs config sources validate`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OverlayReport {
    /// All warnings and errors collected during validation.
    pub diagnostics: Vec<OverlayDiagnostic>,
}

impl OverlayReport {
    /// Returns all warning diagnostics.
    #[must_use]
    pub fn warnings(&self) -> Vec<&OverlayDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == OverlaySeverity::Warning)
            .collect()
    }

    /// Returns all error diagnostics.
    #[must_use]
    pub fn errors(&self) -> Vec<&OverlayDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == OverlaySeverity::Error)
            .collect()
    }

    /// Returns `true` if at least one error diagnostic is present.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == OverlaySeverity::Error)
    }

    /// Returns `true` if there are zero errors and zero warnings.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

/// Trait implemented by source/feed/catalog entries loaded through the shared overlay loader.
pub trait OverlayEntry: Sized {
    /// Stable unique identifier used for additive override and `disable` tombstones.
    fn id(&self) -> &str;

    /// All user-supplied URLs on this entry that must pass [`validate_public_http_url`].
    fn urls(&self) -> Vec<&str> {
        Vec::new()
    }

    /// Optional environment variable name supplying an API key (never a raw secret).
    fn api_key_env(&self) -> Option<&str> {
        None
    }
}

/// Merged runtime output from [`load_overlay_dir`].
#[derive(Debug, Clone)]
pub struct LoadedOverlay<T> {
    /// Final merged and tombstone-filtered entries.
    pub items: Vec<T>,
    /// All tombstoned IDs collected from overlay layers and CLI overrides.
    pub disabled_ids: Vec<String>,
    /// Non-fatal warnings emitted while reading, parsing, or validating overlays.
    pub diagnostics: Vec<OverlayDiagnostic>,
}

/// Resolves the active sources overlay directory from `BS_SOURCES_DIR` or platform config dir.
#[must_use]
pub fn resolve_sources_dir() -> Option<PathBuf> {
    let env_override = std::env::var(BS_SOURCES_DIR_ENV).ok();
    let config_base = default_config_base_dir();
    resolve_sources_dir_from(env_override.as_deref(), config_base.as_deref())
}

/// Deterministic helper for [`resolve_sources_dir`] supporting unit tests.
#[must_use]
pub fn resolve_sources_dir_from(
    env_override: Option<&str>,
    config_base: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(raw) = env_override {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    config_base.map(|base| base.join("beast-search").join("sources"))
}

fn default_config_base_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|h| PathBuf::from(h).join("AppData").join("Roaming"))
        })
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Returns `true` if `name` is a valid environment variable identifier (`[A-Za-z_][A-Za-z0-9_]*`).
///
/// Used to enforce that overlays pass env var names only (`api_key_env`), never raw secrets.
#[must_use]
pub fn is_valid_env_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Strips tracking query parameters (`utm_*`, `fbclid`, `gclid`, `mc_eid`, `ref`, etc.),
/// removes fragments, lowercases scheme/host, removes default ports, and sorts remaining query pairs.
#[must_use]
pub fn strip_tracking_params(raw: &str) -> Option<String> {
    let mut parsed = Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return None;
    }
    parsed.set_fragment(None);
    if parsed.query().is_some() {
        let mut pairs: Vec<(String, String)> = parsed
            .query_pairs()
            .filter(|(k, _)| {
                let lower = k.to_ascii_lowercase();
                !(lower.starts_with("utm_") || EXTRA_TRACKING_PARAMS.contains(&lower.as_str()))
            })
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        if pairs.is_empty() {
            parsed.set_query(None);
        } else {
            pairs.sort();
            let mut ser = parsed.query_pairs_mut();
            ser.clear();
            for (k, v) in pairs {
                ser.append_pair(&k, &v);
            }
        }
    }
    let path = parsed.path().to_string();
    if path.len() > 1 && path.ends_with('/') {
        let trimmed = path.trim_end_matches('/');
        parsed.set_path(if trimmed.is_empty() { "/" } else { trimmed });
    }
    Some(parsed.into())
}

/// Computes a SHA-256 hex unicity/deduplication key for an `http`/`https` URL after stripping
/// tracking parameters and normalizing.
#[must_use]
pub fn url_unicity_key(raw: &str) -> Option<String> {
    let normalized = strip_tracking_params(raw)?;
    Some(sha256_hex(normalized.as_bytes()))
}

#[derive(Debug, PartialEq, Eq)]
enum ReadOutcome {
    Missing,
    Content(String),
    Diagnostic(OverlayDiagnostic),
}

fn read_bounded_utf8(path: &Path, max_bytes: usize) -> ReadOutcome {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return ReadOutcome::Missing,
        Err(err) => {
            return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
                Some(path),
                format!("cannot stat overlay file: {err}"),
            ));
        }
    };

    if meta.is_dir() {
        return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
            Some(path),
            "overlay path is a directory, skipping",
        ));
    }

    if meta.len() > max_bytes as u64 {
        return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
            Some(path),
            format!(
                "overlay file exceeds {max_bytes} byte limit ({} bytes), skipping",
                meta.len()
            ),
        ));
    }

    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return ReadOutcome::Missing,
        Err(err) => {
            return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
                Some(path),
                format!("cannot open overlay file: {err}"),
            ));
        }
    };

    let mut buf = Vec::with_capacity((meta.len() as usize).min(max_bytes) + 1);
    if let Err(err) = file.take(max_bytes as u64 + 1).read_to_end(&mut buf) {
        return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
            Some(path),
            format!("failed reading overlay file: {err}"),
        ));
    }

    if buf.len() > max_bytes {
        return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
            Some(path),
            format!("overlay file grew beyond {max_bytes} byte limit while reading, skipping"),
        ));
    }

    let text = match String::from_utf8(buf) {
        Ok(s) => s,
        Err(err) => {
            return ReadOutcome::Diagnostic(OverlayDiagnostic::warning(
                Some(path),
                format!("overlay file is not valid UTF-8: {err}"),
            ));
        }
    };

    ReadOutcome::Content(text.trim_start_matches('\u{FEFF}').to_string())
}

/// Loads and merges overlays for `name` from `dir` with precedence:
/// `defaults < <dir>/<name>.json < <dir>/<name>.toml`.
///
/// Missing directory/files are silently ignored. Malformed files, individual malformed entries,
/// SSRF-failing URLs, invalid `api_key_env` values, and excess entries (> 5,000) produce
/// warnings and never abort the caller.
pub fn load_overlay_dir<T>(
    dir: &Path,
    name: &str,
    collection_key: &str,
    defaults: Vec<T>,
) -> LoadedOverlay<T>
where
    T: OverlayEntry + DeserializeOwned,
{
    let mut diagnostics = Vec::new();
    let mut order: Vec<String> = Vec::with_capacity(defaults.len());
    let mut map: HashMap<String, T> = HashMap::with_capacity(defaults.len());

    for item in defaults {
        let id = item.id().to_string();
        if !map.contains_key(&id) {
            order.push(id.clone());
        }
        map.insert(id, item);
    }

    let mut disabled_set: HashSet<String> = HashSet::new();
    let mut disabled_ids: Vec<String> = Vec::new();

    if dir.exists() && !dir.is_dir() {
        diagnostics.push(OverlayDiagnostic::warning(
            Some(dir),
            "sources directory path is not a directory, using defaults",
        ));
        return LoadedOverlay {
            items: order.into_iter().filter_map(|id| map.remove(&id)).collect(),
            disabled_ids,
            diagnostics,
        };
    }

    let json_path = dir.join(format!("{name}.json"));
    let toml_path = dir.join(format!("{name}.toml"));

    for (path, is_toml) in [(json_path, false), (toml_path, true)] {
        let content = match read_bounded_utf8(&path, MAX_OVERLAY_BYTES) {
            ReadOutcome::Missing => continue,
            ReadOutcome::Diagnostic(d) => {
                diagnostics.push(d);
                continue;
            }
            ReadOutcome::Content(c) => c,
        };

        if content.trim().is_empty() {
            continue;
        }

        let (entries, file_disables, file_diags) = if is_toml {
            parse_toml_layer::<T>(&path, &content, collection_key, false)
        } else {
            parse_json_layer::<T>(&path, &content, collection_key, false)
        };
        diagnostics.extend(file_diags);

        for id in file_disables {
            if disabled_set.insert(id.clone()) {
                disabled_ids.push(id);
            }
        }

        for entry in entries {
            let id = entry.id().to_string();
            // Re-adding an ID in a higher-precedence layer overrides an earlier tombstone.
            disabled_set.remove(&id);
            if !map.contains_key(&id) {
                order.push(id.clone());
            }
            map.insert(id, entry);
        }
    }

    let items = order
        .into_iter()
        .filter(|id| !disabled_set.contains(id))
        .filter_map(|id| map.remove(&id))
        .collect();

    LoadedOverlay {
        items,
        disabled_ids,
        diagnostics,
    }
}

/// Applies the highest-precedence CLI/env override layer to a loaded overlay.
///
/// Entries in `cli_items` override matching IDs (and un-disable them). IDs in `cli_disable`
/// are then removed from the final list.
pub fn apply_cli_overrides<T>(
    overlay: &mut LoadedOverlay<T>,
    cli_items: Vec<T>,
    cli_disable: &[String],
) where
    T: OverlayEntry,
{
    let mut order: Vec<String> = overlay.items.iter().map(|i| i.id().to_string()).collect();
    let mut map: HashMap<String, T> = overlay
        .items
        .drain(..)
        .map(|i| (i.id().to_string(), i))
        .collect();

    for item in cli_items {
        let id = item.id().to_string();
        if !map.contains_key(&id) {
            order.push(id.clone());
        }
        map.insert(id, item);
    }

    let mut disabled: HashSet<&str> = HashSet::new();
    for id in cli_disable {
        disabled.insert(id.as_str());
        if !overlay.disabled_ids.contains(id) {
            overlay.disabled_ids.push(id.clone());
        }
    }

    overlay.items = order
        .into_iter()
        .filter(|id| !disabled.contains(id.as_str()))
        .filter_map(|id| map.remove(&id))
        .collect();
}

/// Strictly validates a single `.toml` or `.json` overlay file for `bs config sources validate`.
///
/// Reports errors for missing/directory/oversized/unreadable files, syntax errors, malformed
/// entries, SSRF-rejected URLs, and invalid `api_key_env` values. Reports warnings for unknown
/// top-level keys, unknown entry keys, duplicate IDs, unknown `disable` IDs, and entry counts
/// exceeding [`MAX_OVERLAY_ENTRIES`].
pub fn validate_overlay_file<T>(
    path: &Path,
    collection_key: &str,
    known_top_keys: &[&str],
    known_entry_keys: &[&str],
    known_default_ids: &[&str],
) -> OverlayReport
where
    T: OverlayEntry + DeserializeOwned,
{
    let mut diagnostics = Vec::new();
    let content = match read_bounded_utf8(path, MAX_OVERLAY_BYTES) {
        ReadOutcome::Missing => {
            diagnostics.push(OverlayDiagnostic::error(
                Some(path),
                "overlay file does not exist",
            ));
            return OverlayReport { diagnostics };
        }
        ReadOutcome::Diagnostic(d) => {
            diagnostics.push(OverlayDiagnostic {
                severity: OverlaySeverity::Error,
                ..d
            });
            return OverlayReport { diagnostics };
        }
        ReadOutcome::Content(c) => c,
    };

    if content.trim().is_empty() {
        return OverlayReport { diagnostics };
    }

    let is_toml = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("toml"));

    let (entries, file_disables, mut file_diags) = if is_toml {
        parse_toml_layer_strict::<T>(
            path,
            &content,
            collection_key,
            known_top_keys,
            known_entry_keys,
        )
    } else {
        parse_json_layer_strict::<T>(
            path,
            &content,
            collection_key,
            known_top_keys,
            known_entry_keys,
        )
    };
    diagnostics.append(&mut file_diags);

    let mut seen_ids: HashSet<String> = HashSet::new();
    for (idx, entry) in entries.iter().enumerate() {
        let id = entry.id().to_string();
        if !seen_ids.insert(id.clone()) {
            diagnostics.push(
                OverlayDiagnostic::warning(Some(path), format!("duplicate entry id '{id}'"))
                    .with_entry(idx, Some(id)),
            );
        }
    }

    let known_defaults: HashSet<&str> = known_default_ids.iter().copied().collect();
    for disabled_id in file_disables {
        if !known_defaults.contains(disabled_id.as_str()) && !seen_ids.contains(&disabled_id) {
            diagnostics.push(
                OverlayDiagnostic::warning(
                    Some(path),
                    format!("disable references unknown id '{disabled_id}'"),
                )
                .with_field("disable"),
            );
        }
    }

    OverlayReport { diagnostics }
}

fn validate_entry_safety<T: OverlayEntry>(
    path: &Path,
    index: usize,
    entry: &T,
    strict: bool,
) -> Vec<OverlayDiagnostic> {
    let mut diags = Vec::new();
    let sev = if strict {
        OverlaySeverity::Error
    } else {
        OverlaySeverity::Warning
    };
    let id = entry.id().to_string();

    if id.trim().is_empty() {
        diags.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: Some(index),
            entry_id: None,
            field: Some("id".to_string()),
            message: "entry id must not be empty".to_string(),
        });
    }

    for url in entry.urls() {
        if let Err(err) = validate_public_http_url(url) {
            diags.push(OverlayDiagnostic {
                severity: sev,
                file: Some(path.to_path_buf()),
                entry_index: Some(index),
                entry_id: Some(id.clone()),
                field: Some("url".to_string()),
                message: format!("rejected URL '{url}': {err}"),
            });
        }
    }

    if let Some(env_name) = entry.api_key_env()
        && !env_name.is_empty()
        && !is_valid_env_var_name(env_name)
    {
        diags.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: Some(index),
            entry_id: Some(id),
            field: Some("api_key_env".to_string()),
            message: format!(
                "invalid api_key_env '{env_name}': expected env var name matching [A-Za-z_][A-Za-z0-9_]*, never a raw secret"
            ),
        });
    }

    diags
}

fn parse_toml_layer<T>(
    path: &Path,
    content: &str,
    collection_key: &str,
    strict: bool,
) -> (Vec<T>, Vec<String>, Vec<OverlayDiagnostic>)
where
    T: OverlayEntry + DeserializeOwned,
{
    let mut diagnostics = Vec::new();
    let sev = if strict {
        OverlaySeverity::Error
    } else {
        OverlaySeverity::Warning
    };
    let root: toml::Value = match toml::from_str(content) {
        Ok(v) => v,
        Err(err) => {
            diagnostics.push(OverlayDiagnostic {
                severity: sev,
                file: Some(path.to_path_buf()),
                entry_index: None,
                entry_id: None,
                field: None,
                message: format!("invalid TOML syntax: {err}"),
            });
            return (Vec::new(), Vec::new(), diagnostics);
        }
    };

    let Some(table) = root.as_table() else {
        diagnostics.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: None,
            entry_id: None,
            field: None,
            message: "TOML overlay root must be a table".to_string(),
        });
        return (Vec::new(), Vec::new(), diagnostics);
    };

    let disables = extract_toml_disables(path, table, &mut diagnostics, sev);
    let mut entries = Vec::new();

    let resolved_arr = table.get(collection_key).or_else(|| {
        (collection_key != "sources")
            .then(|| table.get("sources"))
            .flatten()
    });
    if let Some(raw_arr) = resolved_arr {
        match raw_arr.as_array() {
            Some(items) => {
                let total = items.len();
                let limit = total.min(MAX_OVERLAY_ENTRIES);
                if total > MAX_OVERLAY_ENTRIES {
                    diagnostics.push(OverlayDiagnostic::warning(
                        Some(path),
                        format!(
                            "overlay has {total} entries; truncating to {MAX_OVERLAY_ENTRIES} limit"
                        ),
                    ));
                }
                for (idx, item) in items.iter().take(limit).enumerate() {
                    let hint_id = item
                        .get("id")
                        .and_then(toml::Value::as_str)
                        .map(str::to_string);
                    match item.clone().try_into::<T>() {
                        Ok(parsed) => {
                            let entry_diags = validate_entry_safety(path, idx, &parsed, strict);
                            if entry_diags.is_empty() {
                                entries.push(parsed);
                            } else {
                                diagnostics.extend(entry_diags);
                            }
                        }
                        Err(err) => {
                            diagnostics.push(OverlayDiagnostic {
                                severity: sev,
                                file: Some(path.to_path_buf()),
                                entry_index: Some(idx),
                                entry_id: hint_id,
                                field: None,
                                message: format!("malformed entry skipped: {err}"),
                            });
                        }
                    }
                }
            }
            None => {
                diagnostics.push(OverlayDiagnostic {
                    severity: sev,
                    file: Some(path.to_path_buf()),
                    entry_index: None,
                    entry_id: None,
                    field: Some(collection_key.to_string()),
                    message: format!("expected array for '{collection_key}'"),
                });
            }
        }
    }

    (entries, disables, diagnostics)
}

fn parse_toml_layer_strict<T>(
    path: &Path,
    content: &str,
    collection_key: &str,
    known_top_keys: &[&str],
    known_entry_keys: &[&str],
) -> (Vec<T>, Vec<String>, Vec<OverlayDiagnostic>)
where
    T: OverlayEntry + DeserializeOwned,
{
    let (entries, disables, mut diags) = parse_toml_layer::<T>(path, content, collection_key, true);
    if let Ok(toml::Value::Table(table)) = toml::from_str::<toml::Value>(content) {
        if !known_top_keys.is_empty() {
            for key in table.keys() {
                if key != "disable"
                    && key != collection_key
                    && !known_top_keys.contains(&key.as_str())
                {
                    diags.push(
                        OverlayDiagnostic::warning(
                            Some(path),
                            format!("unknown top-level key '{key}'"),
                        )
                        .with_field(key.clone()),
                    );
                }
            }
        }
        if !known_entry_keys.is_empty()
            && let Some(items) = table.get(collection_key).and_then(toml::Value::as_array)
        {
            for (idx, item) in items.iter().take(MAX_OVERLAY_ENTRIES).enumerate() {
                if let Some(entry_tbl) = item.as_table() {
                    let hint_id = entry_tbl
                        .get("id")
                        .and_then(toml::Value::as_str)
                        .map(str::to_string);
                    for key in entry_tbl.keys() {
                        if !known_entry_keys.contains(&key.as_str()) {
                            diags.push(
                                OverlayDiagnostic::warning(
                                    Some(path),
                                    format!("unknown entry key '{key}'"),
                                )
                                .with_entry(idx, hint_id.clone())
                                .with_field(key.clone()),
                            );
                        }
                    }
                }
            }
        }
    }
    (entries, disables, diags)
}

fn extract_toml_disables(
    path: &Path,
    table: &toml::map::Map<String, toml::Value>,
    diagnostics: &mut Vec<OverlayDiagnostic>,
    sev: OverlaySeverity,
) -> Vec<String> {
    let mut out = Vec::new();
    let Some(raw) = table.get("disable") else {
        return out;
    };
    let Some(arr) = raw.as_array() else {
        diagnostics.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: None,
            entry_id: None,
            field: Some("disable".to_string()),
            message: "expected array of strings for 'disable'".to_string(),
        });
        return out;
    };
    for (idx, val) in arr.iter().enumerate() {
        if let Some(s) = val.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        } else {
            diagnostics.push(OverlayDiagnostic {
                severity: sev,
                file: Some(path.to_path_buf()),
                entry_index: Some(idx),
                entry_id: None,
                field: Some("disable".to_string()),
                message: "disable entry must be a string, skipping".to_string(),
            });
        }
    }
    out
}

fn parse_json_layer<T>(
    path: &Path,
    content: &str,
    collection_key: &str,
    strict: bool,
) -> (Vec<T>, Vec<String>, Vec<OverlayDiagnostic>)
where
    T: OverlayEntry + DeserializeOwned,
{
    let mut diagnostics = Vec::new();
    let sev = if strict {
        OverlaySeverity::Error
    } else {
        OverlaySeverity::Warning
    };
    let root: serde_json::Value = match serde_json::from_str(content) {
        Ok(v) => v,
        Err(err) => {
            diagnostics.push(OverlayDiagnostic {
                severity: sev,
                file: Some(path.to_path_buf()),
                entry_index: None,
                entry_id: None,
                field: None,
                message: format!("invalid JSON syntax: {err}"),
            });
            return (Vec::new(), Vec::new(), diagnostics);
        }
    };

    let Some(obj) = root.as_object() else {
        diagnostics.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: None,
            entry_id: None,
            field: None,
            message: "JSON overlay root must be an object".to_string(),
        });
        return (Vec::new(), Vec::new(), diagnostics);
    };

    let disables = extract_json_disables(path, obj, &mut diagnostics, sev);
    let mut entries = Vec::new();

    if let Some(raw_arr) = obj.get(collection_key) {
        match raw_arr.as_array() {
            Some(items) => {
                let total = items.len();
                let limit = total.min(MAX_OVERLAY_ENTRIES);
                if total > MAX_OVERLAY_ENTRIES {
                    diagnostics.push(OverlayDiagnostic::warning(
                        Some(path),
                        format!(
                            "overlay has {total} entries; truncating to {MAX_OVERLAY_ENTRIES} limit"
                        ),
                    ));
                }
                for (idx, item) in items.iter().take(limit).enumerate() {
                    let hint_id = item
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string);
                    match serde_json::from_value::<T>(item.clone()) {
                        Ok(parsed) => {
                            let entry_diags = validate_entry_safety(path, idx, &parsed, strict);
                            if entry_diags.is_empty() {
                                entries.push(parsed);
                            } else {
                                diagnostics.extend(entry_diags);
                            }
                        }
                        Err(err) => {
                            diagnostics.push(OverlayDiagnostic {
                                severity: sev,
                                file: Some(path.to_path_buf()),
                                entry_index: Some(idx),
                                entry_id: hint_id,
                                field: None,
                                message: format!("malformed entry skipped: {err}"),
                            });
                        }
                    }
                }
            }
            None => {
                diagnostics.push(OverlayDiagnostic {
                    severity: sev,
                    file: Some(path.to_path_buf()),
                    entry_index: None,
                    entry_id: None,
                    field: Some(collection_key.to_string()),
                    message: format!("expected array for '{collection_key}'"),
                });
            }
        }
    }

    (entries, disables, diagnostics)
}

fn parse_json_layer_strict<T>(
    path: &Path,
    content: &str,
    collection_key: &str,
    known_top_keys: &[&str],
    known_entry_keys: &[&str],
) -> (Vec<T>, Vec<String>, Vec<OverlayDiagnostic>)
where
    T: OverlayEntry + DeserializeOwned,
{
    let (entries, disables, mut diags) = parse_json_layer::<T>(path, content, collection_key, true);
    if let Ok(serde_json::Value::Object(obj)) = serde_json::from_str::<serde_json::Value>(content) {
        if !known_top_keys.is_empty() {
            for key in obj.keys() {
                if key != "disable"
                    && key != collection_key
                    && !known_top_keys.contains(&key.as_str())
                {
                    diags.push(
                        OverlayDiagnostic::warning(
                            Some(path),
                            format!("unknown top-level key '{key}'"),
                        )
                        .with_field(key.clone()),
                    );
                }
            }
        }
        if !known_entry_keys.is_empty()
            && let Some(items) = obj
                .get(collection_key)
                .and_then(serde_json::Value::as_array)
        {
            for (idx, item) in items.iter().take(MAX_OVERLAY_ENTRIES).enumerate() {
                if let Some(entry_obj) = item.as_object() {
                    let hint_id = entry_obj
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string);
                    for key in entry_obj.keys() {
                        if !known_entry_keys.contains(&key.as_str()) {
                            diags.push(
                                OverlayDiagnostic::warning(
                                    Some(path),
                                    format!("unknown entry key '{key}'"),
                                )
                                .with_entry(idx, hint_id.clone())
                                .with_field(key.clone()),
                            );
                        }
                    }
                }
            }
        }
    }
    (entries, disables, diags)
}

fn extract_json_disables(
    path: &Path,
    obj: &serde_json::Map<String, serde_json::Value>,
    diagnostics: &mut Vec<OverlayDiagnostic>,
    sev: OverlaySeverity,
) -> Vec<String> {
    let mut out = Vec::new();
    let Some(raw) = obj.get("disable") else {
        return out;
    };
    let Some(arr) = raw.as_array() else {
        diagnostics.push(OverlayDiagnostic {
            severity: sev,
            file: Some(path.to_path_buf()),
            entry_index: None,
            entry_id: None,
            field: Some("disable".to_string()),
            message: "expected array of strings for 'disable'".to_string(),
        });
        return out;
    };
    for (idx, val) in arr.iter().enumerate() {
        if let Some(s) = val.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        } else {
            diagnostics.push(OverlayDiagnostic {
                severity: sev,
                file: Some(path.to_path_buf()),
                entry_index: Some(idx),
                entry_id: None,
                field: Some("disable".to_string()),
                message: "disable entry must be a string, skipping".to_string(),
            });
        }
    }
    out
}

/// Minimal OPML 2.0 feed entry for Feedly/Miniflux import and export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpmlFeed {
    /// Display title (`title` or `text` attribute).
    pub title: String,
    /// Feed XML URL (`xmlUrl` attribute).
    pub xml_url: String,
    /// Optional website HTML URL (`htmlUrl` attribute).
    pub html_url: Option<String>,
    /// Optional enclosing folder/category name.
    pub category: Option<String>,
}

/// Parses `<outline>` feed entries from an OPML 2.0 XML document using a streaming
/// `quick-xml` [`Reader`].
///
/// Explicitly rejects `DOCTYPE`/DTD declarations, non-standard XML entity references
/// (anything beyond `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, and numeric character
/// references), and element nesting deeper than `16`. Validates every `xmlUrl` (and
/// optional `htmlUrl`) via [`validate_public_http_url`]; invalid/SSRF entries emit
/// warnings and are skipped. Caps output at [`MAX_OVERLAY_ENTRIES`].
#[must_use]
pub fn parse_opml_feeds(xml: &str) -> (Vec<OpmlFeed>, Vec<OverlayDiagnostic>) {
    const MAX_OPML_DEPTH: usize = 16;

    let input = xml.trim_start_matches('\u{FEFF}');
    let mut reader = Reader::from_str(input);
    let mut feeds = Vec::new();
    let mut diagnostics = Vec::new();
    let mut category_stack: Vec<Option<String>> = Vec::new();
    let mut element_depth = 0usize;

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::DocType(_)) => {
                return (
                    Vec::new(),
                    vec![OverlayDiagnostic::warning(
                        None,
                        "OPML input rejected: DTD/ENTITY declarations are forbidden",
                    )],
                );
            }
            Ok(Event::GeneralRef(entity)) => {
                if !is_allowed_xml_entity(entity.as_ref()) {
                    return (
                        Vec::new(),
                        vec![OverlayDiagnostic::warning(
                            None,
                            format!(
                                "OPML input rejected: forbidden entity reference '&{};'",
                                entity.as_ref()
                            ),
                        )],
                    );
                }
            }
            Ok(Event::Start(ref e)) => {
                element_depth += 1;
                if element_depth > MAX_OPML_DEPTH {
                    diagnostics.push(OverlayDiagnostic::warning(
                        None,
                        format!("OPML nesting exceeds maximum depth {MAX_OPML_DEPTH}"),
                    ));
                    return (feeds, diagnostics);
                }
                if e.name().as_ref().eq_ignore_ascii_case("outline") {
                    match process_opml_outline(
                        e,
                        false,
                        &mut feeds,
                        &mut category_stack,
                        &mut diagnostics,
                    ) {
                        OutlineAction::Continue => {}
                        OutlineAction::Stop => break,
                        OutlineAction::Reject(msg) => {
                            return (Vec::new(), vec![OverlayDiagnostic::warning(None, msg)]);
                        }
                    }
                }
            }
            Ok(Event::Empty(ref e)) => {
                if element_depth >= MAX_OPML_DEPTH {
                    diagnostics.push(OverlayDiagnostic::warning(
                        None,
                        format!("OPML nesting exceeds maximum depth {MAX_OPML_DEPTH}"),
                    ));
                    return (feeds, diagnostics);
                }
                if e.name().as_ref().eq_ignore_ascii_case("outline") {
                    match process_opml_outline(
                        e,
                        true,
                        &mut feeds,
                        &mut category_stack,
                        &mut diagnostics,
                    ) {
                        OutlineAction::Continue => {}
                        OutlineAction::Stop => break,
                        OutlineAction::Reject(msg) => {
                            return (Vec::new(), vec![OverlayDiagnostic::warning(None, msg)]);
                        }
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                element_depth = element_depth.saturating_sub(1);
                if e.name().as_ref().eq_ignore_ascii_case("outline") {
                    category_stack.pop();
                }
            }
            Ok(_) => {}
            Err(err) => {
                diagnostics.push(OverlayDiagnostic::warning(
                    None,
                    format!("OPML XML parse error: {err}"),
                ));
                break;
            }
        }
    }

    (feeds, diagnostics)
}

enum OutlineAction {
    Continue,
    Stop,
    Reject(String),
}

fn is_allowed_xml_entity(name: &str) -> bool {
    matches!(name, "amp" | "lt" | "gt" | "quot" | "apos") || name.starts_with('#')
}

fn process_opml_outline(
    e: &BytesStart<'_>,
    self_closing: bool,
    feeds: &mut Vec<OpmlFeed>,
    category_stack: &mut Vec<Option<String>>,
    diagnostics: &mut Vec<OverlayDiagnostic>,
) -> OutlineAction {
    let mut xml_url: Option<String> = None;
    let mut html_url: Option<String> = None;
    let mut title_attr: Option<String> = None;
    let mut text_attr: Option<String> = None;

    for attr_res in e.attributes() {
        let attr = match attr_res {
            Ok(a) => a,
            Err(err) => {
                diagnostics.push(OverlayDiagnostic::warning(
                    None,
                    format!("invalid OPML attribute: {err}"),
                ));
                continue;
            }
        };
        let value = match attr.normalized_value(XmlVersion::Implicit1_0) {
            Ok(v) => v.into_owned(),
            Err(err) => {
                return OutlineAction::Reject(format!(
                    "OPML input rejected: forbidden entity or invalid attribute value ({err})"
                ));
            }
        };
        if value.is_empty() {
            continue;
        }
        let key = attr.key.as_ref();
        if key.eq_ignore_ascii_case("xmlurl") {
            xml_url = Some(value);
        } else if key.eq_ignore_ascii_case("htmlurl") {
            html_url = Some(value);
        } else if key.eq_ignore_ascii_case("title") {
            title_attr = Some(value);
        } else if key.eq_ignore_ascii_case("text") {
            text_attr = Some(value);
        }
    }

    let text = title_attr.or(text_attr);

    if let Some(feed_url) = xml_url {
        if feeds.len() >= MAX_OVERLAY_ENTRIES {
            diagnostics.push(OverlayDiagnostic::warning(
                None,
                format!("OPML exceeds {MAX_OVERLAY_ENTRIES} entries; truncating"),
            ));
            return OutlineAction::Stop;
        }
        if let Err(err) = validate_public_http_url(&feed_url) {
            diagnostics.push(
                OverlayDiagnostic::warning(
                    None,
                    format!("rejected OPML xmlUrl '{feed_url}': {err}"),
                )
                .with_field("xmlUrl"),
            );
            if !self_closing {
                category_stack.push(None);
            }
            return OutlineAction::Continue;
        }
        let validated_html = html_url.and_then(|u| {
            if validate_public_http_url(&u).is_ok() {
                Some(u)
            } else {
                diagnostics.push(
                    OverlayDiagnostic::warning(None, format!("dropped unsafe OPML htmlUrl '{u}'"))
                        .with_field("htmlUrl"),
                );
                None
            }
        });
        let category = category_stack.iter().rev().find_map(|c| c.clone());
        feeds.push(OpmlFeed {
            title: text.unwrap_or_else(|| feed_url.clone()),
            xml_url: feed_url,
            html_url: validated_html,
            category,
        });
        if !self_closing {
            category_stack.push(None);
        }
    } else if !self_closing {
        category_stack.push(text);
    }

    OutlineAction::Continue
}

/// Exports [`OpmlFeed`] entries as a valid OPML 2.0 XML document.
#[must_use]
pub fn export_opml_feeds(title: &str, feeds: &[OpmlFeed]) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<opml version=\"2.0\">\n");
    out.push_str("  <head>\n");
    out.push_str(&format!("    <title>{}</title>\n", escape_xml(title)));
    out.push_str("  </head>\n");
    out.push_str("  <body>\n");

    let mut uncategorized = Vec::new();
    let mut cat_order: Vec<String> = Vec::new();
    let mut by_cat: HashMap<String, Vec<&OpmlFeed>> = HashMap::new();

    for feed in feeds {
        if let Some(cat) = feed.category.as_deref().filter(|c| !c.trim().is_empty()) {
            let key = cat.trim().to_string();
            if !by_cat.contains_key(&key) {
                cat_order.push(key.clone());
            }
            by_cat.entry(key).or_default().push(feed);
        } else {
            uncategorized.push(feed);
        }
    }

    for feed in uncategorized {
        write_opml_outline(&mut out, feed, "    ");
    }

    for cat in cat_order {
        let escaped_cat = escape_xml(&cat);
        out.push_str(&format!(
            "    <outline text=\"{escaped_cat}\" title=\"{escaped_cat}\">\n"
        ));
        if let Some(list) = by_cat.get(&cat) {
            for feed in list {
                write_opml_outline(&mut out, feed, "      ");
            }
        }
        out.push_str("    </outline>\n");
    }

    out.push_str("  </body>\n");
    out.push_str("</opml>\n");
    out
}

fn write_opml_outline(out: &mut String, feed: &OpmlFeed, indent: &str) {
    let title = escape_xml(&feed.title);
    let xml_url = escape_xml(&feed.xml_url);
    let html_attr = feed
        .html_url
        .as_deref()
        .map(|u| format!(" htmlUrl=\"{}\"", escape_xml(u)))
        .unwrap_or_default();
    out.push_str(&format!(
        "{indent}<outline type=\"rss\" text=\"{title}\" title=\"{title}\" xmlUrl=\"{xml_url}\"{html_attr} />\n"
    ));
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// Overlay file basename for BYO custom source definitions (`custom.toml` / `custom.json`).
pub const CUSTOM_SOURCES_OVERLAY_NAME: &str = "custom";

/// HTTP method permitted for BYO custom sources (read-only `GET` or opt-in `POST` JSON body).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum CustomSourceMethod {
    /// HTTP GET (default).
    #[default]
    #[serde(alias = "get")]
    Get,
    /// Read-only HTTP POST with JSON body template.
    #[serde(alias = "post")]
    Post,
}

impl CustomSourceMethod {
    /// Returns the uppercase HTTP method token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

/// Response parsing format for BYO custom sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CustomSourceFormat {
    /// Auto-detect from `Content-Type` header and leading payload bytes.
    #[default]
    Auto,
    /// JSON API response (optional `jaq` filter + fallback field mapper).
    Json,
    /// RSS 2.0 XML feed.
    Rss,
    /// Atom 1.0 XML feed.
    Atom,
    /// HTML page (optional CSS selector or Markdown extraction).
    Html,
    /// Plain text / Markdown response.
    Text,
}

impl CustomSourceFormat {
    /// Returns the canonical lowercase format token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Json => "json",
            Self::Rss => "rss",
            Self::Atom => "atom",
            Self::Html => "html",
            Self::Text => "text",
        }
    }
}

/// Authentication mode for BYO custom sources (secrets are never stored in TOML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomSourceAuthMode {
    /// Unauthenticated public endpoint.
    #[default]
    None,
    /// `Authorization: Bearer <secret>`.
    Bearer,
    /// Custom HTTP header `<header_name>: <secret>`.
    Header,
    /// `Authorization: Basic <base64(secret)>`.
    Basic,
    /// URL query parameter `<param_name>=<secret>`.
    QueryParam,
    /// `Cookie: <secret>`.
    Cookie,
    /// JSON body field `<param_name>: <secret>` for POST requests.
    ApiKeyBody,
    /// URL path segment replacing `{api_key}` placeholder.
    ApiKeyPath,
}

impl CustomSourceAuthMode {
    /// Returns the canonical lowercase snake_case auth mode token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Bearer => "bearer",
            Self::Header => "header",
            Self::Basic => "basic",
            Self::QueryParam => "query_param",
            Self::Cookie => "cookie",
            Self::ApiKeyBody => "api_key_body",
            Self::ApiKeyPath => "api_key_path",
        }
    }
}

/// Declarative BYO custom source specification loaded from `sources/custom.toml` or
/// `BS_SOURCES_DIR` / OS config dir `beast-search/sources/custom.toml`.
///
/// Never stores raw API keys, bearer tokens, or cookies: credentials are referenced via
/// `auth_ref` (`bs auth set source:<id>`) or `api_key_env` (env var name only).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct CustomSourceSpec {
    /// Unique identifier matching `[a-z0-9][a-z0-9_-]{0,63}`.
    pub id: String,
    /// Optional human-readable display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Logical domain tag (`news`, `jobs`, `papers`, `datasets`, `markets`, `custom`, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Static endpoint URL (used when `query_url` is absent or query is empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// URL template supporting URL-encoded `{query}` and `{limit}` placeholders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query_url: Option<String>,
    /// HTTP method (`GET` default, or read-only `POST` with JSON body).
    #[serde(default)]
    pub method: CustomSourceMethod,
    /// Optional JSON body template for read-only `POST` requests (`{query}` JSON-escaped, `{limit}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_template: Option<String>,
    /// Optional `Content-Type` header for `POST` requests (defaults to `application/json`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Optional non-secret static HTTP headers (sensitive auth headers are rejected by validation).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    /// Authentication mode resolved from `auth_ref` or `api_key_env`.
    #[serde(default)]
    pub auth: CustomSourceAuthMode,
    /// Custom header name used when `auth = "header"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_name: Option<String>,
    /// Query parameter name used when `auth = "query_param"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param_name: Option<String>,
    /// Credential ID stored in `bs auth` (e.g. `"source:my-api"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_ref: Option<String>,
    /// Environment variable name supplying the credential (never a raw secret).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    /// Response format (`auto`, `json`, `rss`, `atom`, `html`, `text`).
    #[serde(default)]
    pub format: CustomSourceFormat,
    /// Optional sandboxed `jaq` filter applied to JSON responses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jq: Option<String>,
    /// Optional CSS selector applied to HTML responses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_selector: Option<String>,
    /// Whether this custom source is enabled (defaults to `true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

impl CustomSourceSpec {
    /// Returns `true` unless explicitly disabled (`enabled = Some(false)`).
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled.unwrap_or(true)
    }

    /// Returns the effective target URL for `query` and `limit` (rendering `{query}` and `{limit}`
    /// when `query_url` is configured).
    #[must_use]
    pub fn resolve_target_url(&self, query: &str, limit: usize) -> Option<String> {
        if let Some(tpl) = self
            .query_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Some(render_query_template(tpl, query, limit));
        }
        self.url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|u| render_query_template(u, query, limit))
    }

    /// Returns custom header names that carry auth secrets (to redact/strip on cross-origin redirect).
    #[must_use]
    pub fn sensitive_header_names(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if self.auth == CustomSourceAuthMode::Header
            && let Some(name) = self
                .header_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            out.push(name);
        }
        out
    }

    /// Returns custom query parameter names that carry auth secrets (to redact/strip on cross-origin redirect).
    #[must_use]
    pub fn sensitive_param_names(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if self.auth == CustomSourceAuthMode::QueryParam
            && let Some(name) = self
                .param_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            out.push(name);
        }
        out
    }
}

impl OverlayEntry for CustomSourceSpec {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if let Some(u) = self.url.as_deref().filter(|s| !s.trim().is_empty()) {
            out.push(u);
        }
        if let Some(q) = self.query_url.as_deref().filter(|s| !s.trim().is_empty()) {
            out.push(q);
        }
        out
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

/// Percent-encodes `raw` per RFC 3986 unreserved characters (`A-Z`, `a-z`, `0-9`, `-`, `_`, `.`, `~`).
#[must_use]
pub fn url_encode_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

/// Renders `{query}` (URL-encoded) and `{limit}` placeholders in a URL template.
#[must_use]
pub fn render_query_template(template: &str, query: &str, limit: usize) -> String {
    let encoded_query = url_encode_component(query);
    let limit_str = limit.to_string();
    template
        .replace("{query}", &encoded_query)
        .replace("{limit}", &limit_str)
}

/// Renders `{query}` (JSON string content escaped) and `{limit}` in a POST JSON body template.
#[must_use]
pub fn render_json_body_template(template: &str, query: &str, limit: usize) -> String {
    let quoted = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_string());
    let escaped_inner = quoted
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(&quoted);
    let limit_str = limit.to_string();
    template
        .replace("{query}", escaped_inner)
        .replace("{limit}", &limit_str)
}

/// Validates a [`CustomSourceSpec`] for identifier syntax, SSRF URL safety, header hygiene
/// (no raw secrets in TOML), auth parameter completeness, and `api_key_env` identifier syntax.
///
/// # Errors
///
/// Returns a list of human-readable validation error strings.
pub fn validate_custom_source_spec(spec: &CustomSourceSpec) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if crate::auth::validate_source_id(&spec.id).is_err() {
        errors.push(format!(
            "invalid custom source id '{}': expected [a-z0-9][a-z0-9_-]{{0,63}}",
            spec.id
        ));
    }

    let has_url = spec.url.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_query_url = spec
        .query_url
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if !has_url && !has_query_url {
        errors.push("custom source must define at least one of 'url' or 'query_url'".to_string());
    }

    if let Some(u) = spec.url.as_deref().filter(|s| !s.trim().is_empty()) {
        let rendered = render_query_template(u, "test", 5);
        if let Err(err) = validate_public_http_url(&rendered) {
            errors.push(format!("rejected 'url' ({u}): {err}"));
        }
    }
    if let Some(qu) = spec.query_url.as_deref().filter(|s| !s.trim().is_empty()) {
        let rendered = render_query_template(qu, "test", 5);
        if let Err(err) = validate_public_http_url(&rendered) {
            errors.push(format!("rejected 'query_url' ({qu}): {err}"));
        }
    }

    if spec.auth == CustomSourceAuthMode::Header
        && spec
            .header_name
            .as_deref()
            .is_none_or(|h| h.trim().is_empty())
    {
        errors.push("auth = 'header' requires a non-empty 'header_name'".to_string());
    }
    if spec.auth == CustomSourceAuthMode::QueryParam
        && spec
            .param_name
            .as_deref()
            .is_none_or(|p| p.trim().is_empty())
    {
        errors.push("auth = 'query_param' requires a non-empty 'param_name'".to_string());
    }

    if let Some(hdr) = spec.header_name.as_deref()
        && (hdr.contains('\r') || hdr.contains('\n'))
    {
        errors.push("header_name must not contain CR or LF characters".to_string());
    }
    if let Some(prm) = spec.param_name.as_deref()
        && (prm.contains('\r') || prm.contains('\n'))
    {
        errors.push("param_name must not contain CR or LF characters".to_string());
    }

    if let Some(env_name) = spec.api_key_env.as_deref().filter(|s| !s.trim().is_empty())
        && !is_valid_env_var_name(env_name)
    {
        errors.push(format!(
            "invalid api_key_env '{env_name}': expected env var name matching [A-Za-z_][A-Za-z0-9_]*"
        ));
    }
    if let Some(auth_ref) = spec.auth_ref.as_deref().filter(|s| !s.trim().is_empty()) {
        let lower = auth_ref.trim().to_ascii_lowercase();
        let valid_source_ref = lower
            .strip_prefix(crate::auth::SOURCE_AUTH_PREFIX)
            .is_some_and(|rest| crate::auth::validate_source_id(rest).is_ok());
        if !valid_source_ref {
            errors.push(format!(
                "invalid auth_ref '{auth_ref}': expected 'source:<id>' matching [a-z0-9][a-z0-9_-]{{0,63}}"
            ));
        }
    }

    for key in spec.headers.keys() {
        if key.contains('\r') || key.contains('\n') {
            errors.push(format!(
                "header name must not contain CR or LF characters: {:?}",
                key
            ));
            continue;
        }
        let lower = key.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "authorization"
                | "proxy-authorization"
                | "cookie"
                | "x-api-key"
                | "api-key"
                | "apikey"
                | "auth-key"
                | "host"
                | "content-length"
                | "transfer-encoding"
                | "x-auth-token"
                | "x-access-token"
                | "x-secret-key"
                | "private-token"
                | "x-gitlab-token"
                | "x-goog-api-key"
                | "ocp-apim-subscription-key"
                | "x-subscription-token"
        ) {
            errors.push(format!(
                "refusing sensitive static header '{key}' in TOML; use auth_ref or api_key_env instead"
            ));
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Computes a non-secret SHA-256 hex cache-key fingerprint incorporating auth mode, credential
/// fingerprint (`account_hash`), HTTP method, format, and `jq`/`css_selector` filter.
///
/// Guarantees raw secrets are never placed into cache keys.
#[must_use]
pub fn custom_source_cache_fingerprint(spec: &CustomSourceSpec, cred_hash: Option<&str>) -> String {
    let canonical = format!(
        "id={}\nmethod={}\nauth={}\nhdr={}\nprm={}\ncred={}\nfmt={}\njq={}\ncss={}",
        spec.id,
        spec.method.as_str(),
        spec.auth.as_str(),
        spec.header_name.as_deref().unwrap_or(""),
        spec.param_name.as_deref().unwrap_or(""),
        cred_hash.unwrap_or("none"),
        spec.format.as_str(),
        spec.jq.as_deref().unwrap_or(""),
        spec.css_selector.as_deref().unwrap_or(""),
    );
    sha256_hex(canonical.as_bytes())
}

/// Loads BYO custom source specs from `<dir>/custom.json` and `<dir>/custom.toml`.
#[must_use]
pub fn load_custom_sources(dir: &Path) -> LoadedOverlay<CustomSourceSpec> {
    load_overlay_dir::<CustomSourceSpec>(dir, CUSTOM_SOURCES_OVERLAY_NAME, "sources", Vec::new())
}

/// Loads BYO custom source specs from `BS_SOURCES_DIR` or the platform user config dir
/// (`beast-search/sources/custom.toml`). Does not auto-load untrusted `./sources/custom.toml`
/// from the current working directory.
#[must_use]
pub fn load_custom_sources_default() -> LoadedOverlay<CustomSourceSpec> {
    let Some(user_dir) = resolve_sources_dir() else {
        return LoadedOverlay {
            items: Vec::new(),
            disabled_ids: Vec::new(),
            diagnostics: Vec::new(),
        };
    };
    load_custom_sources(&user_dir)
}

/// Looks up a custom source spec by ID (case-insensitive).
#[must_use]
pub fn find_custom_source<'a>(
    sources: &'a [CustomSourceSpec],
    id: &str,
) -> Option<&'a CustomSourceSpec> {
    let needle = id.trim();
    sources.iter().find(|s| s.id.eq_ignore_ascii_case(needle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
    struct TestSource {
        id: String,
        url: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        api_key_env: Option<String>,
    }

    impl TestSource {
        fn new(id: &str, url: &str) -> Self {
            Self {
                id: id.to_string(),
                url: url.to_string(),
                label: None,
                api_key_env: None,
            }
        }
    }

    impl OverlayEntry for TestSource {
        fn id(&self) -> &str {
            &self.id
        }

        fn urls(&self) -> Vec<&str> {
            vec![self.url.as_str()]
        }

        fn api_key_env(&self) -> Option<&str> {
            self.api_key_env.as_deref()
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bs_core_overlay_{name}_{}_{}",
            std::process::id(),
            seq
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // 1. Missing directory / missing file
    #[test]
    fn case_01_missing_dir_and_file() {
        let missing = std::env::temp_dir().join(format!(
            "bs_core_overlay_missing_{}_{}",
            std::process::id(),
            TEST_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let defaults = vec![TestSource::new("a", "https://example.com/a")];
        let loaded = load_overlay_dir(&missing, "rss", "sources", defaults.clone());
        assert_eq!(loaded.items, defaults);
        assert!(loaded.diagnostics.is_empty());
    }

    // 2. Empty file, comment-only TOML, and UTF-8 BOM
    #[test]
    fn case_02_empty_comment_and_bom() {
        let dir = temp_dir("empty_bom");
        std::fs::write(dir.join("rss.json"), "\u{FEFF}   \n").unwrap();
        std::fs::write(dir.join("rss.toml"), "\u{FEFF}# comment only\n   \n").unwrap();
        let defaults = vec![TestSource::new("d", "https://example.com/d")];
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults.clone());
        assert_eq!(loaded.items, defaults);
        assert!(loaded.diagnostics.is_empty());

        std::fs::write(
            dir.join("rss.toml"),
            "\u{FEFF}[[sources]]\nid = \"bom\"\nurl = \"https://example.com/bom\"\n",
        )
        .unwrap();
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults);
        assert_eq!(loaded.items.len(), 2);
        assert!(loaded.items.iter().any(|s| s.id == "bom"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 3. Path is a directory
    #[test]
    fn case_03_path_is_directory() {
        let dir = temp_dir("is_dir");
        std::fs::create_dir_all(dir.join("rss.toml")).unwrap();
        let defaults = vec![TestSource::new("d", "https://example.com/d")];
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults.clone());
        assert_eq!(loaded.items, defaults);
        assert_eq!(loaded.diagnostics.len(), 1);
        assert!(loaded.diagnostics[0].message.contains("directory"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 4. Oversized (> 2 MiB)
    #[test]
    fn case_04_oversized_file_rejected() {
        let dir = temp_dir("oversized");
        let path = dir.join("rss.toml");
        let big = "# ".to_string() + &"x".repeat(MAX_OVERLAY_BYTES + 128);
        std::fs::write(&path, big).unwrap();
        let defaults = vec![TestSource::new("d", "https://example.com/d")];
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults.clone());
        assert_eq!(loaded.items, defaults);
        assert_eq!(loaded.diagnostics.len(), 1);
        assert!(loaded.diagnostics[0].message.contains("limit"));

        let report = validate_overlay_file::<TestSource>(&path, "sources", &[], &[], &[]);
        assert!(report.has_errors());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 5. Broken syntax (TOML & JSON)
    #[test]
    fn case_05_broken_syntax() {
        let dir = temp_dir("broken_syntax");
        std::fs::write(dir.join("rss.json"), "{ not valid json").unwrap();
        std::fs::write(dir.join("rss.toml"), "[[sources\nid = broken").unwrap();
        let defaults = vec![TestSource::new("d", "https://example.com/d")];
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults.clone());
        assert_eq!(loaded.items, defaults);
        assert_eq!(loaded.diagnostics.len(), 2);

        let report =
            validate_overlay_file::<TestSource>(&dir.join("rss.toml"), "sources", &[], &[], &[]);
        assert!(report.has_errors());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 6. Partial corruption: 1 valid + 1 malformed entry
    #[test]
    fn case_06_partial_corruption_skips_bad_entry() {
        let dir = temp_dir("partial");
        std::fs::write(
            dir.join("rss.toml"),
            r#"
[[sources]]
id = "good"
url = "https://example.com/good"

[[sources]]
id = "bad"
# missing required url field
"#,
        )
        .unwrap();
        let loaded = load_overlay_dir::<TestSource>(&dir, "rss", "sources", vec![]);
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.items[0].id, "good");
        assert_eq!(loaded.diagnostics.len(), 1);
        assert_eq!(loaded.diagnostics[0].entry_id.as_deref(), Some("bad"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 7. Unknown extra keys ignored at runtime, warned in strict validate
    #[test]
    fn case_07_unknown_extra_keys() {
        let dir = temp_dir("unknown_keys");
        let path = dir.join("rss.toml");
        std::fs::write(
            &path,
            r#"
extra_top = true

[[sources]]
id = "s1"
url = "https://example.com/s1"
future_field = "hello"
"#,
        )
        .unwrap();
        let loaded = load_overlay_dir::<TestSource>(&dir, "rss", "sources", vec![]);
        assert_eq!(loaded.items.len(), 1);
        assert!(loaded.diagnostics.is_empty());

        let report = validate_overlay_file::<TestSource>(
            &path,
            "sources",
            &["disable", "sources"],
            &["id", "url", "label", "api_key_env"],
            &[],
        );
        assert!(!report.has_errors());
        assert_eq!(report.warnings().len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 8. ID override + disable tombstone incl. nonexistent ID
    #[test]
    fn case_08_override_and_disable_tombstone() {
        let dir = temp_dir("tombstone");
        let path = dir.join("rss.toml");
        std::fs::write(
            &path,
            r#"
disable = ["drop_me", "does_not_exist"]

[[sources]]
id = "keep"
url = "https://example.com/override"
label = "overridden"
"#,
        )
        .unwrap();
        let defaults = vec![
            TestSource::new("keep", "https://example.com/default"),
            TestSource::new("drop_me", "https://example.com/drop"),
        ];
        let loaded = load_overlay_dir(&dir, "rss", "sources", defaults);
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.items[0].url, "https://example.com/override");
        assert_eq!(loaded.items[0].label.as_deref(), Some("overridden"));
        assert!(loaded.diagnostics.is_empty());

        let report =
            validate_overlay_file::<TestSource>(&path, "sources", &[], &[], &["keep", "drop_me"]);
        assert!(!report.has_errors());
        assert!(
            report
                .warnings()
                .iter()
                .any(|w| w.message.contains("does_not_exist"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 9. .toml over .json precedence (defaults < .json < .toml < CLI)
    #[test]
    fn case_09_toml_over_json_and_cli_precedence() {
        let dir = temp_dir("precedence");
        std::fs::write(
            dir.join("rss.json"),
            r#"{"sources":[{"id":"x","url":"https://example.com/json","label":"json"}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("rss.toml"),
            "[[sources]]\nid = \"x\"\nurl = \"https://example.com/toml\"\nlabel = \"toml\"\n",
        )
        .unwrap();
        let defaults = vec![TestSource::new("x", "https://example.com/default")];
        let mut loaded = load_overlay_dir(&dir, "rss", "sources", defaults);
        assert_eq!(loaded.items[0].label.as_deref(), Some("toml"));

        let mut cli = TestSource::new("x", "https://example.com/cli");
        cli.label = Some("cli".to_string());
        apply_cli_overrides(&mut loaded, vec![cli], &[]);
        assert_eq!(loaded.items[0].label.as_deref(), Some("cli"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 10. SSRF URLs rejected individually while valid entries survive
    #[test]
    fn case_10_ssrf_urls_rejected_individually() {
        let dir = temp_dir("ssrf");
        std::fs::write(
            dir.join("rss.toml"),
            r#"
[[sources]]
id = "ok"
url = "https://example.com/feed.xml"

[[sources]]
id = "meta"
url = "http://169.254.169.254/latest/meta-data/"

[[sources]]
id = "userinfo"
url = "https://user:pass@example.com/feed.xml"

[[sources]]
id = "hex"
url = "http://0x7f000001/feed.xml"

[[sources]]
id = "raw_secret"
url = "https://example.com/s"
api_key_env = "sk-not-an-env-var"
"#,
        )
        .unwrap();
        let loaded = load_overlay_dir::<TestSource>(&dir, "rss", "sources", vec![]);
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.items[0].id, "ok");
        assert_eq!(loaded.diagnostics.len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 11. > 5,000 entry cap truncated safely
    #[test]
    fn case_11_entry_cap_truncated_safely() {
        let dir = temp_dir("entry_cap");
        let count = MAX_OVERLAY_ENTRIES + 25;
        let mut json = String::from("{\"sources\":[");
        for i in 0..count {
            if i > 0 {
                json.push(',');
            }
            json.push_str(&format!(
                "{{\"id\":\"s{i}\",\"url\":\"https://example.com/{i}\"}}"
            ));
        }
        json.push_str("]}");
        std::fs::write(dir.join("rss.json"), json).unwrap();

        let loaded = load_overlay_dir::<TestSource>(&dir, "rss", "sources", vec![]);
        assert_eq!(loaded.items.len(), MAX_OVERLAY_ENTRIES);
        assert!(
            loaded
                .diagnostics
                .iter()
                .any(|d| d.message.contains("truncating"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_hygiene_and_unicity_key() {
        let a = "https://Example.COM/article/?utm_source=x&fbclid=1&gclid=2&mc_eid=3&ref=tw&id=9#s";
        let b = "https://example.com/article?id=9";
        assert_eq!(strip_tracking_params(a).as_deref(), Some(b));
        assert_eq!(url_unicity_key(a), url_unicity_key(b));
        assert_eq!(url_unicity_key("file:///etc/passwd"), None);
    }

    #[test]
    fn resolve_sources_dir_env_override_and_default() {
        let custom = resolve_sources_dir_from(Some("D:\\my-sources"), Some(Path::new("C:\\cfg")));
        assert_eq!(custom, Some(PathBuf::from("D:\\my-sources")));
        let fallback = resolve_sources_dir_from(Some("   "), Some(Path::new("C:\\cfg")));
        assert_eq!(
            fallback,
            Some(
                PathBuf::from("C:\\cfg")
                    .join("beast-search")
                    .join("sources")
            )
        );
    }

    #[test]
    fn validate_detects_duplicate_ids() {
        let dir = temp_dir("dup_ids");
        let path = dir.join("rss.toml");
        std::fs::write(
            &path,
            r#"
[[sources]]
id = "dup"
url = "https://example.com/1"

[[sources]]
id = "dup"
url = "https://example.com/2"
"#,
        )
        .unwrap();
        let report = validate_overlay_file::<TestSource>(&path, "sources", &[], &[], &[]);
        assert!(!report.has_errors());
        assert!(
            report
                .warnings()
                .iter()
                .any(|w| w.message.contains("duplicate"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn opml_roundtrip_and_ssrf_filtering() {
        let feeds = vec![
            OpmlFeed {
                title: "Tech & Rust".to_string(),
                xml_url: "https://example.com/rust.xml".to_string(),
                html_url: Some("https://example.com/".to_string()),
                category: Some("Dev".to_string()),
            },
            OpmlFeed {
                title: "Root Feed".to_string(),
                xml_url: "https://example.org/rss".to_string(),
                html_url: None,
                category: None,
            },
        ];
        let xml = export_opml_feeds("My Feeds", &feeds);
        let (parsed, diags) = parse_opml_feeds(&xml);
        assert!(diags.is_empty());
        assert_eq!(parsed.len(), 2);
        assert!(
            parsed
                .iter()
                .any(|f| f.title == "Tech & Rust" && f.category.as_deref() == Some("Dev"))
        );

        let evil = r#"<opml version="2.0"><body>
            <outline text="Bad" xmlUrl="http://169.254.169.254/latest/meta-data/" />
            <outline text="Good" xmlUrl="https://example.com/feed.xml" />
        </body></opml>"#;
        let (safe, evil_diags) = parse_opml_feeds(evil);
        assert_eq!(safe.len(), 1);
        assert_eq!(evil_diags.len(), 1);
    }

    #[test]
    fn opml_rejects_doctype_declarations() {
        let dtd = r#"<?xml version="1.0"?>
<!DOCTYPE opml SYSTEM "http://evil.example/bomb.dtd">
<opml version="2.0"><body>
  <outline text="Good" xmlUrl="https://example.com/feed.xml" />
</body></opml>"#;
        let (feeds, diags) = parse_opml_feeds(dtd);
        assert!(feeds.is_empty());
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("DTD/ENTITY"));
    }

    #[test]
    fn opml_rejects_entity_expansion_in_text_and_attributes() {
        let body_entity = r#"<?xml version="1.0"?>
<opml version="2.0"><head><title>&lol;</title></head><body>
  <outline text="Good" xmlUrl="https://example.com/feed.xml" />
</body></opml>"#;
        let (feeds, diags) = parse_opml_feeds(body_entity);
        assert!(feeds.is_empty());
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("entity"));

        let attr_entity = r#"<?xml version="1.0"?>
<opml version="2.0"><body>
  <outline text="&foo;" xmlUrl="https://example.com/feed.xml" />
</body></opml>"#;
        let (feeds2, diags2) = parse_opml_feeds(attr_entity);
        assert!(feeds2.is_empty());
        assert_eq!(diags2.len(), 1);
        assert!(diags2[0].message.contains("entity"));

        let dtd_entity = r#"<?xml version="1.0"?>
<!DOCTYPE opml [<!ENTITY lol "lol">]>
<opml version="2.0"><body><outline text="&lol;" xmlUrl="https://example.com/f.xml" /></body></opml>"#;
        let (feeds3, diags3) = parse_opml_feeds(dtd_entity);
        assert!(feeds3.is_empty());
        assert!(!diags3.is_empty());
    }

    #[test]
    fn opml_rejects_depth_17_nesting_bomb_and_allows_depth_16() {
        // 16 total open elements: opml(1) + body(2) + 13 folder outlines(3..=15) + leaf empty(16)
        let mut ok_xml = String::from(r#"<opml version="2.0"><body>"#);
        for i in 0..13 {
            ok_xml.push_str(&format!(r#"<outline text="f{i}">"#));
        }
        ok_xml.push_str(r#"<outline text="Leaf" xmlUrl="https://example.com/leaf.xml" />"#);
        for _ in 0..13 {
            ok_xml.push_str("</outline>");
        }
        ok_xml.push_str("</body></opml>");
        let (ok_feeds, ok_diags) = parse_opml_feeds(&ok_xml);
        assert_eq!(ok_feeds.len(), 1);
        assert!(ok_diags.is_empty(), "depth 16 should pass: {ok_diags:?}");

        // 17 nested open elements: opml(1) + body(2) + 15 folder outlines(3..=17)
        let mut bomb_xml = String::from(r#"<opml version="2.0"><body>"#);
        for i in 0..15 {
            bomb_xml.push_str(&format!(r#"<outline text="f{i}">"#));
        }
        bomb_xml.push_str(r#"<outline text="Leaf" xmlUrl="https://example.com/leaf.xml" />"#);
        for _ in 0..15 {
            bomb_xml.push_str("</outline>");
        }
        bomb_xml.push_str("</body></opml>");
        let (bomb_feeds, bomb_diags) = parse_opml_feeds(&bomb_xml);
        assert!(bomb_feeds.is_empty());
        assert_eq!(bomb_diags.len(), 1);
        assert!(bomb_diags[0].message.contains("maximum depth 16"));
    }

    #[test]
    fn custom_source_spec_template_validation_and_fingerprint() {
        let rendered = render_query_template(
            "https://api.example.com/search?q={query}&n={limit}",
            "rust async & more",
            7,
        );
        assert_eq!(
            rendered,
            "https://api.example.com/search?q=rust%20async%20%26%20more&n=7"
        );
        let body = render_json_body_template(r#"{"q":"{query}","limit":{limit}}"#, "a\"b\\c", 10);
        assert_eq!(body, r#"{"q":"a\"b\\c","limit":10}"#);

        let mut spec = CustomSourceSpec {
            id: "my-news".to_string(),
            domain: Some("news".to_string()),
            query_url: Some("https://api.example.com/news?q={query}&limit={limit}".to_string()),
            auth: CustomSourceAuthMode::Header,
            header_name: Some("X-Vendor-Key".to_string()),
            auth_ref: Some("source:my-news".to_string()),
            format: CustomSourceFormat::Json,
            jq: Some(".items[]".to_string()),
            ..CustomSourceSpec::default()
        };
        assert!(validate_custom_source_spec(&spec).is_ok());

        let fp1 = custom_source_cache_fingerprint(&spec, Some("abcd1234"));
        let fp2 = custom_source_cache_fingerprint(&spec, Some("deadbeef"));
        assert_ne!(fp1, fp2);
        assert!(!fp1.contains("abcd1234"));

        // Sensitive raw header in TOML must be rejected.
        spec.headers
            .insert("Authorization".to_string(), "Bearer raw".to_string());
        let errs = validate_custom_source_spec(&spec).expect_err("raw auth header rejected");
        assert!(errs.iter().any(|e| e.contains("Authorization")));
    }

    #[test]
    fn load_custom_sources_from_toml_roundtrip() {
        let dir = temp_dir("custom_sources");
        std::fs::write(
            dir.join("custom.toml"),
            r#"
[[sources]]
id = "acme-jobs"
name = "Acme Jobs API"
domain = "jobs"
query_url = "https://jobs.example.com/api?q={query}&limit={limit}"
method = "GET"
auth = "bearer"
auth_ref = "source:acme-jobs"
format = "json"
jq = ".results[]"
"#,
        )
        .unwrap();
        let loaded = load_custom_sources(&dir);
        assert_eq!(loaded.items.len(), 1);
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert_eq!(loaded.items[0].id, "acme-jobs");
        assert_eq!(loaded.items[0].auth, CustomSourceAuthMode::Bearer);
        assert_eq!(loaded.items[0].format, CustomSourceFormat::Json);
        assert!(find_custom_source(&loaded.items, "ACME-JOBS").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
