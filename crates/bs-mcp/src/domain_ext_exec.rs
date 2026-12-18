#![forbid(unsafe_code)]
//! Execution handlers and schemas for `full`/`custom`-tier domain MCP tools
//! (`jobs`, `research`, `docs`, `dataset`, `pkg`, `osint`).

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::Result as CoreResult;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bs_dev::{
    DatasetSearchRequest, DatasetSource, DocEcosystem, DocsRequest, PkgEcosystem, lookup_docs,
    lookup_package, scan_manifest, search_datasets,
};
use bs_jobs::{JobQuery, JobService, JobSort, TierMask};
use bs_osint::{HandleCheckOptions, OsintEngine};
use bs_research::{ResearchConfig, ResearchEngine};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::tools::{DEFAULT_LIMIT, McpServices, parse_number};

struct ArcFetcher(Arc<dyn Fetcher>);

#[async_trait]
impl Fetcher for ArcFetcher {
    async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
        self.0.fetch(req).await
    }
}

fn req_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{key} must be a non-empty string"))
}

fn opt_str<'a>(args: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn to_json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| format!("failed to serialize result: {e}"))
}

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

pub(crate) fn ext_domain_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "jobs",
            "description": "Search jobs across 10 ATS APIs, 7 free remote feeds, and 100+ regional job boards.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Role or keyword query"},
                    "company": {"type": "string", "description": "Optional company name or careers URL"},
                    "country": {"type": "string", "description": "Optional country code (e.g. US, IN, UK, DE)"},
                    "region": {"type": "string", "description": "Optional region (global, india, europe, apac, americas, mena, africa)"},
                    "remote": {"type": "boolean", "description": "Filter to remote roles only"},
                    "limit": {"type": "number", "description": "Maximum results (default 15, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "research",
            "description": "Run zero-LLM multi-angle deep research with domain-diversity RRF, BM25 compression, and [1]..[N] citations.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Research question"},
                    "depth": {"type": "number", "description": "Recursion depth (1..=3, default 1)"},
                    "budget_tokens": {"type": "number", "description": "Compression token budget (default 8000)"},
                    "per_domain": {"type": "number", "description": "Max sources per domain (default 2)"},
                    "academic": {"type": "boolean", "description": "Include arXiv/Europe PMC/OpenAlex (default true)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "docs",
            "description": "Look up live library documentation with /llms.txt indexing and ranked code-fence-safe chunks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": {"type": "string", "description": "Library name, RFC id, or docs URL"},
                    "query": {"type": "string", "description": "Optional topic query to rank chunks"},
                    "version": {"type": "string", "description": "Optional version pin"},
                    "ecosystem": {"type": "string", "description": "docsrs, mdn, pypi, npm, go, or rfc"}
                },
                "required": ["target"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "dataset",
            "description": "Search zero-key open datasets across Hugging Face, Zenodo, OpenML, World Bank, OWID, and Data.gov.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Dataset search query"},
                    "source": {"type": "string", "description": "Optional source filter"},
                    "limit": {"type": "number", "description": "Max results per source (default 5, max 25)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "pkg",
            "description": "Look up package metadata across 12 registries or scan a manifest with OSV security advisories.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Package name (when manifest is omitted)"},
                    "ecosystem": {"type": "string", "description": "crates, npm, pypi, go, maven, nuget, rubygems, packagist, hex, pub, cocoapods, homebrew"},
                    "manifest": {"type": "string", "description": "Optional path to manifest/lockfile"},
                    "advisories": {"type": "boolean", "description": "Query OSV vulnerability advisories (default true)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "osint",
            "description": "Check handles across 50 sites or pivot domains via RDAP, crt.sh subdomains, and tech fingerprinting.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "handle, rdap, subdomains, tech, or pivot (default pivot)"},
                    "target": {"type": "string", "description": "Handle, domain, or URL"},
                    "limit": {"type": "number", "description": "Max sites to probe for handle checks"}
                },
                "required": ["target"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
    ]
}

