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
use bs_core::packs::{
    PackFetchResult, PackManifest, PackTier, TIER_A_MAX_COMPRESSED_BYTES, fetch_tier_b_pack,
    is_allowed_tier_a_spdx, is_valid_pin, load_tier_a_pack_bytes, parse_pack_manifest_toml,
    validate_pack_manifest,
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

/// All 12 declarative zero-key registry/pack names.
pub const PACK_NAMES: &[&str] = &[
    "ats",
    "feeds",
    "markets",
    "trade",
    "startup-directories",
    "privacy_grades",
    "threat_feeds",
    "finance",
    "leads",
    "legal",
    "safety",
    "weather",
];

/// Returns the deduplicated union of [`OVERLAY_NAMES`] (14) and [`PACK_NAMES`] (12) = 26 entries.
#[must_use]
pub fn all_source_names() -> Vec<&'static str> {
    let mut out = Vec::with_capacity(OVERLAY_NAMES.len() + PACK_NAMES.len());
    for name in OVERLAY_NAMES {
        if !out.contains(name) {
            out.push(*name);
        }
    }
    for name in PACK_NAMES {
        if !out.contains(name) {
            out.push(*name);
        }
    }
    out
}

/// 40-zero placeholder SHA rejected by strict verification.
const ZERO_SHA: &str = "0000000000000000000000000000000000000000";

/// Standard zstd frame magic bytes (`0x28 0xB5 0x2F 0xFD`).
const ZSTD_MAGIC: &[u8; 4] = &[0x28, 0xB5, 0x2F, 0xFD];

/// Returns `true` when `BS_OFFLINE` is set to a truthy value (`1`, `true`, `yes`, `on`).
#[must_use]
pub fn env_offline_enabled() -> bool {
    std::env::var("BS_OFFLINE")
        .map(|v| is_truthy_offline(&v))
        .unwrap_or(false)
}

fn is_truthy_offline(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Validates a parsed [`PackManifest`] strictly (all errors collected):
/// - real `owner/repo@<40-hex-sha>` pins (rejects `0{40}` and `placeholder/`)
/// - no `placeholder/` slug in `refresh_url` or `mirrors`
/// - Tier-A SPDX strictly in `{CC0-1.0, Unlicense, US-Gov-PD}`
/// - `tier_a_max_compressed_bytes <= 15_728_640` bytes
/// - SSRF checks and unique IDs via [`validate_pack_manifest`]
fn validate_manifest_strict(manifest: &PackManifest) -> Vec<String> {
    let mut errors = Vec::new();
    if manifest.tier_a_max_compressed_bytes > TIER_A_MAX_COMPRESSED_BYTES {
        errors.push(format!(
            "tier_a_max_compressed_bytes ({}) exceeds 15 MiB ceiling ({TIER_A_MAX_COMPRESSED_BYTES})",
            manifest.tier_a_max_compressed_bytes
        ));
    }

    for entry in &manifest.packs {
        let id = entry.id.trim();
        let pin = entry.pin.trim();
        if let Some((repo, sha)) = pin.split_once('@') {
            if sha.eq_ignore_ascii_case(ZERO_SHA) {
                errors.push(format!(
                    "pack '{id}': placeholder 40-zero SHA rejected ({pin})"
                ));
            }
            if let Some((owner, _)) = repo.split_once('/')
                && owner.eq_ignore_ascii_case("placeholder")
            {
                errors.push(format!(
                    "pack '{id}': placeholder/ owner slug rejected ({pin})"
                ));
            }
        }
        if !is_valid_pin(pin) {
            errors.push(format!(
                "pack '{id}': invalid pin '{pin}' (expected owner/repo@<40-hex-sha>)"
            ));
        }
        if let Some(ref url) = entry.refresh_url
            && url.to_ascii_lowercase().contains("placeholder/")
        {
            errors.push(format!(
                "pack '{id}': placeholder/ slug rejected in refresh_url '{url}'"
            ));
        }
        for mirror in &entry.mirrors {
            if mirror.to_ascii_lowercase().contains("placeholder/") {
                errors.push(format!(
                    "pack '{id}': placeholder/ slug rejected in mirror '{mirror}'"
                ));
            }
        }
        if entry.tier == PackTier::TierA && !is_allowed_tier_a_spdx(&entry.spdx) {
            errors.push(format!(
                "pack '{id}': disallowed Tier-A SPDX '{}' (allowed: CC0-1.0, Unlicense, US-Gov-PD)",
                entry.spdx
            ));
        }
    }

    if let Err(e) = validate_pack_manifest(manifest) {
        let msg = e.to_string();
        if !errors.iter().any(|existing| existing == &msg) {
            errors.push(msg);
        }
    }

    errors
}

/// Summary returned by [`verify_sources`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcesVerifyReport {
    /// Directory inspected.
    pub sources_dir: PathBuf,
    /// Whether `sources_dir` existed on disk.
    pub dir_exists: bool,
    /// Total known user overlay names (`OVERLAY_NAMES.len() == 14`).
    pub overlay_count: usize,
    /// Total known declarative pack/registry names (`PACK_NAMES.len() == 12`).
    pub pack_count: usize,
    /// User overlay files present in `sources_dir`.
    pub overlays_present: Vec<String>,
    /// Declarative pack TOML files present in `sources_dir`.
    pub packs_present: Vec<String>,
    /// Whether a `pack_manifest.toml` was found and passed validation.
    pub manifest_valid: Option<bool>,
    /// Number of declared packs when a manifest was validated.
    pub manifest_pack_count: usize,
    /// Number of Tier-A packs declared in the manifest (when present).
    pub tier_a_pack_count: usize,
    /// Aggregate compressed bytes of local Tier-A pack archives found on disk.
    pub tier_a_total_bytes: usize,
    /// Enforced aggregate Tier-A compressed byte ceiling (`<= 15_728_640`).
    pub tier_a_max_bytes: usize,
    /// Number of local Tier-A pack files checked for integrity.
    pub tier_a_integrity_checked: usize,
    /// Whether all local Tier-A packs passed size and `ruzstd`/frame integrity checks.
    pub tier_a_integrity_valid: bool,
    /// Non-fatal or validation error diagnostics.
    pub diagnostics: Vec<String>,
}

/// Summary returned by [`sync_sources`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcesSyncReport {
    /// Total known user overlay names (`OVERLAY_NAMES.len() == 14`).
    pub overlay_count: usize,
    /// Total known declarative pack/registry names (`PACK_NAMES.len() == 12`).
    pub pack_count: usize,
    /// Whether `--offline` was active (guaranteed zero network calls).
    pub offline: bool,
    /// Whether `--dry-run` was active (zero writes, zero network calls).
    pub dry_run: bool,
    /// Tier-B packs evaluated/synced.
    pub synced: Vec<PackFetchResult>,
    /// Planned pack IDs (populated in `--dry-run` mode).
    pub planned_ids: Vec<String>,
    /// Packs skipped or missing from cache in `--offline` mode.
    pub skipped: Vec<String>,
}

