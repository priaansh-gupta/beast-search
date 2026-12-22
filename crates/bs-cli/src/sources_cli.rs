#![forbid(unsafe_code)]
//! `bs config sources` subcommand handlers (`list`, `init`, `validate`, `import-opml`, `export-opml`)
//! and safe open-access document download/extraction helpers for `bs papers` and `bs books`.

use std::path::{Path, PathBuf};

use bs_core::error::{BeastError, Result};
use bs_core::fs_atomic::atomic_write_with_backup;
use bs_core::overlay::{
    MAX_OVERLAY_BYTES, OpmlFeed, OverlayEntry, OverlaySeverity, export_opml_feeds,
    load_overlay_dir, parse_opml_feeds, resolve_sources_dir, validate_overlay_file,
};
use bs_core::ssrf::validate_public_http_url;
use bs_core::traits::{FetchRequest, Fetcher};
use bs_extract::docs_bin::{
    DEFAULT_MAX_COMPRESSED_BYTES, ExtractLimits, detect_doc_kind, extract_binary_doc_with_limits,
};
use serde::{Deserialize, Serialize};

/// All 14 supported overlay source names.
pub const OVERLAY_NAMES: &[&str] = &[
    "news", "jobs", "forums", "startups", "media", "papers", "datasets", "books", "ui", "fonts",
    "colors", "apis", "free", "skills",
];

/// Generic overlay entry used for `bs config sources list|validate|import-opml|export-opml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GenericOverlayEntry {
    /// Stable entry ID.
    #[serde(default)]
    pub id: String,
    /// Optional human-readable name or title.
    #[serde(default)]
    pub name: Option<String>,
    /// Optional display title (used by RSS/OPML news overlays).
    #[serde(default)]
    pub title: Option<String>,
    /// Primary feed or API URL.
    #[serde(default)]
    pub url: Option<String>,
    /// Optional HTML site URL.
    #[serde(default)]
    pub html_url: Option<String>,
    /// Optional feed XML URL.
    #[serde(default)]
    pub xml_url: Option<String>,
    /// Optional category/folder.
    #[serde(default)]
    pub category: Option<String>,
    /// Optional environment variable name supplying an API key.
    #[serde(default)]
    pub api_key_env: Option<String>,
    /// Optional enable toggle.
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl OverlayEntry for GenericOverlayEntry {
    fn id(&self) -> &str {
        &self.id
    }

    fn urls(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if let Some(u) = self.url.as_deref() {
            out.push(u);
        }
        if let Some(u) = self.xml_url.as_deref() {
            out.push(u);
        }
        if let Some(u) = self.html_url.as_deref() {
            out.push(u);
        }
        out
    }

    fn api_key_env(&self) -> Option<&str> {
        self.api_key_env.as_deref()
    }
}

const KNOWN_TOP_KEYS: &[&str] = &["sources", "disable", "version"];
const KNOWN_ENTRY_KEYS: &[&str] = &[
    "id",
    "name",
    "title",
    "url",
    "html_url",
    "xml_url",
    "category",
    "api_key_env",
    "enabled",
];

fn validate_overlay_name(name: &str) -> Result<String> {
    let norm = name.trim().to_ascii_lowercase();
    if OVERLAY_NAMES.contains(&norm.as_str()) {
        Ok(norm)
    } else {
        Err(BeastError::Config(format!(
            "unknown overlay source '{name}' (expected one of: {})",
            OVERLAY_NAMES.join(", ")
        )))
    }
}

fn effective_sources_dir() -> Result<PathBuf> {
    if let Some(dir) = resolve_sources_dir() {
        return Ok(dir);
    }
    let cfg_path = crate::config::default_config_path()?;
    let base = cfg_path.parent().ok_or_else(|| {
        BeastError::Config("could not determine OS config directory for sources".to_string())
    })?;
    Ok(base.join("sources"))
}