pub(crate) async fn run_jobs(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let svc = JobService::with_search_provider(
        Arc::clone(&services.fetcher),
        Arc::clone(&services.search),
    );
    let query_text = opt_str(args, "query").unwrap_or("");
    let company = opt_str(args, "company");
    if query_text.is_empty() && company.is_none() {
        return Err("query or company must be a non-empty string".to_string());
    }
    let mut q = JobQuery::new(query_text);
    if let Some(c) = company {
        q.companies = vec![c.to_string()];
        q.tiers = TierMask::ats_only();
    }
    q.country = opt_str(args, "country").map(str::to_string);
    q.region = opt_str(args, "region").map(str::to_string);
    q.remote_only = args.get("remote").and_then(Value::as_bool).unwrap_or(false);
    q.limit = parse_number(args.get("limit"), 15).clamp(1, 50);
    q.sort = JobSort::Relevance;
    let res = svc.search(q).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_research(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut config = ResearchConfig::default();
    if args.get("depth").is_some() {
        config.depth = parse_number(args.get("depth"), 1).clamp(1, 3) as u8;
    }
    if args.get("budget_tokens").is_some() {
        config.budget_tokens = parse_number(args.get("budget_tokens"), 8_000).clamp(200, 32_000);
    }
    if args.get("per_domain").is_some() {
        config.per_domain = parse_number(args.get("per_domain"), 2).clamp(1, 10);
    }
    if let Some(academic) = args.get("academic").and_then(Value::as_bool) {
        config.include_academic = academic;
    }
    let engine = ResearchEngine::with_search_provider(
        Arc::clone(&services.fetcher),
        Arc::clone(&services.search),
        config,
    );
    let dossier = engine.research(query).await.map_err(|e| e.to_string())?;
    to_json(&dossier)
}

pub(crate) async fn run_docs(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let target = req_str(args, "target")?;
    let query = opt_str(args, "query").unwrap_or("");
    let mut req = DocsRequest::new(target, query);
    req.version = opt_str(args, "version").map(str::to_string);
    req.ecosystem = opt_str(args, "ecosystem").and_then(parse_doc_ecosystem);
    let res = lookup_docs(services.fetcher.as_ref(), &req)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_dataset(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut req = DatasetSearchRequest::new(query);
    if let Some(src) = opt_str(args, "source") {
        let parsed = parse_dataset_source(src)
            .ok_or_else(|| format!("unsupported dataset source '{src}'"))?;
        req.sources = vec![parsed];
    }
    req.limit_per_source = parse_number(args.get("limit"), DEFAULT_LIMIT).clamp(1, 25);
    let res = search_datasets(services.fetcher.as_ref(), &req)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_pkg(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let include_advisories = args
        .get("advisories")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if let Some(manifest) = opt_str(args, "manifest") {
        let res = scan_manifest(
            services.fetcher.as_ref(),
            Path::new(manifest),
            include_advisories,
        )
        .await
        .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    let name = req_str(args, "name")?;
    let eco_str = opt_str(args, "ecosystem").unwrap_or("crates");
    let eco = parse_pkg_ecosystem(eco_str)
        .ok_or_else(|| format!("unsupported package ecosystem '{eco_str}'"))?;
    let res = lookup_package(services.fetcher.as_ref(), eco, name, include_advisories)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_osint(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let target = req_str(args, "target")?;
    let action = opt_str(args, "action")
        .unwrap_or("pivot")
        .to_ascii_lowercase();
    let engine = OsintEngine::builtin().map_err(|e| e.to_string())?;
    let fetcher = Arc::new(ArcFetcher(Arc::clone(&services.fetcher)));

    match action.as_str() {
        "handle" => {
            let mut opts = HandleCheckOptions::default();
            if args.get("limit").is_some() {
                opts.limit = Some(parse_number(args.get("limit"), 50).clamp(1, 50));
            }
            let res = engine
                .check_handle(fetcher, target, &opts)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "rdap" => {
            let res = engine
                .rdap(fetcher.as_ref(), target)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "subdomains" | "ct" => {
            let res = engine
                .subdomains(fetcher.as_ref(), target)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "tech" | "fingerprint" => {
            let url = if target.starts_with("http://") || target.starts_with("https://") {
                target.to_string()
            } else {
                format!("https://{target}/")
            };
            let res = engine
                .fingerprint_url(fetcher.as_ref(), &url)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "pivot" | "domain" => {
            let res = engine
                .pivot_domain(fetcher.as_ref(), target)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        other => Err(format!(
            "unsupported osint action '{other}': expected handle, rdap, subdomains, tech, or pivot"
        )),
    }
}