/// Verifies local overlays, declarative pack TOML presence, and optional `pack_manifest.toml`.
///
/// Never panics or creates files when `sources_dir` is absent.
///
/// # Errors
///
/// Returns [`BeastError::Config`] only if an explicit `manifest_path` cannot be read.
pub fn verify_sources(
    sources_dir: &Path,
    manifest_path: Option<&Path>,
) -> Result<SourcesVerifyReport> {
    let dir_exists = sources_dir.is_dir();
    let mut overlays_present = Vec::new();
    let mut packs_present = Vec::new();
    let mut diagnostics = Vec::new();

    if dir_exists {
        for name in OVERLAY_NAMES {
            if sources_dir.join(format!("{name}.toml")).is_file()
                || sources_dir.join(format!("{name}.json")).is_file()
            {
                overlays_present.push((*name).to_string());
            }
        }
        for name in PACK_NAMES {
            if sources_dir.join(format!("{name}.toml")).is_file() {
                packs_present.push((*name).to_string());
            }
        }
    } else {
        diagnostics.push(format!(
            "sources directory does not exist: {}",
            sources_dir.display()
        ));
    }

    let resolved_manifest = manifest_path.map(PathBuf::from).or_else(|| {
        let candidate = sources_dir.join("pack_manifest.toml");
        candidate.is_file().then_some(candidate)
    });

    let mut manifest_valid = None;
    let mut manifest_pack_count = 0usize;
    let mut tier_a_pack_count = 0usize;
    let mut tier_a_max_bytes = TIER_A_MAX_COMPRESSED_BYTES;
    let mut manifest_dir_for_packs: Option<PathBuf> = None;

    if let Some(mpath) = resolved_manifest {
        manifest_dir_for_packs = mpath.parent().map(PathBuf::from);
        let raw = std::fs::read_to_string(&mpath).map_err(|e| {
            BeastError::Config(format!(
                "failed to read pack manifest {}: {e}",
                mpath.display()
            ))
        })?;
        match parse_pack_manifest_toml(&raw) {
            Ok(manifest) => {
                manifest_pack_count = manifest.packs.len();
                tier_a_pack_count = manifest
                    .packs
                    .iter()
                    .filter(|p| p.tier == PackTier::TierA)
                    .count();
                tier_a_max_bytes = manifest
                    .tier_a_max_compressed_bytes
                    .min(TIER_A_MAX_COMPRESSED_BYTES);
                let errs = validate_manifest_strict(&manifest);
                if errs.is_empty() {
                    manifest_valid = Some(true);
                } else {
                    manifest_valid = Some(false);
                    diagnostics.extend(errs);
                }
            }
            Err(e) => {
                manifest_valid = Some(false);
                diagnostics.push(e.to_string());
            }
        }
    }

    let tier_a_dir = {
        let primary = sources_dir.join("packs_tier_a");
        if primary.is_dir() {
            Some(primary)
        } else {
            manifest_dir_for_packs
                .map(|d| d.join("packs_tier_a"))
                .filter(|d| d.is_dir())
        }
    };

    let mut tier_a_total_bytes = 0usize;
    let mut tier_a_integrity_checked = 0usize;
    let mut tier_a_integrity_valid = true;

    if let Some(packs_dir) = tier_a_dir {
        match std::fs::read_dir(&packs_dir) {
            Ok(rd) => {
                let mut paths: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .filter(|p| {
                        p.is_file()
                            && matches!(
                                p.extension().and_then(|s| s.to_str()),
                                Some("zst" | "zstd" | "pack" | "bspk")
                            )
                    })
                    .collect();
                paths.sort();

                for path in paths {
                    let meta = match std::fs::metadata(&path) {
                        Ok(m) => m,
                        Err(e) => {
                            tier_a_integrity_valid = false;
                            diagnostics.push(format!(
                                "failed to stat Tier-A pack {}: {e}",
                                path.display()
                            ));
                            continue;
                        }
                    };
                    let file_len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
                    tier_a_total_bytes = tier_a_total_bytes.saturating_add(file_len);
                    tier_a_integrity_checked += 1;

                    if file_len > TIER_A_MAX_COMPRESSED_BYTES {
                        tier_a_integrity_valid = false;
                        diagnostics.push(format!(
                            "Tier-A pack {} exceeds 15 MiB ceiling ({file_len} bytes)",
                            path.display()
                        ));
                        continue;
                    }

                    let bytes = match std::fs::read(&path) {
                        Ok(b) => b,
                        Err(e) => {
                            tier_a_integrity_valid = false;
                            diagnostics.push(format!(
                                "failed to read Tier-A pack {}: {e}",
                                path.display()
                            ));
                            continue;
                        }
                    };

                    let is_zst = matches!(
                        path.extension().and_then(|s| s.to_str()),
                        Some("zst" | "zstd")
                    );
                    if is_zst && !bytes.starts_with(ZSTD_MAGIC) {
                        tier_a_integrity_valid = false;
                        diagnostics.push(format!(
                            "Tier-A pack {} missing zstd magic header (0x28B52FFD)",
                            path.display()
                        ));
                        continue;
                    }

                    if let Err(e) = load_tier_a_pack_bytes(&bytes, TIER_A_MAX_COMPRESSED_BYTES) {
                        tier_a_integrity_valid = false;
                        diagnostics.push(format!(
                            "Tier-A pack {} failed integrity check: {e}",
                            path.display()
                        ));
                    }
                }

                if tier_a_total_bytes > tier_a_max_bytes {
                    tier_a_integrity_valid = false;
                    diagnostics.push(format!(
                        "aggregate Tier-A compressed bytes ({tier_a_total_bytes}) exceeds limit ({tier_a_max_bytes})"
                    ));
                }
            }
            Err(e) => {
                tier_a_integrity_valid = false;
                diagnostics.push(format!(
                    "failed to list Tier-A pack directory {}: {e}",
                    packs_dir.display()
                ));
            }
        }
    }

    Ok(SourcesVerifyReport {
        sources_dir: sources_dir.to_path_buf(),
        dir_exists,
        overlay_count: OVERLAY_NAMES.len(),
        pack_count: PACK_NAMES.len(),
        overlays_present,
        packs_present,
        manifest_valid,
        manifest_pack_count,
        tier_a_pack_count,
        tier_a_total_bytes,
        tier_a_max_bytes,
        tier_a_integrity_checked,
        tier_a_integrity_valid,
        diagnostics,
    })
}

/// Synchronizes Tier-B packs declared in `manifest_path` into `cache_dir`.
///
/// Guarantees **zero network calls** when `offline == true`, `BS_OFFLINE` is truthy, or `dry_run == true`.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if `manifest_path` cannot be parsed or fails validation.
pub async fn sync_sources(
    sources_dir: &Path,
    manifest_path: &Path,
    cache_dir: &Path,
    fetcher: Option<&dyn Fetcher>,
    offline: bool,
    dry_run: bool,
) -> Result<SourcesSyncReport> {
    let _ = sources_dir;
    let raw = std::fs::read_to_string(manifest_path).map_err(|e| {
        BeastError::Config(format!(
            "failed to read pack manifest {}: {e}",
            manifest_path.display()
        ))
    })?;
    let manifest = parse_pack_manifest_toml(&raw)
        .map_err(|e| BeastError::Config(format!("invalid pack manifest: {e}")))?;
    let errs = validate_manifest_strict(&manifest);
    if !errs.is_empty() {
        return Err(BeastError::Config(format!(
            "pack manifest validation failed: {}",
            errs.join("; ")
        )));
    }

    let effective_offline = offline || env_offline_enabled();
    let mut report = SourcesSyncReport {
        overlay_count: OVERLAY_NAMES.len(),
        pack_count: PACK_NAMES.len(),
        offline: effective_offline,
        dry_run,
        synced: Vec::new(),
        planned_ids: Vec::new(),
        skipped: Vec::new(),
    };

    let active_fetcher = if effective_offline || dry_run {
        None
    } else {
        fetcher
    };

    for entry in &manifest.packs {
        if entry.tier != PackTier::TierB {
            continue;
        }
        if dry_run {
            report.planned_ids.push(entry.id.clone());
            continue;
        }
        match fetch_tier_b_pack(entry, cache_dir, active_fetcher, effective_offline).await {
            Ok(res) => report.synced.push(res),
            Err(e) => report.skipped.push(format!("{}: {e}", entry.id)),
        }
    }

    Ok(report)
}

fn default_verify_sources_dir(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(d) = explicit {
        return Ok(d.to_path_buf());
    }
    let cwd_sources = PathBuf::from("sources");
    if cwd_sources.join("pack_manifest.toml").is_file() {
        return Ok(cwd_sources);
    }
    effective_sources_dir()
}

fn default_packs_cache_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(d) = explicit {
        return d.to_path_buf();
    }
    if let Some(raw) = std::env::var_os("BS_CACHE_DIR")
        && !raw.is_empty()
    {
        return PathBuf::from(raw).join("packs");
    }
    if let Some(raw) = std::env::var_os("XDG_CACHE_HOME")
        && !raw.is_empty()
    {
        return PathBuf::from(raw).join("beast-search").join("packs");
    }
    if let Some(raw) = std::env::var_os("LOCALAPPDATA")
        && !raw.is_empty()
    {
        return PathBuf::from(raw).join("beast-search").join("packs");
    }
    if let Some(raw) = std::env::var_os("HOME")
        && !raw.is_empty()
    {
        return PathBuf::from(raw)
            .join(".cache")
            .join("beast-search")
            .join("packs");
    }
    std::env::temp_dir().join("beast-search").join("packs")
}