fn starter_template(name: &str) -> String {
    match name {
        "news" => format!(
            "# Beast Search overlay: news ({name}.toml)\n# Additive custom RSS/Atom feeds. Disable built-ins by ID with `disable = [...]`.\n\n# disable = []\n\n# [[sources]]\n# id = \"custom-rust-blog\"\n# title = \"Custom Rust Blog\"\n# url = \"https://blog.rust-lang.org/feed.xml\"\n# category = \"rust\"\n# enabled = true\n"
        ),
        _ => format!(
            "# Beast Search overlay: {name} ({name}.toml)\n# Additive custom source definitions. Never put raw API secrets here — use `api_key_env`.\n\n# disable = []\n\n# [[sources]]\n# id = \"custom-{name}-1\"\n# name = \"Custom {name} source\"\n# url = \"https://example.com/api\"\n# category = \"{name}\"\n# api_key_env = \"MY_SOURCE_API_KEY\"\n# enabled = true\n"
        ),
    }
}

/// Lists active overlay files, entry counts, and load warnings (`bs config sources list`).
pub fn run_sources_list() -> Result<()> {
    let dir = effective_sources_dir()?;
    println!("sources dir: {}", dir.display());
    if !dir.exists() {
        println!("(no overlay directory created yet; run `bs config sources init <name>`)");
        return Ok(());
    }
    let mut found = 0usize;
    for name in OVERLAY_NAMES {
        let toml_path = dir.join(format!("{name}.toml"));
        let json_path = dir.join(format!("{name}.json"));
        let has_toml = toml_path.is_file();
        let has_json = json_path.is_file();
        if !has_toml && !has_json {
            continue;
        }
        found += 1;
        let loaded = load_overlay_dir::<GenericOverlayEntry>(&dir, name, "sources", Vec::new());
        let files: Vec<&str> = [
            if has_toml { Some("toml") } else { None },
            if has_json { Some("json") } else { None },
        ]
        .into_iter()
        .flatten()
        .collect();
        let warnings = loaded.diagnostics.len();
        println!(
            "- {name}: {} entries ({}) [warnings={warnings}]",
            loaded.items.len(),
            files.join("+")
        );
        for d in &loaded.diagnostics {
            eprintln!("  warn [{name}] {:?}: {}", d.severity, d.message);
        }
    }
    if found == 0 {
        println!("(no active overlay files; run `bs config sources init <name>`)");
    }
    Ok(())
}

/// Writes a commented starter `<name>.toml` template atomically (`bs config sources init <name>`).
pub fn run_sources_init(name: &str) -> Result<PathBuf> {
    let norm = validate_overlay_name(name)?;
    let dir = effective_sources_dir()?;
    let target = dir.join(format!("{norm}.toml"));
    let template = starter_template(&norm);
    atomic_write_with_backup(&target, &template)?;
    println!("initialized {}", target.display());
    Ok(target)
}

/// Strictly validates one or all overlay files (`bs config sources validate [name]`).
///
/// Returns an `Err` (non-zero exit) ONLY on explicit `validate` when any error diagnostic occurs.
pub fn run_sources_validate(name: Option<&str>) -> Result<()> {
    let dir = effective_sources_dir()?;
    let targets: Vec<String> = match name {
        Some(n) => vec![validate_overlay_name(n)?],
        None => OVERLAY_NAMES
            .iter()
            .filter(|n| {
                dir.join(format!("{n}.toml")).exists() || dir.join(format!("{n}.json")).exists()
            })
            .map(|s| (*s).to_string())
            .collect(),
    };

    if targets.is_empty() {
        println!("no overlay files found in {}", dir.display());
        return Ok(());
    }

    let mut error_count = 0usize;
    let mut warning_count = 0usize;
    for target in &targets {
        let mut checked_any = false;
        for ext in ["toml", "json"] {
            let path = dir.join(format!("{target}.{ext}"));
            if !path.exists() && name.is_none() {
                continue;
            }
            if !path.exists() && ext == "json" && checked_any {
                continue;
            }
            if !path.exists() && ext == "toml" && dir.join(format!("{target}.json")).exists() {
                continue;
            }
            checked_any = true;
            let report = validate_overlay_file::<GenericOverlayEntry>(
                &path,
                "sources",
                KNOWN_TOP_KEYS,
                KNOWN_ENTRY_KEYS,
                &[],
            );
            let mut file_errors = 0usize;
            for d in &report.diagnostics {
                match d.severity {
                    OverlaySeverity::Error => {
                        file_errors += 1;
                        error_count += 1;
                        eprintln!("error [{}]: {}", path.display(), d.message);
                    }
                    OverlaySeverity::Warning => {
                        warning_count += 1;
                        eprintln!("warn  [{}]: {}", path.display(), d.message);
                    }
                }
            }
            if file_errors == 0 {
                println!("ok    {}", path.display());
            }
        }
    }

    if error_count > 0 {
        return Err(BeastError::Config(format!(
            "overlay validation failed: {error_count} error(s), {warning_count} warning(s)"
        )));
    }
    println!(
        "validation passed ({} overlay(s), {warning_count} warning(s))",
        targets.len()
    );
    Ok(())
}

