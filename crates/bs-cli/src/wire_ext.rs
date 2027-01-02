#![forbid(unsafe_code)]
//! CLI command handlers for `bs-jobs`, `bs-research`, `bs-dev` (`docs`, `dataset`, `pkg`),
//! and `bs-osint`.

use std::path::PathBuf;
use std::sync::Arc;

use crate::resolve::resolve_docs_target;
use crate::wire::{build_services, print_json_or_pretty};
use bs_core::error::{BeastError, Result};
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bs_dev::{
    DatasetSearchRequest, DatasetSource, DocEcosystem, DocsRequest, PkgEcosystem, lookup_docs,
    lookup_package, scan_manifest, search_datasets,
};
use bs_jobs::{JobQuery, JobService, JobSort, TierMask};
use bs_osint::{
    HandleCheckOptions, HandleStatus, IocType, IocWindow, OsintEngine, check_hash, check_ip,
    check_url, fetch_iocs,
};
use bs_research::{ResearchConfig, ResearchEngine};

struct ArcFetcher(Arc<dyn Fetcher>);

#[async_trait::async_trait]
impl Fetcher for ArcFetcher {
    async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
        self.0.fetch(req).await
    }
}

fn ext_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::ExtractionFailed(err.to_string())
}

const VALID_DOC_ECOSYSTEMS: &str =
    "docsrs (docs.rs, rust), mdn (web), pypi (python), npm (js, node), go (golang), rfc";
const VALID_DATASET_SOURCES: &str =
    "huggingface (hf), zenodo, openml, worldbank (wb), owid, datagov";

fn parse_doc_ecosystem(raw: &str) -> Option<DocEcosystem> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "docsrs" | "docs.rs" | "rust" => Some(DocEcosystem::DocsRs),
        "mdn" | "web" => Some(DocEcosystem::Mdn),
        "pypi" | "python" => Some(DocEcosystem::Pypi),
        "npm" | "js" | "node" => Some(DocEcosystem::Npm),
        "go" | "golang" => Some(DocEcosystem::Go),
        "rfc" => Some(DocEcosystem::Rfc),
        _ => None,
    }
}

fn parse_doc_ecosystem_checked(raw: &str) -> Result<DocEcosystem> {
    parse_doc_ecosystem(raw).ok_or_else(|| {
        BeastError::Config(format!(
            "invalid --ecosystem '{raw}' for bs docs; expected one of: {VALID_DOC_ECOSYSTEMS}"
        ))
    })
}

fn parse_dataset_source(raw: &str) -> Option<DatasetSource> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "huggingface" | "hf" => Some(DatasetSource::HuggingFace),
        "zenodo" => Some(DatasetSource::Zenodo),
        "openml" => Some(DatasetSource::OpenMl),
        "worldbank" | "world_bank" | "wb" => Some(DatasetSource::WorldBank),
        "owid" | "ourworldindata" | "our_world_in_data" => Some(DatasetSource::OurWorldInData),
        "datagov" | "data.gov" | "data_gov" => Some(DatasetSource::DataGov),
        _ => None,
    }
}

pub(crate) fn parse_dataset_sources_checked(sources: &[String]) -> Result<Vec<DatasetSource>> {
    let mut parsed = Vec::with_capacity(sources.len());
    for s in sources {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            continue;
        }
        let src = parse_dataset_source(trimmed).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --source '{trimmed}' for bs dataset; expected one of: {VALID_DATASET_SOURCES}"
            ))
        })?;
        parsed.push(src);
    }
    Ok(parsed)
}

pub(crate) fn validate_jobs_filters(country: Option<&str>, region: Option<&str>) -> Result<()> {
    if let Some(cc) = country {
        let trimmed = cc.trim();
        if trimmed.len() != 2 || !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(BeastError::Config(format!(
                "invalid --country '{cc}' for bs jobs; expected a 2-letter ISO country code (e.g. US, GB, DE, IN)"
            )));
        }
    }
    if let Some(reg) = region {
        let trimmed = reg.trim();
        let boards = bs_jobs::job_boards();
        if trimmed.is_empty()
            || !boards
                .iter()
                .any(|b| b.region.eq_ignore_ascii_case(trimmed))
        {
            let mut valid: Vec<&str> = boards.iter().map(|b| b.region.as_str()).collect();
            valid.sort_unstable();
            valid.dedup();
            return Err(BeastError::Config(format!(
                "invalid --region '{reg}' for bs jobs; expected one of: {}",
                valid.join(", ")
            )));
        }
    }
    Ok(())
}

fn parse_pkg_ecosystem(raw: &str) -> Option<PkgEcosystem> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "crates" | "crates.io" | "cargo" | "rust" => Some(PkgEcosystem::CratesIo),
        "npm" | "js" | "node" => Some(PkgEcosystem::Npm),
        "pypi" | "pip" | "python" => Some(PkgEcosystem::Pypi),
        "go" | "golang" => Some(PkgEcosystem::Go),
        "maven" | "mvn" | "java" => Some(PkgEcosystem::MavenCentral),
        "nuget" | "dotnet" | "csharp" => Some(PkgEcosystem::NuGet),
        "rubygems" | "ruby" | "gem" => Some(PkgEcosystem::RubyGems),
        "packagist" | "composer" | "php" => Some(PkgEcosystem::Packagist),
        "hex" | "elixir" => Some(PkgEcosystem::Hex),
        "pub" | "dart" | "flutter" => Some(PkgEcosystem::Pub),
        "cocoapods" | "pods" | "swift" => Some(PkgEcosystem::CocoaPods),
        "homebrew" | "brew" => Some(PkgEcosystem::Homebrew),
        _ => None,
    }
}