/// CLI handler for `bs sources verify`.
pub fn run_sources_verify(
    dir: Option<&Path>,
    manifest: Option<&Path>,
    as_json: bool,
) -> Result<()> {
    let sources_dir = default_verify_sources_dir(dir)?;
    let report = verify_sources(&sources_dir, manifest)?;
    let failed = report.manifest_valid == Some(false) || !report.tier_a_integrity_valid;

    if as_json {
        let rendered = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string());
        println!("{rendered}");
    } else {
        println!(
            "sources verify: dir={} exists={} overlays={}/{} packs={}/{}",
            report.sources_dir.display(),
            report.dir_exists,
            report.overlays_present.len(),
            report.overlay_count,
            report.packs_present.len(),
            report.pack_count
        );
        if let Some(valid) = report.manifest_valid {
            println!(
                "manifest: valid={valid} declared_packs={} tier_a_packs={}",
                report.manifest_pack_count, report.tier_a_pack_count
            );
        }
        println!(
            "tier-a local packs: checked={} bytes={}/{} valid={}",
            report.tier_a_integrity_checked,
            report.tier_a_total_bytes,
            report.tier_a_max_bytes,
            report.tier_a_integrity_valid
        );
        for diag in &report.diagnostics {
            eprintln!("  diagnostic: {diag}");
        }
    }

    if failed {
        return Err(BeastError::Config(format!(
            "sources verification failed ({} diagnostic(s))",
            report.diagnostics.len()
        )));
    }
    Ok(())
}