/// Imports OPML 2.0 feeds into `news.toml` atomically (`bs config sources import-opml <file>`).
pub fn run_sources_import_opml(file: &Path) -> Result<()> {
    let meta = std::fs::metadata(file).map_err(|e| {
        BeastError::Config(format!("failed to stat OPML file {}: {e}", file.display()))
    })?;
    if meta.len() > MAX_OVERLAY_BYTES as u64 {
        return Err(BeastError::Config(format!(
            "OPML file {} exceeds {} byte cap",
            file.display(),
            MAX_OVERLAY_BYTES
        )));
    }
    let xml = std::fs::read_to_string(file).map_err(|e| {
        BeastError::Config(format!("failed to read OPML file {}: {e}", file.display()))
    })?;
    let (feeds, diags) = parse_opml_feeds(&xml);
    for d in &diags {
        eprintln!("warn [opml] {:?}: {}", d.severity, d.message);
    }
    let dir = effective_sources_dir()?;
    let target = dir.join("news.toml");

    #[derive(Serialize, Deserialize, Default)]
    struct NewsOverlayDoc {
        #[serde(default)]
        disable: Vec<String>,
        #[serde(default)]
        sources: Vec<GenericOverlayEntry>,
    }

    let mut doc = if target.is_file() {
        let raw = std::fs::read_to_string(&target).unwrap_or_default();
        toml::from_str::<NewsOverlayDoc>(&raw).unwrap_or_default()
    } else {
        NewsOverlayDoc::default()
    };

    let mut added = 0usize;
    for (idx, feed) in feeds.iter().enumerate() {
        let exists = doc
            .sources
            .iter()
            .any(|s| s.url.as_deref() == Some(feed.xml_url.as_str()));
        if exists {
            continue;
        }
        let id = format!(
            "opml-{}",
            sanitize_filename_stem(&feed.title, &format!("feed-{}", idx + 1))
        );
        doc.sources.push(GenericOverlayEntry {
            id,
            name: None,
            title: Some(feed.title.clone()),
            url: Some(feed.xml_url.clone()),
            html_url: feed.html_url.clone(),
            xml_url: Some(feed.xml_url.clone()),
            category: feed.category.clone(),
            api_key_env: None,
            enabled: Some(true),
        });
        added += 1;
    }

    let rendered = toml::to_string_pretty(&doc)
        .map_err(|e| BeastError::Config(format!("failed to serialize news.toml: {e}")))?;
    atomic_write_with_backup(&target, &rendered)?;
    println!(
        "imported {added} new feed(s) ({} parsed, {} warning(s)) into {}",
        feeds.len(),
        diags.len(),
        target.display()
    );
    Ok(())
}

/// Exports active `news` overlay feeds to an OPML 2.0 file (`bs config sources export-opml <file>`).
pub fn run_sources_export_opml(file: &Path) -> Result<()> {
    let dir = effective_sources_dir()?;
    let loaded = load_overlay_dir::<GenericOverlayEntry>(&dir, "news", "sources", Vec::new());
    let mut feeds = Vec::new();
    for entry in loaded.items {
        let Some(xml_url) = entry.xml_url.or(entry.url) else {
            continue;
        };
        feeds.push(OpmlFeed {
            title: entry
                .title
                .or(entry.name)
                .unwrap_or_else(|| entry.id.clone()),
            xml_url,
            html_url: entry.html_url,
            category: entry.category,
        });
    }
    let xml = export_opml_feeds("Beast Search News Feeds", &feeds);
    atomic_write_with_backup(file, &xml)?;
    println!("exported {} feed(s) to {}", feeds.len(), file.display());
    Ok(())
}