/// Executes `bs jobs`.
#[allow(clippy::too_many_arguments)]
pub async fn run_jobs(
    query: Option<String>,
    company: Option<String>,
    country: Option<String>,
    region: Option<String>,
    remote: bool,
    ats_only: bool,
    feeds_only: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let q_text = query.unwrap_or_default();
    if q_text.trim().is_empty() && company.is_none() {
        return Err(BeastError::Config(
            "bs jobs requires <query> or --company <name|url>".to_string(),
        ));
    }
    validate_jobs_filters(country.as_deref(), region.as_deref())?;
    if limit == 0 {
        let res = bs_jobs::JobSearchResponse {
            query: q_text,
            jobs: Vec::new(),
            total_raw: 0,
            diagnostics: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        };
        let summary = JobService::format_plain(&res);
        print_json_or_pretty(&res, as_json, summary.trim_end());
        return Ok(());
    }
    let svc = build_services(false)?;
    let jobs = JobService::with_search_provider(svc.fetcher, svc.search);
    let mut jq = JobQuery::new(q_text);
    if let Some(c) = company {
        jq.companies = vec![c];
        jq.tiers = TierMask::ats_only();
    } else if ats_only {
        jq.tiers = TierMask::ats_only();
    } else if feeds_only {
        jq.tiers = TierMask {
            ats: false,
            feeds: true,
            dorks: false,
        };
    }
    jq.country = country;
    jq.region = region;
    jq.remote_only = remote;
    jq.limit = limit.clamp(1, 50);
    jq.sort = JobSort::Relevance;

    let res = jobs.search(jq).await.map_err(ext_err)?;
    let summary = JobService::format_plain(&res);
    print_json_or_pretty(&res, as_json, summary.trim_end());
    Ok(())
}

/// Executes `bs research`.
#[allow(clippy::too_many_arguments)]
pub async fn run_research(
    query: String,
    depth: u8,
    budget_tokens: usize,
    per_domain: usize,
    no_academic: bool,
    category: Option<String>,
    country: Option<String>,
    window: Option<String>,
    from: Option<String>,
    to: Option<String>,
    ago: Option<String>,
    span: Option<String>,
    as_json: bool,
) -> Result<()> {
    let time_filter = bs_research::TimeFilter {
        window,
        from,
        to,
        ago,
        span,
    };
    if time_filter.is_active() {
        time_filter
            .resolve(bs_research::CivilDate::today_utc())
            .map_err(|e| BeastError::Config(e.to_string()))?;
    }
    let category_override = match category.as_deref() {
        Some(raw) => Some(bs_research::parse_research_category(raw).map_err(BeastError::Config)?),
        None => None,
    };
    let route =
        bs_research::route_query_with_options(&query, category_override, country.as_deref());
    let svc = build_services(false)?;
    let clamped_depth = depth.clamp(1, 3);
    let config = ResearchConfig {
        depth: clamped_depth,
        budget_tokens: budget_tokens.clamp(200, 64_000),
        per_domain: per_domain.clamp(1, 10),
        include_academic: !no_academic,
        fetch_pages: clamped_depth >= 2,
        time_filter,
        sources: (!route.sources.is_empty()).then_some(route.sources.clone()),
        ..ResearchConfig::default()
    };
    let engine = ResearchEngine::with_search_provider(svc.fetcher, svc.search, config);
    let dossier = engine.research(&query).await.map_err(ext_err)?;
    if as_json {
        let mut payload = serde_json::to_value(&dossier).unwrap_or_default();
        if let Some(obj) = payload.as_object_mut() {
            obj.insert(
                "categories".to_string(),
                serde_json::to_value(&route.categories).unwrap_or_default(),
            );
            obj.insert(
                "tool_plan".to_string(),
                serde_json::to_value(&route.tool_plan).unwrap_or_default(),
            );
            if let Some(code) = &route.country {
                obj.insert(
                    "country".to_string(),
                    serde_json::Value::String(code.clone()),
                );
            }
            if let Some(note) = &route.country_note {
                obj.insert(
                    "country_note".to_string(),
                    serde_json::Value::String(note.clone()),
                );
            }
        }
        print_json_or_pretty(&payload, true, &dossier.summary_markdown);
    } else {
        print_json_or_pretty(&dossier, false, &dossier.summary_markdown);
    }
    Ok(())
}