/// CLI handler for `bs sources sync`.
pub async fn run_sources_sync(
    dir: Option<&Path>,
    manifest: Option<&Path>,
    cache_dir: Option<&Path>,
    offline: bool,
    dry_run: bool,
    as_json: bool,
) -> Result<()> {
    let sources_dir = default_verify_sources_dir(dir)?;
    let manifest_path = manifest
        .map(PathBuf::from)
        .unwrap_or_else(|| sources_dir.join("pack_manifest.toml"));
    let resolved_cache = default_packs_cache_dir(cache_dir);
    let effective_offline = offline || env_offline_enabled();

    let report = if effective_offline || dry_run {
        sync_sources(
            &sources_dir,
            &manifest_path,
            &resolved_cache,
            None,
            effective_offline,
            dry_run,
        )
        .await?
    } else {
        let svc = crate::wire::build_services(false)?;
        sync_sources(
            &sources_dir,
            &manifest_path,
            &resolved_cache,
            Some(svc.fetcher.as_ref()),
            false,
            false,
        )
        .await?
    };

    if as_json {
        let rendered = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string());
        println!("{rendered}");
    } else {
        println!(
            "sources sync: offline={} dry_run={} synced={} planned={} skipped={}",
            report.offline,
            report.dry_run,
            report.synced.len(),
            report.planned_ids.len(),
            report.skipped.len()
        );
        for id in &report.planned_ids {
            println!("  plan: {id}");
        }
        for res in &report.synced {
            println!(
                "  ok: {} ({} bytes, offline_fallback={})",
                res.id, res.bytes_len, res.offline_fallback
            );
        }
        for s in &report.skipped {
            eprintln!("  skip: {s}");
        }
    }

    Ok(())
}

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
        bs_core::fs_atomic::atomic_write_bytes(&dest, &resp.body)?;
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
        assert_eq!(PACK_NAMES.len(), 12);
        assert_eq!(all_source_names().len(), 26);
        assert!(PACK_NAMES.contains(&"weather"));
        for name in OVERLAY_NAMES {
            assert_eq!(validate_overlay_name(name).unwrap(), *name);
        }
        assert!(validate_overlay_name("nonexistent").is_err());
    }

    #[test]
    fn verify_sources_handles_missing_and_valid_dirs() {
        let missing =
            std::env::temp_dir().join(format!("bs_sources_missing_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        let report_missing = verify_sources(&missing, None).expect("missing dir should not error");
        assert!(!report_missing.dir_exists);
        assert_eq!(report_missing.overlay_count, 14);
        assert_eq!(report_missing.pack_count, 12);
        assert!(report_missing.overlays_present.is_empty());
        assert!(report_missing.packs_present.is_empty());

        let valid = std::env::temp_dir().join(format!("bs_sources_valid_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&valid);
        std::fs::create_dir_all(&valid).expect("mkdir");
        std::fs::write(valid.join("news.toml"), "sources = []\n").expect("write news");
        std::fs::write(valid.join("feeds.toml"), "sources = []\n").expect("write feeds");
        std::fs::write(
            valid.join("pack_manifest.toml"),
            r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "demo-a"
tier = "tier-a"
spdx = "CC0-1.0"
pin = "owner/repo@0123456789abcdef0123456789abcdef01234567"
domain = "feeds"
"#,
        )
        .expect("write manifest");

        let report = verify_sources(&valid, None).expect("valid dir report");
        assert!(report.dir_exists);
        assert_eq!(report.overlay_count, 14);
        assert_eq!(report.pack_count, 12);
        assert_eq!(report.overlays_present, vec!["news".to_string()]);
        assert_eq!(report.packs_present, vec!["feeds".to_string()]);
        assert_eq!(report.manifest_valid, Some(true));
        assert_eq!(report.manifest_pack_count, 1);

        let _ = std::fs::remove_dir_all(&valid);
    }

    #[test]
    fn sync_sources_offline_and_dry_run_make_zero_network_calls() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let dir = std::env::temp_dir().join(format!("bs_sources_sync_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("mkdir");
            let manifest_path = dir.join("pack_manifest.toml");
            let cache_dir = dir.join("cache");
            std::fs::write(
                &manifest_path,
                r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "demo-b"
tier = "tier-b"
spdx = "MIT"
pin = "owner/repo@abcdef0123456789abcdef0123456789abcdef01"
domain = "threat_feeds"
refresh_url = "https://example.com/list.json"
"#,
            )
            .expect("write manifest");

            let dry = sync_sources(&dir, &manifest_path, &cache_dir, None, false, true)
                .await
                .expect("dry run");
            assert!(dry.dry_run);
            assert_eq!(dry.overlay_count, 14);
            assert_eq!(dry.pack_count, 12);
            assert_eq!(dry.planned_ids, vec!["demo-b".to_string()]);
            assert!(!cache_dir.exists());

            let off = sync_sources(&dir, &manifest_path, &cache_dir, None, true, false)
                .await
                .expect("offline run");
            assert!(off.offline);
            assert!(off.synced.is_empty());
            assert_eq!(off.skipped.len(), 1);

            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn verify_sources_rejects_zero_sha_and_placeholder_owner() {
        let dir = std::env::temp_dir().join(format!("bs_sources_badpin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("pack_manifest.toml"),
            r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "zero-sha"
tier = "tier-a"
spdx = "CC0-1.0"
pin = "owner/repo@0000000000000000000000000000000000000000"
domain = "feeds"

[[packs]]
id = "placeholder-owner"
tier = "tier-b"
spdx = "MIT"
pin = "placeholder/startup-launch-list@abcdef0123456789abcdef0123456789abcdef01"
domain = "startup-directories"
refresh_url = "https://example.com/placeholder/list.json"
"#,
        )
        .expect("write manifest");

        let report = verify_sources(&dir, None).expect("report returned");
        assert_eq!(report.manifest_valid, Some(false));
        assert!(
            report.diagnostics.iter().any(|d| d.contains("40-zero SHA")),
            "expected 40-zero SHA diagnostic, got {:?}",
            report.diagnostics
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.contains("placeholder/ owner slug")),
            "expected placeholder/ owner diagnostic, got {:?}",
            report.diagnostics
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.contains("placeholder/ slug rejected in refresh_url")),
            "expected placeholder/ URL diagnostic, got {:?}",
            report.diagnostics
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_sources_rejects_disallowed_tier_a_spdx_and_bad_zstd_magic() {
        let dir = std::env::temp_dir().join(format!("bs_sources_badzst_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let packs_dir = dir.join("packs_tier_a");
        std::fs::create_dir_all(&packs_dir).expect("mkdir");
        std::fs::write(
            dir.join("pack_manifest.toml"),
            r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "bad-spdx"
tier = "tier-a"
spdx = "MIT"
pin = "owner/repo@0123456789abcdef0123456789abcdef01234567"
domain = "feeds"
"#,
        )
        .expect("write manifest");
        std::fs::write(packs_dir.join("corrupt.zst"), b"not-a-zstd-frame").expect("write bad zst");

        let report = verify_sources(&dir, None).expect("report returned");
        assert_eq!(report.manifest_valid, Some(false));
        assert!(!report.tier_a_integrity_valid);
        assert_eq!(report.tier_a_integrity_checked, 1);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.contains("disallowed Tier-A SPDX")),
            "expected disallowed SPDX diagnostic, got {:?}",
            report.diagnostics
        );
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.contains("zstd magic header")),
            "expected zstd magic diagnostic, got {:?}",
            report.diagnostics
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_sources_offline_never_invokes_fetcher() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct PanicFetcher(AtomicUsize);

        #[async_trait::async_trait]
        impl Fetcher for PanicFetcher {
            async fn fetch(&self, _req: FetchRequest) -> Result<bs_core::traits::FetchResponse> {
                self.0.fetch_add(1, Ordering::SeqCst);
                panic!("network fetcher must never be called in --offline mode");
            }
        }

        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async {
            let dir =
                std::env::temp_dir().join(format!("bs_sources_offline_fn_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("mkdir");
            let manifest_path = dir.join("pack_manifest.toml");
            let cache_dir = dir.join("cache");
            std::fs::write(
                &manifest_path,
                r#"
manifest_version = 1
tier_a_max_compressed_bytes = 15728640

[[packs]]
id = "demo-b"
tier = "tier-b"
spdx = "MIT"
pin = "owner/repo@abcdef0123456789abcdef0123456789abcdef01"
domain = "threat_feeds"
refresh_url = "https://example.com/list.json"
"#,
            )
            .expect("write manifest");

            let fetcher = PanicFetcher(AtomicUsize::new(0));
            let report = sync_sources(
                &dir,
                &manifest_path,
                &cache_dir,
                Some(&fetcher),
                true,
                false,
            )
            .await
            .expect("offline sync should succeed with zero network calls");
            assert!(report.offline);
            assert_eq!(fetcher.0.load(Ordering::SeqCst), 0);
            assert!(report.synced.is_empty());
            assert_eq!(report.skipped.len(), 1);

            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn is_truthy_offline_parses_standard_values() {
        assert!(is_truthy_offline("1"));
        assert!(is_truthy_offline("true"));
        assert!(is_truthy_offline(" YES "));
        assert!(is_truthy_offline("on"));
        assert!(!is_truthy_offline("0"));
        assert!(!is_truthy_offline("false"));
        assert!(!is_truthy_offline(""));
    }
}

/// Canonical subcommands supported under `bs sources`.
pub const SOURCES_SUBCOMMANDS: &[&str] = &[
    "add",
    "list",
    "test",
    "remove",
    "verify",
    "sync",
    "catalog",
    "import",
    "import-json",
    "import-openapi",
];

/// GitHub Raw fallback URL for on-demand BYO preset catalog loading (0 bytes in `bs.exe`).
pub const BYO_PRESETS_RAW_URL: &str =
    "https://raw.githubusercontent.com/priaansh-gupta/beast-search/main/catalog/byo_presets.json";

/// GitHub Raw fallback URL for on-demand curated zero-key public APIs catalog loading.
pub const PUBLIC_APIS_RAW_URL: &str = "https://raw.githubusercontent.com/priaansh-gupta/beast-search/main/catalog/public_apis_free.json";

/// Loads `catalog/public_apis_free.json` from local repo checkout, else falls back to GitHub Raw.
pub async fn load_public_apis_catalog_json() -> Result<String> {
    let path = Path::new("catalog").join("public_apis_free.json");
    if path.is_file() {
        return std::fs::read_to_string(&path)
            .map_err(|e| BeastError::Config(format!("failed to read '{}': {e}", path.display())));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent().and_then(Path::parent).and_then(Path::parent)
    {
        let sibling = root.join("catalog").join("public_apis_free.json");
        if sibling.is_file() {
            return std::fs::read_to_string(&sibling).map_err(|e| {
                BeastError::Config(format!("failed to read '{}': {e}", sibling.display()))
            });
        }
    }
    let _ = bs_core::ssrf::validate_public_http_url(PUBLIC_APIS_RAW_URL)?;
    let fetcher = bs_core::fetcher::BeastFetcher::new()
        .map_err(|e| BeastError::Config(format!("failed to initialize HTTP fetcher: {e}")))?;
    let mut req = bs_core::traits::FetchRequest::get(PUBLIC_APIS_RAW_URL);
    req.timeout_ms = 10_000;
    req.max_bytes = 2 * 1024 * 1024;
    req.allow_fallbacks = false;
    let resp = bs_core::traits::Fetcher::fetch(&fetcher, req).await?;
    if resp.status != 200 {
        return Err(BeastError::Config(format!(
            "remote public APIs catalog returned HTTP {} ({PUBLIC_APIS_RAW_URL})",
            resp.status
        )));
    }
    Ok(String::from_utf8_lossy(&resp.body).into_owned())
}

/// Validates the curated zero-key public APIs catalog (`catalog/public_apis_free.json`).
///
/// Enforces unique non-empty IDs, `auth == "none"`, and `https == true` with `https://` URLs.
pub fn validate_public_apis_catalog(raw_json: &str) -> Result<usize> {
    let val: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| BeastError::Config(format!("invalid public APIs catalog JSON: {e}")))?;
    let apis = val
        .get("apis")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            BeastError::Config("public APIs catalog must contain an 'apis' array".to_string())
        })?;
    if apis.is_empty() {
        return Err(BeastError::Config(
            "public APIs catalog 'apis' array must not be empty".to_string(),
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for (idx, entry) in apis.iter().enumerate() {
        let id = entry
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                BeastError::Config(format!("apis[{idx}] is missing a non-empty 'id'"))
            })?;
        if !seen.insert(id.to_ascii_lowercase()) {
            return Err(BeastError::Config(format!(
                "duplicate api id '{id}' in public APIs catalog"
            )));
        }
        let auth = entry
            .get("auth")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim();
        if !auth.eq_ignore_ascii_case("none") {
            return Err(BeastError::Config(format!(
                "apis[{idx}] ('{id}') must have auth='none', got '{auth}'"
            )));
        }
        let https = entry
            .get("https")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let url = entry
            .get("url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim();
        if !https || !url.starts_with("https://") {
            return Err(BeastError::Config(format!(
                "apis[{idx}] ('{id}') must have https=true and an https:// url"
            )));
        }
    }
    Ok(apis.len())
}

/// Loads `catalog/byo_presets.json` from local repo checkout, else falls back to GitHub Raw.
pub async fn load_byo_catalog_json() -> Result<String> {
    let path = Path::new("catalog").join("byo_presets.json");
    if path.is_file() {
        return std::fs::read_to_string(&path)
            .map_err(|e| BeastError::Config(format!("failed to read '{}': {e}", path.display())));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent().and_then(Path::parent).and_then(Path::parent)
    {
        let sibling = root.join("catalog").join("byo_presets.json");
        if sibling.is_file() {
            return std::fs::read_to_string(&sibling).map_err(|e| {
                BeastError::Config(format!("failed to read '{}': {e}", sibling.display()))
            });
        }
    }
    let _ = bs_core::ssrf::validate_public_http_url(BYO_PRESETS_RAW_URL)?;
    let fetcher = bs_core::fetcher::BeastFetcher::new()
        .map_err(|e| BeastError::Config(format!("failed to initialize HTTP fetcher: {e}")))?;
    let mut req = bs_core::traits::FetchRequest::get(BYO_PRESETS_RAW_URL);
    req.timeout_ms = 10_000;
    req.max_bytes = 2 * 1024 * 1024;
    req.allow_fallbacks = false;
    let resp = bs_core::traits::Fetcher::fetch(&fetcher, req).await?;
    if resp.status != 200 {
        return Err(BeastError::Config(format!(
            "remote BYO catalog returned HTTP {} ({BYO_PRESETS_RAW_URL})",
            resp.status
        )));
    }
    Ok(String::from_utf8_lossy(&resp.body).into_owned())
}

/// Formats a structured [`bs_core::error_envelope::ErrorEnvelope`] for an unknown `bs sources`
/// subcommand with fuzzy `did_you_mean` suggestions.
#[must_use]
pub fn unknown_sources_subcommand_envelope(
    subcommand: &str,
) -> bs_core::error_envelope::ErrorEnvelope {
    let matches = bs_core::error_envelope::did_you_mean(subcommand, SOURCES_SUBCOMMANDS, 3, 3);
    let hint = if matches.is_empty() {
        format!("Supported subcommands: {}.", SOURCES_SUBCOMMANDS.join(", "))
    } else {
        format!("Did you mean: {}?", matches.join(", "))
    };
    bs_core::error_envelope::ErrorEnvelope::new(
        "UNKNOWN_SUBCOMMAND",
        format!("unknown sources subcommand '{subcommand}'"),
        false,
        hint,
    )
    .with_did_you_mean(matches)
    .with_field("subcommand")
    .with_retry_example("bs sources list --json")
    .with_exit_code(2)
}

/// Formats a structured [`bs_core::error_envelope::ErrorEnvelope`] for an unknown custom source ID
/// with fuzzy `did_you_mean` suggestions against configured sources.
#[must_use]
pub fn unknown_custom_source_envelope(
    id: &str,
    known_ids: &[String],
) -> bs_core::error_envelope::ErrorEnvelope {
    let refs: Vec<&str> = known_ids.iter().map(String::as_str).collect();
    let matches = bs_core::error_envelope::did_you_mean(id, &refs, 3, 3);
    let hint = if matches.is_empty() {
        "Run `bs sources list --json` to view configured custom sources or `bs sources add <id> --url <url>` to register one.".to_string()
    } else {
        format!("Did you mean: {}?", matches.join(", "))
    };
    bs_core::error_envelope::ErrorEnvelope::new(
        "SOURCE_NOT_FOUND",
        format!("custom source '{id}' not found"),
        false,
        hint,
    )
    .with_did_you_mean(matches)
    .with_field("id")
    .with_retry_example("bs sources list --json")
    .with_exit_code(1)
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CustomSourcesDoc {
    #[serde(default)]
    disable: Vec<String>,
    #[serde(default)]
    sources: Vec<bs_core::overlay::CustomSourceSpec>,
}

fn load_custom_doc(path: &Path) -> Result<CustomSourcesDoc> {
    if !path.is_file() {
        return Ok(CustomSourcesDoc::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| {
        BeastError::Config(format!(
            "failed to read '{}': {e} (check permissions or restore from '{}.bak')",
            path.display(),
            path.display()
        ))
    })?;
    toml::from_str::<CustomSourcesDoc>(&raw).map_err(|e| {
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "CONFIG_PARSE_ERROR",
            format!("failed to parse '{}': {e}", path.display()),
            false,
            format!(
                "Fix the TOML syntax error in '{}' or restore '{}.bak' before adding/removing sources.",
                path.display(),
                path.display()
            ),
        )
        .with_exit_code(2);
        BeastError::Config(env.to_json_string())
    })
}

/// Validates a `catalog/byo_presets.json` manifest.
///
/// Strictly rejects any zero-key entry (`auth == "none"`), missing `auth_ref`,
/// duplicate IDs, or non-HTTPS URLs. Returns the verified preset count.
///
/// # Errors
///
/// Returns [`BeastError::Config`] when any preset violates the API-key-only invariant.
pub fn validate_byo_preset_catalog(raw_json: &str) -> Result<usize> {
    let val: serde_json::Value = serde_json::from_str(raw_json)
        .map_err(|e| BeastError::Config(format!("invalid BYO preset catalog JSON: {e}")))?;
    let presets = val
        .get("presets")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            BeastError::Config("BYO preset catalog must contain a 'presets' array".to_string())
        })?;
    let mut seen = std::collections::HashSet::new();
    for (idx, entry) in presets.iter().enumerate() {
        let id = entry
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                BeastError::Config(format!("presets[{idx}] is missing a non-empty 'id'"))
            })?;
        if !seen.insert(id.to_ascii_lowercase()) {
            return Err(BeastError::Config(format!(
                "duplicate preset id '{id}' in BYO preset catalog"
            )));
        }
        let auth = entry
            .get("auth")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("none")
            .trim();
        if auth.eq_ignore_ascii_case("none") || auth.is_empty() {
            return Err(BeastError::Config(format!(
                "preset '{id}' has auth='none'; zero-key sources belong in sources/*.toml, not byo_presets.json"
            )));
        }
        let auth_ref = entry
            .get("auth_ref")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if auth_ref.is_empty() {
            return Err(BeastError::Config(format!(
                "preset '{id}' is missing required 'auth_ref'"
            )));
        }
        for url_field in ["url", "docs_url"] {
            let u = entry
                .get(url_field)
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            if !u.starts_with("https://") {
                return Err(BeastError::Config(format!(
                    "preset '{id}' field '{url_field}' must be HTTPS (got '{u}')"
                )));
            }
        }
    }
    Ok(presets.len())
}

fn save_custom_doc(path: &Path, doc: &CustomSourcesDoc) -> Result<()> {
    let rendered = toml::to_string_pretty(doc)
        .map_err(|e| BeastError::Config(format!("failed to serialize custom.toml: {e}")))?;
    atomic_write_with_backup(path, &rendered)?;
    Ok(())
}

/// Validates and writes a BYO custom source definition into `<dir>/custom.toml` (`bs sources add`).
///
/// Never writes raw secrets to TOML; credentials must be referenced via `auth_ref` or `api_key_env`.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if validation fails or writing `custom.toml` fails.
pub fn handle_sources_add(
    sources_dir: &Path,
    spec: bs_core::overlay::CustomSourceSpec,
    as_json: bool,
) -> Result<String> {
    if let Err(errs) = crate::custom_source::validate_custom_source_full(&spec) {
        let msg = format!("invalid custom source '{}': {}", spec.id, errs.join("; "));
        if as_json {
            let env = bs_core::error_envelope::ErrorEnvelope::new(
                "INVALID_ARGS",
                msg,
                false,
                "Fix the source specification fields (id, url/query_url, auth_ref/api_key_env, jq) and retry.",
            )
            .with_exit_code(2);
            return Err(BeastError::Config(env.to_json_string()));
        }
        return Err(BeastError::Config(msg));
    }
    let has_cred_ref = spec
        .auth_ref
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || spec
            .api_key_env
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty());
    if spec.auth != bs_core::overlay::CustomSourceAuthMode::None && !has_cred_ref {
        let msg = format!(
            "invalid custom source '{}': auth='{}' requires --auth-ref or --api-key-env",
            spec.id,
            spec.auth.as_str()
        );
        if as_json {
            let env = bs_core::error_envelope::ErrorEnvelope::new(
                "INVALID_ARGS",
                msg,
                false,
                "Pass --auth-ref source:<id> or --api-key-env <ENV_VAR> when --auth is not 'none'.",
            )
            .with_exit_code(2);
            return Err(BeastError::Config(env.to_json_string()));
        }
        return Err(BeastError::Config(msg));
    }

    let path = sources_dir.join(format!(
        "{}.toml",
        bs_core::overlay::CUSTOM_SOURCES_OVERLAY_NAME
    ));
    let mut doc = load_custom_doc(&path)?;
    doc.disable.retain(|d| !d.eq_ignore_ascii_case(&spec.id));
    if let Some(existing) = doc
        .sources
        .iter_mut()
        .find(|s| s.id.eq_ignore_ascii_case(&spec.id))
    {
        *existing = spec.clone();
    } else {
        doc.sources.push(spec.clone());
    }
    save_custom_doc(&path, &doc)?;

    if as_json {
        let payload = serde_json::json!({
            "added": true,
            "path": path.display().to_string(),
            "source": spec,
        });
        Ok(serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string()))
    } else {
        Ok(format!(
            "added custom source '{}' to {}",
            spec.id,
            path.display()
        ))
    }
}

/// Lists configured BYO custom sources from `sources_dir` (`bs sources list`).
#[must_use]
pub fn handle_sources_custom_list(sources_dir: Option<&Path>, as_json: bool) -> String {
    let loaded = match sources_dir {
        Some(dir) => bs_core::overlay::load_custom_sources(dir),
        None => bs_core::overlay::load_custom_sources_default(),
    };
    if as_json {
        let payload = serde_json::json!({
            "count": loaded.items.len(),
            "sources": loaded.items,
            "warnings": loaded
                .diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>(),
        });
        return serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
    }
    if loaded.items.is_empty() {
        return "No custom sources configured. Add one with `bs sources add <id> --url <url>`."
            .to_string();
    }
    let mut lines = Vec::with_capacity(loaded.items.len() + 1);
    lines.push(format!("{} custom source(s):", loaded.items.len()));
    for s in &loaded.items {
        let domain = s.domain.as_deref().unwrap_or("custom");
        let target = s
            .query_url
            .as_deref()
            .or(s.url.as_deref())
            .unwrap_or("(no url)");
        lines.push(format!(
            "- {} [domain={domain} method={} auth={} format={}] {}",
            s.id,
            s.method.as_str(),
            s.auth.as_str(),
            s.format.as_str(),
            bs_core::ssrf::redact_url(target)
        ));
    }
    lines.join("\n")
}

/// Removes a BYO custom source by ID from `<dir>/custom.toml` (`bs sources remove <id>`).
///
/// Emits a structured `SOURCE_NOT_FOUND` error with fuzzy `did_you_mean` suggestions when absent.
///
/// # Errors
///
/// Returns [`BeastError::Config`] if the ID does not exist or writing fails.
pub fn handle_sources_remove(sources_dir: &Path, id: &str, as_json: bool) -> Result<String> {
    let path = sources_dir.join(format!(
        "{}.toml",
        bs_core::overlay::CUSTOM_SOURCES_OVERLAY_NAME
    ));
    let mut doc = load_custom_doc(&path)?;
    let known: Vec<String> = doc.sources.iter().map(|s| s.id.clone()).collect();
    let removed_auth_refs: Vec<String> = doc
        .sources
        .iter()
        .filter(|s| s.id.eq_ignore_ascii_case(id.trim()))
        .filter_map(|s| s.auth_ref.clone())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let before = doc.sources.len();
    doc.sources
        .retain(|s| !s.id.eq_ignore_ascii_case(id.trim()));
    if doc.sources.len() == before {
        let env = unknown_custom_source_envelope(id, &known);
        if as_json {
            return Err(BeastError::Config(env.to_json_string()));
        }
        return Err(BeastError::Config(format!(
            "[{}] {}\nhint: {}",
            env.error.code, env.error.message, env.error.hint
        )));
    }
    save_custom_doc(&path, &doc)?;
    let auth_dir = bs_core::auth::default_auth_dir();
    let keyring = bs_core::auth::OsKeyring::new();
    let mut cleaned_auth_refs = Vec::new();
    for aref in removed_auth_refs {
        let still_used = doc.sources.iter().any(|s| {
            s.auth_ref
                .as_deref()
                .is_some_and(|r| r.trim().eq_ignore_ascii_case(&aref))
        });
        if !still_used && aref.starts_with("source:") {
            let _ = bs_core::auth::remove_auth(&auth_dir, &aref, &keyring);
            cleaned_auth_refs.push(aref);
        }
    }
    if as_json {
        let payload = serde_json::json!({
            "removed": true,
            "id": id.trim(),
            "path": path.display().to_string(),
            "cleaned_auth_refs": cleaned_auth_refs,
        });
        Ok(serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string()))
    } else {
        Ok(format!(
            "removed custom source '{}' from {}",
            id.trim(),
            path.display()
        ))
    }
}

/// Tests a configured BYO custom source by ID (`bs sources test <id>`).
///
/// Emits a structured `SOURCE_NOT_FOUND` error with fuzzy `did_you_mean` suggestions when absent.
///
/// # Errors
///
/// Returns [`BeastError`] if the source ID is missing or execution fails.
#[allow(clippy::too_many_arguments)]
pub async fn handle_sources_test(
    sources_dir: Option<&Path>,
    id: &str,
    query: &str,
    limit: usize,
    fetcher: &dyn Fetcher,
    auth_dir: &Path,
    keyring: &dyn bs_core::auth::KeyringBackend,
    as_json: bool,
) -> Result<String> {
    let loaded = match sources_dir {
        Some(dir) => bs_core::overlay::load_custom_sources(dir),
        None => bs_core::overlay::load_custom_sources_default(),
    };
    let Some(spec) = bs_core::overlay::find_custom_source(&loaded.items, id) else {
        let known: Vec<String> = loaded.items.iter().map(|s| s.id.clone()).collect();
        let env = unknown_custom_source_envelope(id, &known);
        if as_json {
            return Err(BeastError::Config(env.to_json_string()));
        }
        return Err(BeastError::Config(format!(
            "[{}] {}\nhint: {}",
            env.error.code, env.error.message, env.error.hint
        )));
    };
    let res =
        crate::custom_source::execute_custom_source(spec, query, limit, fetcher, auth_dir, keyring)
            .await?;
    if as_json {
        Ok(serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".to_string()))
    } else {
        Ok(format!(
            "source '{}' ok: status={} format={} items={} elapsed={}ms url={}",
            res.source_id,
            res.status,
            res.detected_format,
            res.items.len(),
            res.elapsed_ms,
            res.url
        ))
    }
}

/// CLI entrypoint for `bs sources catalog [query] [--category <cat>] [--catalog <byo|public-apis>] [--json]`.
///
/// Loads `catalog/byo_presets.json` (default) or `catalog/public_apis_free.json` (zero bytes embedded in `bs.exe`),
/// validates the catalog invariant, and filters matching entries.
pub async fn run_sources_catalog(
    query: Option<&str>,
    category: Option<&str>,
    catalog: Option<&str>,
    as_json: bool,
) -> Result<()> {
    let selected = catalog
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "byo".to_string());
    let (is_public_apis, raw) = match selected.as_str() {
        "byo" | "byo-presets" | "byo_presets" => {
            let raw = load_byo_catalog_json().await.map_err(|e| {
                let env = bs_core::error_envelope::ErrorEnvelope::new(
                    "CATALOG_NOT_FOUND",
                    e.to_string(),
                    false,
                    "Run from the beast-search repository root, place byo_presets.json under ./catalog/, or ensure network access for GitHub Raw fallback."
                        .to_string(),
                )
                .with_exit_code(2);
                BeastError::Config(env.to_json_string())
            })?;
            let _count = validate_byo_preset_catalog(&raw)?;
            (false, raw)
        }
        "public-apis" | "public_apis" | "free" => {
            let raw = load_public_apis_catalog_json().await.map_err(|e| {
                let env = bs_core::error_envelope::ErrorEnvelope::new(
                    "CATALOG_NOT_FOUND",
                    e.to_string(),
                    false,
                    "Run from the beast-search repository root, place public_apis_free.json under ./catalog/, or ensure network access for GitHub Raw fallback."
                        .to_string(),
                )
                .with_exit_code(2);
                BeastError::Config(env.to_json_string())
            })?;
            let _count = validate_public_apis_catalog(&raw)?;
            (true, raw)
        }
        other => {
            return Err(BeastError::Config(
                crate::input_heal::format_invalid_value_hint(
                    "--catalog",
                    other,
                    &["byo", "public-apis"],
                    &[],
                    "bs sources catalog",
                    "bs sources catalog --catalog public-apis",
                ),
            ));
        }
    };
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| BeastError::Config(format!("invalid catalog JSON: {e}")))?;
    let q_lower = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let cat_lower = category
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let empty = Vec::new();
    let array_key = if is_public_apis { "apis" } else { "presets" };
    let matches: Vec<&serde_json::Value> = val
        .get(array_key)
        .and_then(serde_json::Value::as_array)
        .unwrap_or(&empty)
        .iter()
        .filter(|entry| {
            if let Some(ref cat) = cat_lower {
                let ec = entry
                    .get("category")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if ec != *cat {
                    return false;
                }
            }
            if let Some(ref q) = q_lower {
                let hay = format!(
                    "{} {} {} {}",
                    entry
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(""),
                    entry
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(""),
                    entry
                        .get("category")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(""),
                    entry
                        .get("notes")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                )
                .to_ascii_lowercase();
                return hay.contains(q);
            }
            true
        })
        .collect();
    if as_json {
        let payload = serde_json::json!({
            "catalog": if is_public_apis { "public-apis" } else { "byo" },
            "count": matches.len(),
            array_key: matches,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
        );
    } else if matches.is_empty() {
        println!(
            "No matching {} entries found.",
            if is_public_apis {
                "zero-key public API"
            } else {
                "API-key BYO preset"
            }
        );
    } else {
        println!(
            "{} {} entry/entries:",
            matches.len(),
            if is_public_apis {
                "zero-key public API"
            } else {
                "API-key BYO preset"
            }
        );
        for m in matches {
            let id = m
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let cat = m
                .get("category")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let auth = m
                .get("auth")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            let docs = m
                .get("docs_url")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            println!("- {id} [{cat} auth={auth}] {docs}");
        }
    }
    Ok(())
}

fn preset_to_custom_spec(
    entry: &serde_json::Value,
    id_override: Option<&str>,
) -> Result<bs_core::overlay::CustomSourceSpec> {
    use bs_core::overlay::{
        CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
    };
    let raw_id = entry
        .get("id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| BeastError::Config("preset is missing 'id'".to_string()))?;
    let id = id_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(raw_id)
        .to_string();
    let auth_str = entry
        .get("auth")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("none");
    let auth = match auth_str {
        "bearer" => CustomSourceAuthMode::Bearer,
        "header" => CustomSourceAuthMode::Header,
        "basic" => CustomSourceAuthMode::Basic,
        "query_param" => CustomSourceAuthMode::QueryParam,
        "cookie" => CustomSourceAuthMode::Cookie,
        "api_key_body" => CustomSourceAuthMode::ApiKeyBody,
        "api_key_path" => CustomSourceAuthMode::ApiKeyPath,
        other => {
            return Err(BeastError::Config(format!(
                "preset '{raw_id}' uses unsupported auth='{other}'"
            )));
        }
    };
    let auth_field = entry
        .get("auth_field")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let url = entry
        .get("url")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let method = match entry
        .get("method")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("GET")
        .to_ascii_uppercase()
        .as_str()
    {
        "POST" => CustomSourceMethod::Post,
        _ => CustomSourceMethod::Get,
    };
    let query_url = if url.as_deref().is_some_and(|u| u.contains("{query}")) {
        url.clone()
    } else {
        None
    };
    let static_url = if query_url.is_none() { url } else { None };
    Ok(CustomSourceSpec {
        id: id.clone(),
        name: entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        domain: entry
            .get("category")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        url: static_url,
        query_url,
        method,
        auth,
        header_name: if auth == CustomSourceAuthMode::Header {
            auth_field.clone()
        } else {
            None
        },
        param_name: if matches!(
            auth,
            CustomSourceAuthMode::QueryParam | CustomSourceAuthMode::ApiKeyBody
        ) {
            auth_field
        } else {
            None
        },
        auth_ref: Some(format!("source:{id}")),
        format: CustomSourceFormat::Json,
        ..CustomSourceSpec::default()
    })
}

/// CLI entrypoint for `bs sources import <id> [--id <override>] [--replace] [--json]`.
pub async fn run_sources_import(
    preset_id: &str,
    id_override: Option<&str>,
    replace: bool,
    as_json: bool,
) -> Result<()> {
    let raw = load_byo_catalog_json().await?;
    let _count = validate_byo_preset_catalog(&raw)?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| BeastError::Config(format!("invalid catalog JSON: {e}")))?;
    let needle = preset_id.trim();
    let presets = val
        .get("presets")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| BeastError::Config("missing 'presets' array".to_string()))?;
    let Some(entry) = presets.iter().find(|p| {
        p.get("id")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|id| id.eq_ignore_ascii_case(needle))
    }) else {
        let known: Vec<&str> = presets
            .iter()
            .filter_map(|p| p.get("id").and_then(serde_json::Value::as_str))
            .collect();
        let sugg = bs_core::error_envelope::did_you_mean(needle, &known, 3, 3);
        let hint = if sugg.is_empty() {
            "Browse valid IDs with `bs source catalog`.".to_string()
        } else {
            format!("Did you mean: {}?", sugg.join(", "))
        };
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "PRESET_NOT_FOUND",
            format!("unknown BYO preset '{needle}'"),
            false,
            hint,
        )
        .with_exit_code(2);
        return Err(BeastError::Config(env.to_json_string()));
    };
    let spec = preset_to_custom_spec(entry, id_override)?;
    let dir = effective_sources_dir()?;
    let custom_path = dir.join(format!(
        "{}.toml",
        bs_core::overlay::CUSTOM_SOURCES_OVERLAY_NAME
    ));
    let existing_doc = load_custom_doc(&custom_path)?;
    if !replace
        && existing_doc
            .sources
            .iter()
            .any(|s| s.id.eq_ignore_ascii_case(&spec.id))
    {
        return Err(BeastError::Config(format!(
            "custom source '{}' already exists; pass --replace or --id <new-id>",
            spec.id
        )));
    }
    let out = handle_sources_add(&dir, spec.clone(), as_json)?;
    if as_json {
        println!("{out}");
    } else {
        println!("{out}");
        println!("next: bs auth set source:{}", spec.id);
        println!("test: bs source test {}", spec.id);
    }
    Ok(())
}

/// CLI entrypoint for `bs sources import-json <file|-> [--id <override>] [--replace] [--json]`.
pub fn run_sources_import_json(
    input: &str,
    id_override: Option<&str>,
    replace: bool,
    as_json: bool,
) -> Result<()> {
    let raw = if input.trim() == "-" {
        use std::io::Read;
        let mut buf = String::new();
        std::io::stdin()
            .take(2 * 1024 * 1024)
            .read_to_string(&mut buf)
            .map_err(|e| BeastError::Config(format!("failed to read stdin JSON: {e}")))?;
        buf
    } else {
        let meta = std::fs::metadata(input.trim())
            .map_err(|e| BeastError::Config(format!("failed to stat '{input}': {e}")))?;
        if meta.len() > 2 * 1024 * 1024 {
            return Err(BeastError::Config(
                "JSON input exceeds 2 MiB cap".to_string(),
            ));
        }
        std::fs::read_to_string(input.trim())
            .map_err(|e| BeastError::Config(format!("failed to read '{input}': {e}")))?
    };
    if raw.len() > 2 * 1024 * 1024 {
        return Err(BeastError::Config(
            "JSON input exceeds 2 MiB cap".to_string(),
        ));
    }
    let spec: bs_core::overlay::CustomSourceSpec =
        if let Ok(mut s) = serde_json::from_str::<bs_core::overlay::CustomSourceSpec>(&raw) {
            if let Some(ov) = id_override.map(str::trim).filter(|s| !s.is_empty()) {
                s.id = ov.to_string();
            }
            s
        } else {
            let val: serde_json::Value = serde_json::from_str(&raw)
                .map_err(|e| BeastError::Config(format!("invalid JSON source spec: {e}")))?;
            preset_to_custom_spec(&val, id_override)?
        };
    let dir = effective_sources_dir()?;
    let custom_path = dir.join(format!(
        "{}.toml",
        bs_core::overlay::CUSTOM_SOURCES_OVERLAY_NAME
    ));
    let existing_doc = load_custom_doc(&custom_path)?;
    if !replace
        && existing_doc
            .sources
            .iter()
            .any(|s| s.id.eq_ignore_ascii_case(&spec.id))
    {
        return Err(BeastError::Config(format!(
            "custom source '{}' already exists; pass --replace or --id <new-id>",
            spec.id
        )));
    }
    let out = handle_sources_add(&dir, spec, as_json)?;
    println!("{out}");
    Ok(())
}

/// CLI entrypoint for `bs sources import-openapi <file> --operation <op-id> [--id <id>] [--replace] [--json]`.
pub fn run_sources_import_openapi(
    input: &str,
    operation_id: &str,
    id_override: Option<&str>,
    replace: bool,
    as_json: bool,
) -> Result<()> {
    use bs_core::overlay::{
        CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
    };
    let meta = std::fs::metadata(input.trim())
        .map_err(|e| BeastError::Config(format!("failed to stat OpenAPI file '{input}': {e}")))?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err(BeastError::Config(
            "OpenAPI spec exceeds 2 MiB safety cap".to_string(),
        ));
    }
    let raw = std::fs::read_to_string(input.trim())
        .map_err(|e| BeastError::Config(format!("failed to read OpenAPI file '{input}': {e}")))?;
    if raw.len() > 2 * 1024 * 1024 {
        return Err(BeastError::Config(
            "OpenAPI spec exceeds 2 MiB safety cap".to_string(),
        ));
    }
    let doc: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| BeastError::Config(format!("invalid OpenAPI JSON: {e}")))?;
    let server = doc
        .pointer("/servers/0/url")
        .and_then(serde_json::Value::as_str)
        .map(|s| s.trim_end_matches('/'))
        .ok_or_else(|| BeastError::Config("OpenAPI spec missing servers[0].url".to_string()))?;
    let paths = doc
        .get("paths")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| BeastError::Config("OpenAPI spec missing 'paths' object".to_string()))?;
    let needle = operation_id.trim();
    let mut found: Option<(String, String)> = None;
    let mut available = Vec::new();
    for (p, item) in paths {
        let Some(methods) = item.as_object() else {
            continue;
        };
        for (m, op) in methods {
            let Some(op_id) = op.get("operationId").and_then(serde_json::Value::as_str) else {
                continue;
            };
            available.push(op_id.to_string());
            if op_id.eq_ignore_ascii_case(needle) {
                found = Some((m.to_ascii_uppercase(), format!("{server}{p}")));
            }
        }
    }
    let Some((method_str, full_url)) = found else {
        let avail_refs: Vec<&str> = available.iter().map(String::as_str).collect();
        let sugg = bs_core::error_envelope::did_you_mean(needle, &avail_refs, 3, 3);
        let hint = if sugg.is_empty() {
            "Check operationId values inside the OpenAPI paths object.".to_string()
        } else {
            format!("Did you mean: {}?", sugg.join(", "))
        };
        let env = bs_core::error_envelope::ErrorEnvelope::new(
            "OPERATION_NOT_FOUND",
            format!("operationId '{needle}' not found in '{input}'"),
            false,
            hint,
        )
        .with_exit_code(2);
        return Err(BeastError::Config(env.to_json_string()));
    };
    let _ = bs_core::ssrf::validate_public_http_url(&full_url)?;
    let id = id_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(needle)
        .to_ascii_lowercase()
        .replace(
            |c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_',
            "-",
        );
    let method = if method_str == "POST" {
        CustomSourceMethod::Post
    } else {
        CustomSourceMethod::Get
    };
    let spec = CustomSourceSpec {
        id: id.clone(),
        name: Some(format!("OpenAPI {needle}")),
        domain: Some("custom".to_string()),
        url: if full_url.contains("{query}") {
            None
        } else {
            Some(full_url.clone())
        },
        query_url: if full_url.contains("{query}") {
            Some(full_url)
        } else {
            None
        },
        method,
        auth: CustomSourceAuthMode::None,
        format: CustomSourceFormat::Json,
        ..CustomSourceSpec::default()
    };
    let dir = effective_sources_dir()?;
    let custom_path = dir.join(format!(
        "{}.toml",
        bs_core::overlay::CUSTOM_SOURCES_OVERLAY_NAME
    ));
    let existing_doc = load_custom_doc(&custom_path)?;
    if !replace
        && existing_doc
            .sources
            .iter()
            .any(|s| s.id.eq_ignore_ascii_case(&spec.id))
    {
        return Err(BeastError::Config(format!(
            "custom source '{}' already exists; pass --replace or --id <new-id>",
            spec.id
        )));
    }
    let out = handle_sources_add(&dir, spec, as_json)?;
    println!("{out}");
    Ok(())
}

