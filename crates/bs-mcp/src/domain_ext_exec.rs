#![forbid(unsafe_code)]
//! Execution handlers and schemas for `full`/`custom`-tier domain MCP tools
//! (`jobs`, `research`, `docs`, `dataset`, `pkg`, `osint`).

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use bs_core::error::Result as CoreResult;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bs_dev::fonts::{FontCategory, FontSource};
use bs_dev::{
    ApiSearchRequest, DatasetSearchRequest, DatasetSource, DocEcosystem, DocsRequest,
    FreeTierSearchRequest, HarmonyScheme, PkgEcosystem, UiSearchRequest, catalog as font_catalog,
    contrast, convert, cro_prompt_pack, diff, get_palette, harmony, lightness, list_palettes,
    list_themes, lookup_docs, lookup_package, lookup_theme, mix, scan_manifest, search_apis,
    search_datasets, search_fonts, search_free_tiers, search_ui, suggest_pairings,
};
use bs_jobs::{JobQuery, JobService, JobSort, TierMask};
use bs_osint::{
    HandleCheckOptions, IocType, IocWindow, OsintEngine, check_hash, check_ip, check_url,
    fetch_iocs,
};
use bs_research::{ResearchConfig, ResearchEngine};
use bs_social::{BookQuery, BookSource, SocialService};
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
            "description": "Check handles across 50 sites, pivot domains via RDAP/crt.sh/tech fingerprinting, or query TweetFeed IOC feed.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "handle, rdap, subdomains, tech, pivot (default), ioc, check_url, check_ip, or check_hash"},
                    "target": {"type": "string", "description": "Handle, domain, URL, IP, hash, or window (today/week/month/year)"},
                    "ioc_window": {"type": "string", "description": "IOC window: today (default), week, month, or year"},
                    "ioc_type": {"type": "string", "description": "Optional IOC type filter (url, domain, ip, sha256, md5)"},
                    "limit": {"type": "number", "description": "Max sites to probe for handle checks or rows for ioc"}
                },
                "required": ["target"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "books",
            "description": "Search legal open-access books across Open Library, Internet Archive, DOAB, OpenStax, Gutendex, and Google Books.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Book title, author, topic, or ISBN"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional sources (openlibrary, archive, doab, openstax, gutendex, google)"},
                    "limit": {"type": "number", "description": "Maximum results (default 15, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "ui",
            "description": "Search 150+ open-source UI libraries, 50 theme presets, and 23 CRO/psychology frameworks.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Library, component, pattern, or style query"},
                    "framework": {"type": "string", "description": "Framework filter (react, vue, svelte, css)"},
                    "category": {"type": "string", "description": "Category filter"},
                    "theme": {"type": "string", "description": "Named theme preset or 'list'"},
                    "cro": {"type": "boolean", "description": "Return CRO & psychology prompt pack"},
                    "limit": {"type": "number", "description": "Max entries (default 25)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "fonts",
            "description": "Search 110+ open-source fonts and typography pairings.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Font name, designer, or style"},
                    "category": {"type": "string", "description": "sans-serif, serif, display, mono, or handwriting"},
                    "source": {"type": "string", "description": "google-fonts, fontshare, bunny-fonts, or open-foundry"},
                    "pairing": {"type": "string", "description": "Style or font name for pairing suggestions"},
                    "limit": {"type": "number", "description": "Max results (default 25)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "colors",
            "description": "Color math: convert, WCAG contrast, Delta-E diff, harmony, mix, OKLCH shades, and palettes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "convert, contrast, diff, harmony, mix, lightness, or palette"},
                    "a": {"type": "string", "description": "First color or palette id/filter"},
                    "b": {"type": "string", "description": "Second color (for contrast, diff, mix)"},
                    "scheme": {"type": "string", "description": "Harmony scheme (complementary, analogous, triadic, etc.)"},
                    "ratio": {"type": "number", "description": "Mix ratio 0.0..=1.0 (default 0.5)"}
                },
                "required": ["action"]
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "apis",
            "description": "Search 125+ curated free and public APIs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "category": {"type": "string", "description": "Category filter"},
                    "no_auth": {"type": "boolean", "description": "Filter to zero-auth APIs"},
                    "https": {"type": "boolean", "description": "Filter to HTTPS-only APIs"},
                    "cors": {"type": "string", "description": "CORS filter (yes, no, unknown)"},
                    "limit": {"type": "number", "description": "Max results (default 25)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "free",
            "description": "Search 80+ curated free tiers and credit programs (dev, students, startups, opensource, designers).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "category": {"type": "string", "description": "dev, students, startups, opensource, or designers"},
                    "subcategory": {"type": "string", "description": "Optional subcategory filter"},
                    "limit": {"type": "number", "description": "Max results (default 25)"}
                }
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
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
    let raw_target = req_str(args, "target")?;
    let eco = opt_str(args, "ecosystem").and_then(parse_doc_ecosystem);
    let target = if eco.is_none()
        && !raw_target.starts_with("http://")
        && !raw_target.starts_with("https://")
        && raw_target.chars().any(char::is_whitespace)
    {
        services
            .search
            .search(&format!("{raw_target} documentation"), 1)
            .await
            .ok()
            .and_then(|r| r.hits.first().map(|h| h.url.clone()))
            .unwrap_or_else(|| raw_target.to_string())
    } else {
        raw_target.to_string()
    };
    let query = opt_str(args, "query").unwrap_or("");
    let mut req = DocsRequest::new(target, query);
    req.version = opt_str(args, "version").map(str::to_string);
    req.ecosystem = eco;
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
        "ioc" => {
            let window = opt_str(args, "ioc_window")
                .unwrap_or(target)
                .parse::<IocWindow>()
                .unwrap_or(IocWindow::Today);
            let ioc_type = opt_str(args, "ioc_type")
                .map(|t| t.parse::<IocType>())
                .transpose()
                .map_err(|e| e.to_string())?;
            let limit = args
                .get("limit")
                .map(|_| parse_number(args.get("limit"), 50).clamp(1, 500));
            let res = fetch_iocs(fetcher.as_ref(), window, ioc_type, limit)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "check_url" => {
            let window = opt_str(args, "ioc_window")
                .unwrap_or("today")
                .parse::<IocWindow>()
                .map_err(|e| e.to_string())?;
            let res = check_url(fetcher.as_ref(), target, window)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "check_ip" => {
            let window = opt_str(args, "ioc_window")
                .unwrap_or("today")
                .parse::<IocWindow>()
                .map_err(|e| e.to_string())?;
            let res = check_ip(fetcher.as_ref(), target, window)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "check_hash" => {
            let window = opt_str(args, "ioc_window")
                .unwrap_or("today")
                .parse::<IocWindow>()
                .map_err(|e| e.to_string())?;
            let res = check_hash(fetcher.as_ref(), target, window)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        other => Err(format!(
            "unsupported osint action '{other}': expected handle, rdap, subdomains, tech, pivot, ioc, check_url, check_ip, or check_hash"
        )),
    }
}

pub(crate) async fn run_books(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut bq = BookQuery::new(query);
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        bq.sources = arr
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|s| match s.trim().to_ascii_lowercase().as_str() {
                "openlibrary" | "ol" => Some(BookSource::OpenLibrary),
                "archive" | "internet_archive" | "ia" => Some(BookSource::InternetArchive),
                "doab" => Some(BookSource::Doab),
                "openstax" => Some(BookSource::OpenStax),
                "gutendex" | "gutenberg" => Some(BookSource::Gutendex),
                "google" | "google_books" | "googlebooks" => Some(BookSource::GoogleBooks),
                _ => None,
            })
            .collect();
    }
    bq.limit = parse_number(args.get("limit"), 15).clamp(1, 50);
    let svc = SocialService::new(Arc::clone(&services.fetcher));
    let res = svc.books(bq).await.map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_ui(args: &Map<String, Value>) -> Result<String, String> {
    if args.get("cro").and_then(Value::as_bool).unwrap_or(false) {
        let domain = opt_str(args, "category").or_else(|| opt_str(args, "query"));
        let pack = cro_prompt_pack(domain);
        return to_json(&json!({ "domain": domain, "prompt_pack": pack }));
    }
    if let Some(theme_name) = opt_str(args, "theme") {
        if theme_name.eq_ignore_ascii_case("list") {
            return to_json(&list_themes(opt_str(args, "category")));
        }
        if let Some(preset) = lookup_theme(theme_name) {
            return to_json(&preset);
        }
    }
    let req = UiSearchRequest {
        query: opt_str(args, "query").map(str::to_string),
        framework: opt_str(args, "framework").map(str::to_string),
        category: opt_str(args, "category").map(str::to_string),
        style: opt_str(args, "style").map(str::to_string),
        kind: None,
        theme: opt_str(args, "theme").map(str::to_string),
        limit: parse_number(args.get("limit"), 25).clamp(1, 100),
    };
    to_json(&search_ui(&req))
}

pub(crate) async fn run_fonts(args: &Map<String, Value>) -> Result<String, String> {
    if let Some(p) = opt_str(args, "pairing") {
        return to_json(&suggest_pairings(p));
    }
    let cat = opt_str(args, "category").and_then(FontCategory::parse_loose);
    let src = opt_str(args, "source").and_then(FontSource::parse_loose);
    let limit = parse_number(args.get("limit"), 25).clamp(1, font_catalog().len().max(1));
    to_json(&search_fonts(opt_str(args, "query"), cat, src, limit))
}

pub(crate) async fn run_colors(args: &Map<String, Value>) -> Result<String, String> {
    let action = req_str(args, "action")?.to_ascii_lowercase();
    match action.as_str() {
        "convert" => {
            let a = req_str(args, "a")?;
            to_json(&convert(a).map_err(|e| e.to_string())?)
        }
        "contrast" => {
            let a = req_str(args, "a")?;
            let b = req_str(args, "b")?;
            to_json(&contrast(a, b).map_err(|e| e.to_string())?)
        }
        "diff" => {
            let a = req_str(args, "a")?;
            let b = req_str(args, "b")?;
            to_json(&diff(a, b).map_err(|e| e.to_string())?)
        }
        "harmony" => {
            let a = req_str(args, "a")?;
            let raw_scheme = opt_str(args, "scheme").unwrap_or("complementary");
            let scheme = HarmonyScheme::parse_loose(raw_scheme)
                .ok_or_else(|| format!("unknown harmony scheme '{raw_scheme}'"))?;
            to_json(&harmony(a, scheme).map_err(|e| e.to_string())?)
        }
        "mix" => {
            let a = req_str(args, "a")?;
            let b = req_str(args, "b")?;
            let ratio = args.get("ratio").and_then(Value::as_f64).unwrap_or(0.5);
            to_json(&mix(a, b, ratio).map_err(|e| e.to_string())?)
        }
        "lightness" | "scale" | "shades" => {
            let a = req_str(args, "a")?;
            to_json(&lightness(a).map_err(|e| e.to_string())?)
        }
        "palette" | "palettes" => {
            if let Some(id_or_name) = opt_str(args, "a")
                && let Some(p) = get_palette(id_or_name)
            {
                return to_json(&p);
            }
            to_json(&list_palettes(opt_str(args, "a")))
        }
        other => Err(format!(
            "unsupported colors action '{other}': expected convert, contrast, diff, harmony, mix, lightness, or palette"
        )),
    }
}

pub(crate) async fn run_apis(args: &Map<String, Value>) -> Result<String, String> {
    let req = ApiSearchRequest {
        query: opt_str(args, "query").map(str::to_string),
        category: opt_str(args, "category").map(str::to_string),
        auth: args
            .get("no_auth")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            .then(|| "none".to_string()),
        https: args.get("https").and_then(Value::as_bool),
        cors: opt_str(args, "cors").map(str::to_string),
        limit: parse_number(args.get("limit"), 25).clamp(1, 125),
    };
    to_json(&search_apis(&req))
}

pub(crate) async fn run_free(args: &Map<String, Value>) -> Result<String, String> {
    let req = FreeTierSearchRequest {
        query: opt_str(args, "query").map(str::to_string),
        category: opt_str(args, "category").map(str::to_string),
        subcategory: opt_str(args, "subcategory").map(str::to_string),
        limit: parse_number(args.get("limit"), 25).clamp(1, 100),
    };
    to_json(&search_free_tiers(&req))
}