/// Executes `bs docs`.
#[allow(clippy::too_many_arguments)]
pub async fn run_docs(
    target: String,
    query: Option<String>,
    version: Option<String>,
    ecosystem: Option<String>,
    llms: bool,
    diff: Option<String>,
    stackoverflow: Option<String>,
    max_chunks: usize,
    as_json: bool,
) -> Result<()> {
    let parsed_ecosystem = ecosystem
        .as_deref()
        .map(parse_doc_ecosystem_checked)
        .transpose()?;
    let svc =
        build_services(parsed_ecosystem.is_none() && stackoverflow.is_none() && diff.is_none())?;
    if let Some(so_query) = stackoverflow {
        if max_chunks == 0 {
            let res = bs_dev::docs::StackOverflowResult {
                query: so_query,
                tag: None,
                questions: Vec::new(),
            };
            print_json_or_pretty(&res, as_json, "");
            return Ok(());
        }
        let res = bs_dev::docs::search_stackoverflow(
            svc.fetcher.as_ref(),
            &so_query,
            None,
            max_chunks.clamp(1, 20),
        )
        .await?;
        let summary = res
            .questions
            .iter()
            .enumerate()
            .map(|(i, it)| format!("{}. [{}] {} ({})", i + 1, it.score, it.title, it.link))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&res, as_json, &summary);
        return Ok(());
    }
    if let Some(diff_spec) = diff {
        let (pkg, v1, v2) = bs_dev::docs::parse_diff_spec(&diff_spec).ok_or_else(|| {
            BeastError::Config(format!(
                "invalid --diff spec '{diff_spec}' (expected <pkg>@<v1>..<v2>)"
            ))
        })?;
        let cache = bs_dev::docs::DocsCache::default();
        let eco = parsed_ecosystem;
        let res = bs_dev::docs::diff_docs_versions(
            svc.fetcher.as_ref(),
            &cache,
            &pkg,
            eco,
            &v1,
            &v2,
            false,
            false,
        )
        .await?;
        let summary = format!(
            "{} {}..{} (+{} / -{} lines)\n{}",
            res.target,
            res.from_version,
            res.to_version,
            res.added_lines,
            res.removed_lines,
            res.unified_diff
        );
        print_json_or_pretty(&res, as_json, &summary);
        return Ok(());
    }
    if llms {
        let cache = bs_dev::docs::DocsCache::default();
        let base_url = if target.starts_with("http://") || target.starts_with("https://") {
            target.clone()
        } else {
            resolve_docs_target(&target, svc.search.as_ref()).await?
        };
        if let Some((source_url, index, cache_hit)) =
            bs_dev::docs::fetch_llms_first(svc.fetcher.as_ref(), &cache, &base_url, false, false)
                .await
        {
            let payload = serde_json::json!({
                "source_url": source_url,
                "cache_hit": cache_hit,
                "index": index,
            });
            let summary = format!(
                "{} ({} entries, cache_hit={cache_hit})",
                source_url,
                index.entries.len()
            );
            print_json_or_pretty(&payload, as_json, &summary);
            return Ok(());
        }
    }
    if max_chunks == 0 {
        let res = bs_dev::docs::DocsResult {
            target,
            version,
            ecosystem: parsed_ecosystem,
            sources: Vec::new(),
            llms_index: None,
            chunks: Vec::new(),
            version_info: None,
            cache_hit: false,
            sanitized: true,
            is_local: false,
            estimated_tokens: 0,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let resolved_target = if parsed_ecosystem.is_none() {
        resolve_docs_target(&target, svc.search.as_ref()).await?
    } else {
        target
    };
    let mut req = DocsRequest::new(resolved_target, query.unwrap_or_default());
    req.version = version;
    req.ecosystem = parsed_ecosystem;
    req.max_chunks = max_chunks.clamp(1, 20);
    let res = lookup_docs(svc.fetcher.as_ref(), &req).await?;
    let mut lines = Vec::new();
    if res.chunks.is_empty() {
        lines.push(format!(
            "warn [docs] no chunks extracted for {}",
            res.target
        ));
    } else {
        for (i, ch) in res.chunks.iter().enumerate() {
            lines.push(format!(
                "### {}. {} ({})\n{}\n",
                i + 1,
                ch.heading,
                ch.source_url,
                ch.content
            ));
        }
    }
    print_json_or_pretty(&res, as_json, &lines.join("\n"));
    Ok(())
}

/// Executes `bs dataset`.
pub async fn run_dataset(
    query: String,
    sources: Vec<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let parsed_sources = parse_dataset_sources_checked(&sources)?;
    let mut req = DatasetSearchRequest::new(query);
    if !parsed_sources.is_empty() {
        req.sources = parsed_sources;
    }
    if limit == 0 {
        let res = bs_dev::dataset::DatasetSearchResult {
            query: req.query,
            entries: Vec::new(),
            errors: Vec::new(),
            data_gov_rate: None,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let svc = build_services(false)?;
    req.limit_per_source = limit.clamp(1, 25);
    let res = search_datasets(svc.fetcher.as_ref(), &req).await?;
    let mut lines: Vec<String> = res
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| format!("{}. [{:?}] {} ({})", i + 1, e.source, e.title, e.url))
        .collect();
    for (src, err) in &res.errors {
        let w = format!("warn [dataset:{src:?}] {err}");
        eprintln!("{w}");
        if lines.is_empty() {
            lines.push(w);
        }
    }
    print_json_or_pretty(&res, as_json, &lines.join("\n"));
    Ok(())
}

fn validate_sbom_format(raw: &str) -> Result<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "cyclonedx" | "cyclonedx-1.5" | "cdx" => Ok("cyclonedx"),
        "spdx" | "spdx-2.3" => Ok("spdx"),
        other => Err(BeastError::Config(format!(
            "invalid --sbom format '{other}' for bs pkg; expected cyclonedx or spdx"
        ))),
    }
}

fn emit_sbom_json(
    fmt: &str,
    project_name: &str,
    components: &[bs_dev::pkg::SbomComponent],
) -> String {
    if fmt == "spdx" {
        let ns = format!("https://beast-search.local/spdx/{project_name}");
        bs_dev::pkg::emit_spdx_2_3_json(project_name, &ns, components)
    } else {
        bs_dev::pkg::emit_cyclonedx_1_5_json(project_name, components)
    }
}