/// CLI entrypoint for `bs sources add`.
pub fn run_sources_add(spec: bs_core::overlay::CustomSourceSpec, as_json: bool) -> Result<()> {
    let dir = effective_sources_dir()?;
    let out = handle_sources_add(&dir, spec, as_json)?;
    println!("{out}");
    Ok(())
}

/// CLI entrypoint for `bs sources list`.
pub fn run_sources_custom_list(as_json: bool) -> Result<()> {
    let out = handle_sources_custom_list(None, as_json);
    println!("{out}");
    Ok(())
}

/// CLI entrypoint for `bs sources remove <id>`.
pub fn run_sources_remove(id: &str, as_json: bool) -> Result<()> {
    let dir = effective_sources_dir()?;
    let out = handle_sources_remove(&dir, id, as_json)?;
    println!("{out}");
    Ok(())
}

/// CLI entrypoint for `bs sources test <id>`.
pub async fn run_sources_test(
    id: &str,
    query: Option<&str>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let svc = crate::wire::build_services(false)?;
    let auth_dir = bs_core::auth::default_auth_dir();
    let keyring = bs_core::auth::OsKeyring::new();
    let out = handle_sources_test(
        None,
        id,
        query.unwrap_or("test"),
        limit,
        svc.fetcher.as_ref(),
        &auth_dir,
        &keyring,
        as_json,
    )
    .await?;
    println!("{out}");
    Ok(())
}