/// Sanitizes an arbitrary title/slug into a safe local filename stem.
#[must_use]
pub fn sanitize_filename_stem(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 64 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// Downloads a legal open-access document URL (SSRF-checked, capped at 32 MiB),
/// optionally writes it atomically to `download_dir`, and optionally extracts Markdown via `bs_extract::docs_bin`.
pub async fn download_or_extract_oa_doc(
    fetcher: &dyn Fetcher,
    url: &str,
    title: &str,
    download_dir: Option<&Path>,
    extract_md: bool,
) -> Result<(Option<PathBuf>, Option<String>)> {
    let validated = validate_public_http_url(url)
        .map_err(|e| BeastError::Config(format!("rejected OA URL '{url}': {e}")))?;
    let safe_url = validated.url.to_string();

    let mut req = FetchRequest::get(&safe_url);
    req.allow_fallbacks = true;
    req.solve_challenges = false;
    req.negotiate_markdown = false;
    req.timeout_ms = 30_000;

    let resp = fetcher.fetch(req).await?;
    if resp.body.len() > DEFAULT_MAX_COMPRESSED_BYTES {
        return Err(BeastError::Config(format!(
            "downloaded document from {safe_url} exceeds 32 MiB limit ({} bytes)",
            resp.body.len()
        )));
    }

    let hint_path = Path::new(safe_url.split('?').next().unwrap_or(&safe_url));
    let kind = detect_doc_kind(hint_path, &resp.body);
    let ext = match kind {
        bs_extract::docs_bin::DocKind::Pdf => "pdf",
        bs_extract::docs_bin::DocKind::Epub => "epub",
        bs_extract::docs_bin::DocKind::Docx => "docx",
        bs_extract::docs_bin::DocKind::Pptx => "pptx",
        bs_extract::docs_bin::DocKind::Xlsx => "xlsx",
        bs_extract::docs_bin::DocKind::Odt => "odt",
        bs_extract::docs_bin::DocKind::Ods => "ods",
        bs_extract::docs_bin::DocKind::Zip => "zip",
        bs_extract::docs_bin::DocKind::Unknown => "bin",
    };

    let saved_path = if let Some(dir) = download_dir {
        std::fs::create_dir_all(dir)?;
        let stem = sanitize_filename_stem(title, "document");
        let dest = dir.join(format!("{stem}.{ext}"));
        let tmp = dir.join(format!(".{stem}.{}.tmp", std::process::id()));
        std::fs::write(&tmp, &resp.body)?;
        if dest.exists() {
            let _ = std::fs::remove_file(&dest);
        }
        std::fs::rename(&tmp, &dest)?;
        Some(dest)
    } else {
        None
    };

    let extracted_md = if extract_md && kind.is_supported() {
        let limits = ExtractLimits::default();
        match extract_binary_doc_with_limits(&resp.body, kind, limits) {
            Ok(doc) => Some(doc.markdown),
            Err(e) => return Err(BeastError::ExtractionFailed(e)),
        }
    } else {
        None
    };

    Ok((saved_path, extracted_md))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_filename_stem_strips_traversal_and_symbols() {
        assert_eq!(
            sanitize_filename_stem("../../Evil Paper: 2026?!", "doc"),
            "evil-paper-2026"
        );
        assert_eq!(sanitize_filename_stem("!!!", "fallback"), "fallback");
    }

    #[test]
    fn validate_overlay_name_accepts_all_14() {
        assert_eq!(OVERLAY_NAMES.len(), 14);
        for name in OVERLAY_NAMES {
            assert_eq!(validate_overlay_name(name).unwrap(), *name);
        }
        assert!(validate_overlay_name("nonexistent").is_err());
    }
}