/// Executes `bs pkg`.
#[allow(clippy::too_many_arguments)]
pub async fn run_pkg(
    name: Option<String>,
    ecosystem: String,
    manifest: Option<PathBuf>,
    latest: Vec<String>,
    check_manifest: Option<PathBuf>,
    upgrade_plan: Option<PathBuf>,
    advisories: bool,
    sbom: Option<String>,
    policy: bool,
    allow_copyleft: bool,
    lint_actions: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    if let Some(workflow_path) = lint_actions {
        let yaml = std::fs::read_to_string(&workflow_path).map_err(|e| {
            BeastError::Config(format!(
                "failed to read --lint-actions workflow {}: {e}",
                workflow_path.display()
            ))
        })?;
        let findings = bs_dev::pkg::lint_github_workflow(&yaml);
        let summary = if findings.is_empty() {
            format!("Clean: 0 findings in {}", workflow_path.display())
        } else {
            findings
                .iter()
                .map(|f| {
                    format!(
                        "- {} [{:?}] line {}: {} ({})",
                        f.rule_id, f.severity, f.line, f.message, f.snippet
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        print_json_or_pretty(&findings, as_json, &summary);
        return Ok(());
    }
    let sbom_fmt = sbom.as_deref().map(validate_sbom_format).transpose()?;
    let license_policy = bs_dev::pkg::LicensePolicy {
        allow_strong_copyleft: allow_copyleft,
        ..bs_dev::pkg::LicensePolicy::default()
    };

    let svc = build_services(false)?;
    if !latest.is_empty() {
        let eco = parse_pkg_ecosystem(&ecosystem).ok_or_else(|| {
            BeastError::Config(format!("unknown package ecosystem '{ecosystem}'"))
        })?;
        let checks = bs_dev::pkg::check_latest_packages(svc.fetcher.as_ref(), eco, &latest).await;
        let summary = checks
            .iter()
            .map(|c| {
                let ver = c.latest_version.as_deref().unwrap_or("unknown");
                format!("- {} ({:?}): latest={ver}", c.name, c.ecosystem)
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&checks, as_json, &summary);
        return Ok(());
    }
    if let Some(path) = check_manifest.or(upgrade_plan) {
        let plan =
            bs_dev::pkg::check_manifest_updates(svc.fetcher.as_ref(), &path, advisories).await?;
        let summary = plan
            .checks
            .iter()
            .map(|c| {
                let cur = c.declared_version.as_deref().unwrap_or("*");
                let lat = c.latest_version.as_deref().unwrap_or("?");
                format!("- {} {cur} -> {lat} [{:?}]", c.name, c.update_kind)
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&plan, as_json, &summary);
        return Ok(());
    }
    if let Some(path) = manifest {
        let scan = scan_manifest(svc.fetcher.as_ref(), &path, advisories).await?;
        if let Some(fmt) = sbom_fmt {
            let project_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("manifest");
            let components: Vec<bs_dev::pkg::SbomComponent> = scan
                .dependencies
                .iter()
                .map(bs_dev::pkg::SbomComponent::from)
                .collect();
            println!("{}", emit_sbom_json(fmt, project_name, &components));
            return Ok(());
        }
        let mut lines = Vec::new();
        for (i, dep) in scan.dependencies.iter().enumerate() {
            let adv_count = scan.advisories.get(i).map_or(0, Vec::len);
            let ver = dep.version.as_deref().unwrap_or("*");
            let flag = if adv_count > 0 {
                format!(" [{} advisories]", adv_count)
            } else {
                String::new()
            };
            lines.push(format!("- {:?}: {}@{ver}{flag}", dep.ecosystem, dep.name));
        }
        if policy {
            let evaluations: Vec<serde_json::Value> = scan
                .dependencies
                .iter()
                .map(|dep| {
                    let eval = bs_dev::pkg::evaluate_license("", &license_policy);
                    serde_json::json!({
                        "name": dep.name,
                        "ecosystem": dep.ecosystem,
                        "evaluation": eval,
                    })
                })
                .collect();
            let mut payload = serde_json::to_value(&scan).unwrap_or_default();
            if let Some(obj) = payload.as_object_mut() {
                obj.insert(
                    "license_policy".to_string(),
                    serde_json::json!({
                        "allow_strong_copyleft": license_policy.allow_strong_copyleft,
                        "evaluations": evaluations,
                    }),
                );
            }
            lines.push(format!(
                "Policy: evaluated {} dependencies (allow_copyleft={})",
                scan.dependencies.len(),
                license_policy.allow_strong_copyleft
            ));
            print_json_or_pretty(&payload, as_json, &lines.join("\n"));
            return Ok(());
        }
        print_json_or_pretty(&scan, as_json, &lines.join("\n"));
        return Ok(());
    }
    let pkg_name = name.ok_or_else(|| {
        BeastError::Config(
            "bs pkg requires <name>, --manifest <path>, or --lint-actions <workflow_path>"
                .to_string(),
        )
    })?;
    let eco = parse_pkg_ecosystem(&ecosystem).ok_or_else(|| {
        BeastError::Config(format!(
            "unknown package ecosystem '{ecosystem}' (expected crates, npm, pypi, go, maven, nuget, rubygems, packagist, hex, pub, cocoapods, homebrew)"
        ))
    })?;
    let info = lookup_package(svc.fetcher.as_ref(), eco, &pkg_name, advisories).await?;
    if let Some(fmt) = sbom_fmt {
        let components = vec![bs_dev::pkg::SbomComponent::from(&info)];
        println!("{}", emit_sbom_json(fmt, &info.name, &components));
        return Ok(());
    }
    let mut summary = format!(
        "{} ({}) — {}\nVersion: {}\nLicense: {}\nAdvisories: {}",
        info.name,
        info.ecosystem.display_name(),
        info.description,
        info.version.as_deref().unwrap_or("unknown"),
        info.license.as_deref().unwrap_or("unknown"),
        info.advisories.len()
    );
    if let Some(url) = info.repo_url.as_deref().or(info.homepage.as_deref()) {
        summary.push_str(&format!("\nURL: {url}"));
    }
    if policy {
        let eval =
            bs_dev::pkg::evaluate_license(info.license.as_deref().unwrap_or(""), &license_policy);
        summary.push_str(&format!(
            "\nLicense Policy: {:?} ({})",
            eval.decision, eval.reason
        ));
        let mut payload = serde_json::to_value(&info).unwrap_or_default();
        if let Some(obj) = payload.as_object_mut() {
            obj.insert(
                "license_policy".to_string(),
                serde_json::to_value(&eval).unwrap_or_default(),
            );
        }
        print_json_or_pretty(&payload, as_json, &summary);
        return Ok(());
    }
    print_json_or_pretty(&info, as_json, &summary);
    Ok(())
}

const HUNTER_JSON_CAP_BYTES: usize = 16 * 1024;

async fn fetch_contact_text(fetcher: &dyn Fetcher, url: &str) -> Option<String> {
    let mut req = FetchRequest::get(url);
    req.timeout_ms = 5_000;
    req.max_bytes = 512 * 1024;
    let resp = fetcher.fetch(req).await.ok()?;
    if resp.status != 200 {
        return None;
    }
    Some(String::from_utf8_lossy(&resp.body).into_owned())
}

fn print_hunter_json_or_pretty<T: serde::Serialize>(
    value: &T,
    as_json: bool,
    pretty: &str,
    full: bool,
) {
    if !as_json {
        print_json_or_pretty(value, false, pretty);
        return;
    }
    let serialized = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    if full || serialized.len() <= HUNTER_JSON_CAP_BYTES {
        println!("{serialized}");
        return;
    }
    let mut parsed = serde_json::to_value(value).unwrap_or(serde_json::Value::Null);
    if let Some(obj) = parsed.as_object_mut() {
        for key in ["entries", "results", "subdomains", "contacts"] {
            if let Some(arr) = obj.get_mut(key).and_then(serde_json::Value::as_array_mut)
                && arr.len() > 25
            {
                let original_len = arr.len();
                arr.truncate(25);
                obj.insert(
                    format!("{key}_truncated_from"),
                    serde_json::Value::from(original_len),
                );
            }
        }
        obj.insert("truncated".to_string(), serde_json::Value::Bool(true));
        obj.insert(
            "truncation_note".to_string(),
            serde_json::Value::String(format!(
                "Output exceeded {HUNTER_JSON_CAP_BYTES} bytes ({} bytes raw); pass --full/--raw to emit the complete payload.",
                serialized.len()
            )),
        );
        println!(
            "{}",
            serde_json::to_string_pretty(&parsed).unwrap_or_else(|_| "{}".to_string())
        );
    } else if let Some(arr) = parsed.as_array_mut() {
        let original_len = arr.len();
        arr.truncate(25);
        let wrapped = serde_json::json!({
            "truncated": true,
            "original_count": original_len,
            "truncation_note": format!(
                "Output exceeded {HUNTER_JSON_CAP_BYTES} bytes ({} bytes raw); pass --full/--raw to emit the complete payload.",
                serialized.len()
            ),
            "items": arr,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&wrapped).unwrap_or_else(|_| "{}".to_string())
        );
    } else {
        println!("{serialized}");
    }
}

/// Executes `bs osint` / `bs hunter`.
#[allow(clippy::too_many_arguments)]
pub async fn run_osint(
    target: Option<String>,
    handle: bool,
    rdap: bool,
    subdomains: bool,
    tech: bool,
    contact: bool,
    ioc: bool,
    ioc_window: Option<String>,
    ioc_type: Option<String>,
    check_url_flag: Option<String>,
    check_ip_flag: Option<String>,
    check_hash_flag: Option<String>,
    limit: Option<usize>,
    full: bool,
    as_json: bool,
) -> Result<()> {
    let svc = build_services(false)?;
    let engine = OsintEngine::builtin().map_err(ext_err)?;
    let fetcher = Arc::new(ArcFetcher(svc.fetcher));

    if ioc || check_url_flag.is_some() || check_ip_flag.is_some() || check_hash_flag.is_some() {
        let window = ioc_window
            .as_deref()
            .unwrap_or("today")
            .parse::<IocWindow>()
            .map_err(ext_err)?;
        if let Some(u) = check_url_flag {
            let res = check_url(fetcher.as_ref(), &u, window)
                .await
                .map_err(ext_err)?;
            let summary = format!(
                "IOC URL check ({}): {} — matched={} ({} hits)",
                res.window,
                res.normalized_query,
                res.matched,
                res.matches.len()
            );
            print_json_or_pretty(&res, as_json, &summary);
            return Ok(());
        }
        if let Some(ip) = check_ip_flag {
            let res = check_ip(fetcher.as_ref(), &ip, window)
                .await
                .map_err(ext_err)?;
            let summary = format!(
                "IOC IP check ({}): {} — matched={} ({} hits)",
                res.window,
                res.normalized_query,
                res.matched,
                res.matches.len()
            );
            print_json_or_pretty(&res, as_json, &summary);
            return Ok(());
        }
        if let Some(h) = check_hash_flag {
            let res = check_hash(fetcher.as_ref(), &h, window)
                .await
                .map_err(ext_err)?;
            let summary = format!(
                "IOC Hash check ({}): {} — matched={} ({} hits)",
                res.window,
                res.normalized_query,
                res.matched,
                res.matches.len()
            );
            print_json_or_pretty(&res, as_json, &summary);
            return Ok(());
        }
        let parsed_type = ioc_type
            .as_deref()
            .map(|t| t.parse::<IocType>())
            .transpose()
            .map_err(ext_err)?;
        if limit == Some(0) {
            let report = bs_osint::IocFeedReport {
                window,
                source_url: String::new(),
                raw_count: 0,
                ioc_type_filter: parsed_type,
                truncated: false,
                entries: Vec::new(),
            };
            print_json_or_pretty(&report, as_json, "");
            return Ok(());
        }
        let report = fetch_iocs(fetcher.as_ref(), window, parsed_type, limit)
            .await
            .map_err(ext_err)?;
        let lines: Vec<String> = report
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| format!("{}. [{}] {} ({})", i + 1, e.ioc_type, e.value, e.date))
            .collect();
        let summary = if lines.is_empty() {
            format!(
                "warn [hunter:ioc] no IOCs found for window '{}'",
                report.window
            )
        } else {
            lines.join("\n")
        };
        print_hunter_json_or_pretty(&report, as_json, &summary, full);
        return Ok(());
    }

    let target = target
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            BeastError::Config(
                "bs hunter requires <target> unless --ioc or --check-* is passed".to_string(),
            )
        })?;

    let is_explicit_domain_op = rdap || subdomains || tech || contact;
    let auto_handle = !handle
        && !is_explicit_domain_op
        && (target.starts_with('@')
            || (!target.contains('.')
                && !target.starts_with("http://")
                && !target.starts_with("https://")
                && !crate::resolve::is_bare_domain(&target)
                && bs_osint::normalize_domain(&target).is_none()));
    if handle || auto_handle {
        if limit == Some(0) {
            let empty: Vec<bs_osint::HandleCheckResult> = Vec::new();
            print_json_or_pretty(&empty, as_json, "");
            return Ok(());
        }
        let handle_target = target.trim_start_matches('@');
        let mut opts = HandleCheckOptions::default();
        if let Some(n) = limit {
            opts.limit = Some(n.clamp(1, 50));
        } else {
            // Align defaults with bs-osint wall-clock deadline (11_000 ms when limit omitted).
            opts.concurrency = 24;
            opts.timeout_ms = 4_500;
            opts.limit = None;
        }
        let results = engine
            .check_handle(fetcher, handle_target, &opts)
            .await
            .map_err(ext_err)?;
        let lines: Vec<String> = results
            .iter()
            .filter(|r| matches!(r.status, HandleStatus::Found))
            .map(|r| format!("[found] {} — {}", r.site, r.url))
            .collect();
        let summary = if lines.is_empty() {
            format!("warn [osint] no matching profiles found for '{handle_target}'")
        } else {
            lines.join("\n")
        };
        print_hunter_json_or_pretty(&results, as_json, &summary, full);
        return Ok(());
    }
    if contact {
        let domain = bs_osint::normalize_domain(&target).ok_or_else(|| {
            BeastError::Config(format!(
                "expected a valid domain name for --contact, got '{target}'"
            ))
        })?;
        let mut report = bs_osint::contact::DomainContactReport {
            domain: domain.clone(),
            ..Default::default()
        };
        let sec_url = format!("https://{domain}/.well-known/security.txt");
        if let Some(resp) = fetch_contact_text(fetcher.as_ref(), &sec_url).await {
            report
                .contacts
                .extend(bs_osint::contact::parse_security_txt(&resp, &sec_url));
        }
        let humans_url = format!("https://{domain}/humans.txt");
        if let Some(resp) = fetch_contact_text(fetcher.as_ref(), &humans_url).await {
            report
                .contacts
                .extend(bs_osint::contact::parse_humans_txt(&resp, &humans_url));
        }
        let home_url = format!("https://{domain}/");
        if let Some(resp) = fetch_contact_text(fetcher.as_ref(), &home_url).await {
            report
                .contacts
                .extend(bs_osint::contact::extract_public_contacts_from_html(
                    &resp, &home_url,
                ));
        }
        let mx_url = bs_osint::sec::site_check::build_doh_url(&domain, "MX");
        let mut mx_req = FetchRequest::get(mx_url);
        mx_req.allow_fallbacks = false;
        mx_req.solve_challenges = false;
        mx_req.timeout_ms = 5_000;
        mx_req
            .headers
            .push(("Accept".to_string(), "application/dns-json".to_string()));
        mx_req.stealthy_headers = false;
        match fetcher.fetch(mx_req).await {
            Ok(r) if r.status < 400 => {
                if let Ok(parsed) =
                    bs_osint::sec::site_check::parse_doh_response(&String::from_utf8_lossy(&r.body))
                    && parsed.status == 0
                {
                    let mx_hosts: Vec<String> = parsed.answer.into_iter().map(|a| a.data).collect();
                    report.mx_provider = Some(bs_osint::contact::classify_mx_provider(&mx_hosts));
                    report.mx_hosts = mx_hosts;
                }
            }
            Ok(r) => report
                .warnings
                .push(format!("dns.mx lookup returned HTTP {}", r.status)),
            Err(e) => report.warnings.push(format!("dns.mx: {e}")),
        }
        match engine.rdap(fetcher.as_ref(), &domain).await {
            Ok(rec) => {
                for rc in &rec.contacts {
                    for email in &rc.emails {
                        report.contacts.push(bs_osint::contact::ContactRecord {
                            kind: "email".to_string(),
                            value: email.clone(),
                            role: Some(rc.role.clone()),
                            source_url: format!("https://rdap.org/domain/{domain}"),
                            confidence: bs_osint::contact::ContactConfidence::VerifiedRegistry,
                            verified: true,
                            notes: rc.organization.clone(),
                        });
                    }
                    for tel in &rc.telephones {
                        report.contacts.push(bs_osint::contact::ContactRecord {
                            kind: "phone".to_string(),
                            value: tel.clone(),
                            role: Some(rc.role.clone()),
                            source_url: format!("https://rdap.org/domain/{domain}"),
                            confidence: bs_osint::contact::ContactConfidence::VerifiedRegistry,
                            verified: true,
                            notes: rc.organization.clone(),
                        });
                    }
                }
            }
            Err(e) => report.warnings.push(format!("rdap lookup failed: {e}")),
        }
        let summary = if report.contacts.is_empty() {
            format!("warn [osint] no public contacts discovered for '{domain}'")
        } else {
            format!(
                "Discovered {} public contact record(s) for '{}'",
                report.contacts.len(),
                domain
            )
        };
        print_hunter_json_or_pretty(&report, as_json, &summary, full);
        return Ok(());
    }
    if rdap {
        if target
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok()
        {
            return Err(BeastError::Config(format!(
                "expected a domain name, got IP address '{target}'"
            )));
        }
        let rec = engine
            .rdap(fetcher.as_ref(), &target)
            .await
            .map_err(ext_err)?;
        let contacts_line = if rec.contacts.is_empty() {
            String::new()
        } else {
            let roles: Vec<&str> = rec.contacts.iter().map(|c| c.role.as_str()).collect();
            format!("\nContacts: {} ({})", rec.contacts.len(), roles.join(", "))
        };
        let summary = format!(
            "Domain: {}\nRegistrar: {}\nStatus: {}\nNameservers: {}{contacts_line}",
            rec.domain,
            rec.registrar.as_deref().unwrap_or("unknown"),
            rec.status.join(", "),
            rec.nameservers.join(", ")
        );
        print_hunter_json_or_pretty(&rec, as_json, &summary, full);
        return Ok(());
    }
    if subdomains {
        let report = engine
            .subdomains(fetcher.as_ref(), &target)
            .await
            .map_err(ext_err)?;
        let lines: Vec<String> = report.subdomains.iter().map(|s| format!("- {s}")).collect();
        let summary = if lines.is_empty() {
            format!(
                "warn [osint] no CT subdomains found for '{}'",
                report.domain
            )
        } else {
            lines.join("\n")
        };
        print_hunter_json_or_pretty(&report, as_json, &summary, full);
        return Ok(());
    }
    if tech {
        let url = if target.starts_with("http://") || target.starts_with("https://") {
            target.clone()
        } else {
            format!("https://{target}/")
        };
        let report = engine
            .fingerprint_url(fetcher.as_ref(), &url)
            .await
            .map_err(ext_err)?;
        let lines: Vec<String> = report
            .technologies
            .iter()
            .map(|d| {
                let ver = d
                    .version
                    .as_deref()
                    .map(|v| format!(" {v}"))
                    .unwrap_or_default();
                format!("- {}{ver} ({}%)", d.name, d.confidence)
            })
            .collect();
        let summary = if lines.is_empty() {
            format!("warn [osint] no technologies fingerprinted for '{url}'")
        } else {
            lines.join("\n")
        };
        print_json_or_pretty(&report, as_json, &summary);
        return Ok(());
    }

    let report = engine
        .pivot_domain(fetcher.as_ref(), &target)
        .await
        .map_err(ext_err)?;
    let mut lines = vec![format!("Domain pivot: {}", report.domain)];
    if let Some(r) = &report.rdap {
        lines.push(format!(
            "RDAP registrar: {}",
            r.registrar.as_deref().unwrap_or("unknown")
        ));
    }
    if let Some(c) = &report.ct {
        lines.push(format!("CT subdomains: {}", c.subdomains.len()));
    }
    if let Some(t) = &report.tech {
        let names: Vec<&str> = t.technologies.iter().map(|d| d.name.as_str()).collect();
        lines.push(format!("Tech: {}", names.join(", ")));
    }
    for w in &report.warnings {
        eprintln!("warn [osint] {w}");
    }
    print_hunter_json_or_pretty(&report, as_json, &lines.join("\n"), full);
    Ok(())
}

/// Executes `bs skill-search <target>` (discovery, static security inspection, and optional pinning).
pub async fn run_skill_search(
    target: String,
    kind: Option<String>,
    pin: Option<PathBuf>,
    verify_pin: Option<PathBuf>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    use bs_dev::skill_search::{
        DiscoveryOptions, SkillSource, SkillTarget, discover_skills, inspect_mcp_json_file,
        inspect_skill_dir, inspect_skill_zip, load_pin_file, parse_target, save_pin_file,
    };
    let kind_filter = match kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => "all".to_string(),
        Some(raw) => {
            let lower = raw.to_ascii_lowercase();
            if !matches!(lower.as_str(), "skill" | "mcp" | "plugin" | "all") {
                return Err(BeastError::Config(format!(
                    "invalid --kind '{raw}' for bs skill-search (expected skill, mcp, plugin, or all)"
                )));
            }
            lower
        }
    };
    let filter_candidates = |res: &mut bs_dev::skill_search::DiscoveryResult| {
        if kind_filter == "all" {
            return;
        }
        res.candidates.retain(|c| match kind_filter.as_str() {
            "mcp" => {
                c.source == SkillSource::McpRegistry
                    || c.name.to_ascii_lowercase().contains("mcp")
                    || c.url.to_ascii_lowercase().contains("mcp")
                    || c.description.to_ascii_lowercase().contains("mcp")
            }
            "plugin" => {
                c.name.to_ascii_lowercase().contains("plugin")
                    || c.url.to_ascii_lowercase().contains("plugin")
                    || c.description.to_ascii_lowercase().contains("plugin")
            }
            "skill" => {
                c.source != SkillSource::McpRegistry
                    || c.name.to_ascii_lowercase().contains("skill")
                    || c.description.to_ascii_lowercase().contains("skill")
            }
            _ => true,
        });
    };
    let baseline = match verify_pin.as_deref() {
        Some(p) => Some(load_pin_file(p)?),
        None => None,
    };
    let parsed = parse_target(&target);
    match parsed {
        SkillTarget::LocalDir(p) => {
            let report = inspect_skill_dir(std::path::Path::new(&p), baseline.as_ref())?;
            if let Some(pin_path) = pin.as_deref() {
                save_pin_file(pin_path, &report.snapshot)?;
            }
            print_json_or_pretty(&report, as_json, &report.summary);
            Ok(())
        }
        SkillTarget::ZipArchive(p) => {
            let report = inspect_skill_zip(std::path::Path::new(&p), baseline.as_ref())?;
            if let Some(pin_path) = pin.as_deref() {
                save_pin_file(pin_path, &report.snapshot)?;
            }
            print_json_or_pretty(&report, as_json, &report.summary);
            Ok(())
        }
        SkillTarget::McpJson(p) => {
            let report = inspect_mcp_json_file(std::path::Path::new(&p), baseline.as_ref())?;
            if let Some(pin_path) = pin.as_deref() {
                save_pin_file(pin_path, &report.snapshot)?;
            }
            print_json_or_pretty(&report, as_json, &report.summary);
            Ok(())
        }
        SkillTarget::Keywords(ref q) => {
            if limit == 0 {
                let res = bs_dev::skill_search::DiscoveryResult {
                    query: q.clone(),
                    target: SkillTarget::Keywords(q.clone()),
                    candidates: Vec::new(),
                    sources_queried: Vec::new(),
                    warnings: Vec::new(),
                };
                print_json_or_pretty(&res, as_json, "");
                return Ok(());
            }
            let svc = build_services(false)?;
            let opts = DiscoveryOptions {
                limit: limit.clamp(1, 50),
                ..Default::default()
            };
            let mut res = discover_skills(Some(svc.fetcher.as_ref()), q, &opts).await;
            filter_candidates(&mut res);
            let summary = res
                .candidates
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    format!(
                        "{}. [{:?}] {} (score={:.2}) — {}",
                        i + 1,
                        c.source,
                        c.name,
                        c.score,
                        c.url
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        SkillTarget::OwnerRepo { owner, repo } => {
            if limit == 0 {
                let res = bs_dev::skill_search::DiscoveryResult {
                    query: format!("{owner}/{repo}"),
                    target: SkillTarget::OwnerRepo { owner, repo },
                    candidates: Vec::new(),
                    sources_queried: Vec::new(),
                    warnings: Vec::new(),
                };
                print_json_or_pretty(&res, as_json, "");
                return Ok(());
            }
            let svc = build_services(false)?;
            let query = format!("{owner}/{repo}");
            let opts = DiscoveryOptions {
                limit: limit.clamp(1, 50),
                ..Default::default()
            };
            let mut res = discover_skills(Some(svc.fetcher.as_ref()), &query, &opts).await;
            filter_candidates(&mut res);
            let summary = format!(
                "Skill target: {owner}/{repo} ({} candidate(s))",
                res.candidates.len()
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
        SkillTarget::Url(u) => {
            if limit == 0 {
                let res = bs_dev::skill_search::DiscoveryResult {
                    query: u.clone(),
                    target: SkillTarget::Url(u),
                    candidates: Vec::new(),
                    sources_queried: Vec::new(),
                    warnings: Vec::new(),
                };
                print_json_or_pretty(&res, as_json, "");
                return Ok(());
            }
            let svc = build_services(false)?;
            let opts = DiscoveryOptions {
                limit: limit.clamp(1, 50),
                ..Default::default()
            };
            let mut res = discover_skills(Some(svc.fetcher.as_ref()), &u, &opts).await;
            filter_candidates(&mut res);
            let summary = format!(
                "Skill target URL: {u} ({} candidate(s))",
                res.candidates.len()
            );
            print_json_or_pretty(&res, as_json, &summary);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dataset_and_docs_validators_reject_bogus_values() {
        let err = parse_dataset_sources_checked(&["bogus".to_string()]).unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("huggingface"));

        let err = parse_doc_ecosystem_checked("bogus").unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("docsrs"));
    }

    #[test]
    fn jobs_filter_validator_rejects_bogus_country_and_region() {
        assert!(validate_jobs_filters(Some("US"), Some("global")).is_ok());
        assert!(matches!(
            validate_jobs_filters(Some("bogus"), None).unwrap_err(),
            BeastError::Config(_)
        ));
        assert!(matches!(
            validate_jobs_filters(None, Some("mars")).unwrap_err(),
            BeastError::Config(_)
        ));
    }

    #[tokio::test]
    async fn hunter_rdap_rejects_ip_literal() {
        let err = run_osint(
            Some("127.0.0.1".to_string()),
            false,
            true,
            false,
            false,
            false,
            false,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            true,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(
            err.to_string()
                .contains("expected a domain name, got IP address")
        );
    }
}