#[cfg(test)]
mod custom_sources_cli_tests {
    use super::*;
    use bs_core::overlay::{CustomSourceAuthMode, CustomSourceFormat, CustomSourceSpec};

    #[test]
    fn add_list_remove_and_fuzzy_did_you_mean() {
        let dir = std::env::temp_dir().join(format!("bs_sources_byo_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let spec = CustomSourceSpec {
            id: "my-news".to_string(),
            domain: Some("news".to_string()),
            query_url: Some("https://api.example.com/news?q={query}&limit={limit}".to_string()),
            auth: CustomSourceAuthMode::Bearer,
            auth_ref: Some("source:my-news".to_string()),
            format: CustomSourceFormat::Json,
            ..CustomSourceSpec::default()
        };
        let added = handle_sources_add(&dir, spec, true).expect("add ok");
        assert!(added.contains("my-news"));

        let listed = handle_sources_custom_list(Some(&dir), true);
        assert!(listed.contains("my-news"));

        // Fuzzy suggestion for typo
        let err = handle_sources_remove(&dir, "my-newz", true).expect_err("missing id must error");
        let msg = err.to_string();
        assert!(msg.contains("SOURCE_NOT_FOUND"));
        assert!(msg.contains("my-news"));

        // Unknown subcommand suggestion
        let sub_env = unknown_sources_subcommand_envelope("lst");
        assert_eq!(sub_env.error.code, "UNKNOWN_SUBCOMMAND");
        assert!(
            sub_env
                .error
                .did_you_mean
                .as_ref()
                .is_some_and(|v| v.contains(&"list".to_string()))
        );

        let removed = handle_sources_remove(&dir, "my-news", true).expect("remove ok");
        assert!(removed.contains("\"removed\": true"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_custom_doc_fails_closed_on_malformed_toml() {
        let dir = std::env::temp_dir().join(format!("bs_custom_bad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("custom.toml");
        std::fs::write(&path, "[[sources]\nid = \"broken\"").unwrap();

        let err = load_custom_doc(&path).expect_err("malformed TOML must fail closed");
        let msg = err.to_string();
        assert!(msg.contains("CONFIG_PARSE_ERROR"));
        assert!(msg.contains(".bak"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn byo_preset_catalog_validates_strictly_100_api_key_entries() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let raw = std::fs::read_to_string(repo_root.join("catalog/byo_presets.json"))
            .expect("catalog/byo_presets.json exists");
        let count = validate_byo_preset_catalog(&raw).expect("catalog must be valid");
        assert_eq!(count, 100);

        let bad_zero_key = r#"{"presets":[{"id":"free-one","auth":"none","auth_ref":"none","url":"https://example.com","docs_url":"https://example.com/docs"}]}"#;
        let err = validate_byo_preset_catalog(bad_zero_key).expect_err("zero-key must fail");
        assert!(err.to_string().contains("auth='none'"));
    }

    #[test]
    fn public_apis_catalog_validates_zero_key_https_entries() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("repo root");
        let raw = std::fs::read_to_string(repo_root.join("catalog/public_apis_free.json"))
            .expect("catalog/public_apis_free.json exists");
        let count = validate_public_apis_catalog(&raw).expect("public APIs catalog must be valid");
        assert!(count >= 40, "expected >= 40 zero-key APIs, got {count}");

        let bad_auth =
            r#"{"apis":[{"id":"paid","auth":"apiKey","https":true,"url":"https://example.com"}]}"#;
        let err = validate_public_apis_catalog(bad_auth).expect_err("apiKey must fail");
        assert!(err.to_string().contains("auth='none'"));

        let bad_http =
            r#"{"apis":[{"id":"insecure","auth":"none","https":true,"url":"http://example.com"}]}"#;
        let err = validate_public_apis_catalog(bad_http).expect_err("http URL must fail");
        assert!(err.to_string().contains("https://"));
    }
}
