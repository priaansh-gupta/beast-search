#![forbid(unsafe_code)]
//! Execution handlers and schemas for `full`/`custom`-tier domain MCP tools
//! (`jobs`, `research`, `docs`, `dataset`, `pkg`, `osint`).

use std::path::PathBuf;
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
use bs_research::{ResearchConfig, ResearchEngine, ResearchSource};
use bs_social::{BookQuery, BookSource, SocialService};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::tools::{DEFAULT_LIMIT, McpServices, parse_limit_strict, parse_number};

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

fn format_mcp_invalid_value(
    field: &str,
    invalid: &str,
    allowed: &[&str],
    retry_example: &str,
) -> String {
    let suggestions = bs_core::error_envelope::did_you_mean(invalid, allowed, 2, 3);
    let dym = if suggestions.is_empty() {
        String::new()
    } else {
        let q = suggestions
            .iter()
            .map(|s| format!("'{s}'"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("; did you mean {q}?")
    };
    format!(
        "unsupported {field} '{invalid}': expected one of {}{dym} (try: {retry_example})",
        allowed.join(", ")
    )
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
                    "analyze": {"type": "boolean", "description": "Optional: emit zero-LLM deterministic facets and analysis summary (default false)"},
                    "limit": {"type": "number", "description": "Maximum results (default 15, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
                    "academic": {"type": "boolean", "description": "Include arXiv/Europe PMC/OpenAlex (default true)"},
                    "window": {"type": "string", "description": "Optional time window (e.g. 24h, 7d, 30d, 1y)"},
                    "from": {"type": "string", "description": "Optional ISO start date (YYYY-MM-DD)"},
                    "to": {"type": "string", "description": "Optional ISO end date (YYYY-MM-DD)"},
                    "ago": {"type": "string", "description": "Optional relative lookback (e.g. 7d, 2w, 3m)"},
                    "span": {"type": "string", "description": "Optional date span (e.g. 2024..2025)"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional source filters"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
                    "ecosystem": {"type": "string", "description": "docsrs, mdn, pypi, npm, go, or rfc"},
                    "refresh": {"type": "boolean", "description": "Bypass cache and fetch fresh docs (default false)"},
                    "cache_only": {"type": "boolean", "description": "Read only from local cache (default false)"},
                    "max_tokens": {"type": "number", "description": "Approximate max token budget for returned chunks"}
                },
                "required": ["target"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "dataset",
            "description": "Search zero-key open datasets across Hugging Face, Zenodo, OpenML, World Bank, OWID, and Data.gov.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Dataset search query"},
                    "source": {"type": "string", "description": "Optional source filter"},
                    "preview": {"type": "boolean", "description": "Optional: include sample rows/schema preview when supported (default false)"},
                    "limit": {"type": "number", "description": "Max results per source (default 5, max 25)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "osint",
            "description": "Check handles across 50 sites, pivot domains via RDAP/crt.sh/tech fingerprinting, or query TweetFeed IOC feed (alias: hunter).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "handle, rdap, subdomains, tech, pivot (default), ioc, check_url, check_ip, or check_hash"},
                    "target": {"type": "string", "description": "Handle, domain, URL, IP, hash, or window (today/week/month/year)"},
                    "ioc_window": {"type": "string", "description": "IOC window: today (default), week, month, or year"},
                    "ioc_type": {"type": "string", "description": "Optional IOC type filter (url, domain, ip, sha256, md5)"},
                    "limit": {"type": "number", "description": "Max sites to probe for handle checks or rows for ioc"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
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
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }),
        json!({
            "name": "skill_search",
            "description": "Discover and statically audit agent skills and MCP packages (read-only; use CLI --pin to write snapshots).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": {"type": "string", "description": "Keywords, owner/repo, URL, local dir, .zip, or mcp.json"},
                    "verify_pin": {"type": "string", "description": "Optional path to verify drift against saved pin"},
                    "limit": {"type": "number", "description": "Max ranked candidates (default 10)"}
                },
                "required": ["target"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "academia",
            "description": "Search universities, scholarships, 22 entrance tests, student visas, and exchange programs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "uni (default), scholarships, tests, visa, or exchanges"},
                    "query": {"type": "string", "description": "Search query (comma-separated for compare=true)"},
                    "country": {"type": "string", "description": "Optional ISO-2 country filter"},
                    "region": {"type": "string", "description": "Optional region filter for exchanges/registries"},
                    "level": {"type": "string", "description": "Optional level filter (ug, masters, phd, postdoc)"},
                    "compare": {"type": "boolean", "description": "Compare comma-separated universities side by side"},
                    "live_dates": {"type": "boolean", "description": "Check official exam pages for live date notices"},
                    "limit": {"type": "number", "description": "Max results (default 12)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "communities",
            "description": "Discover public communities across Discord, Threads, WhatsApp Channels, Reddit, forums, Lemmy, Matrix, and Slack.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Niche, topic, or audience keyword query"},
                    "platform": {"type": "string", "description": "Optional platform filter (discord, threads, whatsapp, reddit, facebook, x, forum, lemmy, matrix, slack)"},
                    "persona": {"type": "string", "description": "Optional persona lens (founder, developer, student, marketer, designer, researcher, creator)"},
                    "limit": {"type": "number", "description": "Max results (default 25, max 100)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "music",
            "description": "Search zero-key CC0/open music & SFX (MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio, optional Freesound).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Track, album, artist, lyrics, radio, cover, sfx, or release MBID query"},
                    "kind": {"type": "string", "enum": ["track", "album", "artist", "lyrics", "radio", "cover", "sfx"], "description": "track (default), album, artist, lyrics, radio, cover, or sfx"},
                    "source": {"type": "string", "description": "Optional explicit provider override (freesound, bbc_sfx, openverse, itunes opt-in; deezer/fma excluded)"},
                    "artist": {"type": "string", "description": "Optional artist hint for lyrics"},
                    "license_type": {"type": "string", "description": "Optional Openverse license_type filter (e.g. commercial, modification)"},
                    "audio_source": {"type": "string", "description": "Optional Openverse audio source (freesound, jamendo, wikimedia_audio)"},
                    "limit": {"type": "number", "description": "Max results (default 10, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "sponsors",
            "description": "Discover public sponsor signals across OpenCollective GraphQL v2, GitHub Sponsors HTML, Schema.org Event JSON-LD, ProPublica 990, and press/CFP queries.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Project, event, organization, or topic query"},
                    "handle": {"type": "string", "description": "Optional GitHub Sponsors or OpenCollective slug"},
                    "url": {"type": "string", "description": "Optional public event/podcast URL for JSON-LD sponsor extraction"},
                    "limit": {"type": "number", "description": "Max results (default 25, max 100)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "investors",
            "description": "Discover public investor signals via SEC EDGAR Form D/C, IARD Form ADV, and open VC directories.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Fund, sector, thesis, or keyword query"},
                    "stage": {"type": "string", "description": "Optional stage filter (pre-seed, seed, series-a)"},
                    "sector": {"type": "string", "description": "Optional sector filter"},
                    "geo": {"type": "string", "description": "Optional geography filter (e.g. US, EU, IN)"},
                    "limit": {"type": "number", "description": "Max results (default 25, max 100)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "visas",
            "description": "Look up official government visa portals across 15 jurisdictions with optional live GOV.UK JSON summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "country": {"type": "string", "description": "ISO-2 country code or name (e.g. US, GB, DE, CA, JP)"},
                    "type": {"type": "string", "enum": ["tourist", "business", "digital-nomad", "startup", "investor", "work", "student", "transit"], "description": "Optional visa type filter"},
                    "live": {"type": "boolean", "description": "Fetch live official portal JSON summary when supported"},
                    "limit": {"type": "number", "description": "Optional cap on returned portals"}
                },
                "required": ["country"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "shop",
            "description": "Zero-key open product/barcode lookup, crowdsourced Open Prices, FX conversion, and travel comparison deep links.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Product keyword, barcode/GTIN, route, or marketplace URL"},
                    "kind": {"type": "string", "enum": ["product", "barcode", "flights", "trains"], "description": "Lookup kind (default product)"},
                    "country": {"type": "string", "description": "Optional ISO-3166 country code hint"},
                    "currency": {"type": "string", "description": "Optional ISO-4217 currency code for FX conversion"},
                    "limit": {"type": "number", "description": "Max items per section (default 10, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "deals",
            "description": "Zero-key deal discovery (CheapShark, OzBargain, DealNews) with SEO coupon-farm blocking and disclaimers.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Optional search query (omit for latest deals)"},
                    "category": {"type": "string", "enum": ["general", "tech", "games", "groceries", "travel", "student", "tickets"], "description": "Deal category (default general)"},
                    "region": {"type": "string", "description": "Optional region code (e.g. AU, US, GB, IN)"},
                    "limit": {"type": "number", "description": "Max deal items (default 15, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "prospects",
            "description": "Ethical public-signal prospect discovery (b2b/b2c) via HN, Reddit, Dev.to, Stack Exchange, ATS jobs, OSM, SEC EDGAR, GLEIF, and App Store reviews. Zero personal email scraping or LinkedIn scraping.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Keyword, category, industry, or product topic"},
                    "mode": {"type": "string", "enum": ["b2b", "b2c"], "description": "Discovery mode (default b2b)"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional source filters"},
                    "ats_slugs": {"type": "array", "items": {"type": "string"}, "description": "Optional public ATS board slugs"},
                    "app_id": {"type": "string", "description": "Optional Apple App Store numeric app ID for B2C reviews"},
                    "country": {"type": "string", "description": "Country code for App Store reviews (default us)"},
                    "limit": {"type": "number", "description": "Max deduplicated signals (default 25, max 100)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "safety",
            "description": "Zero-key public recalls, drug labels, drug pricing, CFPB complaints, and Open Food Facts Yuka-style 0-100 scores (openFDA, DailyMed, RxNorm, CPSC, NHTSA, CFPB, NADAC, Open Food Facts).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Product, drug, company, vehicle (make model), or barcode"},
                    "category": {"type": "string", "enum": ["auto", "all", "food-recall", "drug-recall", "device-recall", "drug-label", "rxnorm", "product-recall", "vehicle-recall", "financial-complaint", "drug-pricing", "food-score"], "description": "Safety category (default auto)"},
                    "model_year": {"type": "number", "description": "Optional vehicle model year for vehicle-recall"},
                    "limit": {"type": "number", "description": "Max records (default 15, max 50)"},
                    "text_only": {"type": "boolean", "description": "Trim summaries for compact context output"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "vuln",
            "description": "Zero-key vulnerability intelligence across CVEs, NVD, CISA KEV, EPSS, OSV, and GHSA.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "CVE ID (e.g. CVE-2024-3094), GHSA ID, package name, or keyword"},
                    "ecosystem": {"type": "string", "description": "Optional package ecosystem (crates, npm, pypi, go, maven, etc.)"},
                    "source": {"type": "string", "enum": ["all", "nvd", "kev", "epss", "osv", "ghsa"], "description": "Optional source filter (default all)"},
                    "limit": {"type": "number", "description": "Max records (default 15, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "site_check",
            "description": "Passive zero-key Web Check: HTTP security headers (A-F grade), TLS info, DoH DNS records, and URLHaus/PhishTank reputation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Target http/https URL or domain"},
                    "checks": {"type": "array", "items": {"type": "string"}, "description": "Optional subset: headers, tls, dns, reputation"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "patents",
            "description": "Search zero-key Google Patents by keyword, assignee, inventor, or patent number.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Patent search query"},
                    "limit": {"type": "number", "description": "Max patents (default 10, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "legal",
            "description": "Zero-key official legal, regulatory, legislation, and case-law search across US, GB, EU, DE, CA, AU, and JP.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query (optional when list_sources=true)"},
                    "country": {"type": "string", "description": "Optional jurisdiction: us, gb, eu, de, ca, au, or jp"},
                    "kind": {"type": "string", "description": "Optional document kind: legislation, regulation, case-law, official-journal"},
                    "list_sources": {"type": "boolean", "description": "List configured official legal sources instead of searching"},
                    "limit": {"type": "number", "description": "Max documents (default 15, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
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
    q.country = match opt_str(args, "country") {
        Some(c) if crate::coerce::is_valid_country_code(c) => Some(c.to_ascii_uppercase()),
        Some(c) => {
            return Err(format!(
                "invalid country code '{c}': expected ISO-3166 alpha-2 code (e.g. US, IN, GB, UK, DE)"
            ));
        }
        None => None,
    };
    q.region = opt_str(args, "region").map(str::to_string);
    q.remote_only = args.get("remote").and_then(Value::as_bool).unwrap_or(false);
    q.limit = parse_number(args.get("limit"), 15).min(50);
    if q.limit == 0 {
        if args
            .get("analyze")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return to_json(&bs_jobs::analyze_jobs(&[]));
        }
        return to_json(&json!({
            "query": query_text,
            "jobs": [],
            "count": 0,
            "sources": [],
            "warnings": [],
        }));
    }
    q.sort = JobSort::Relevance;
    let res = svc.search(q).await.map_err(|e| e.to_string())?;
    if args
        .get("analyze")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let analytics = bs_jobs::analyze_jobs(&res.jobs);
        return to_json(&analytics);
    }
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
    for key in ["window", "from", "to", "ago", "span"] {
        if let Some(val) = args.get(key)
            && !val.is_null()
            && !val.is_string()
        {
            return Err(format!("{key} must be a string"));
        }
    }
    let from_date = opt_str(args, "from");
    let to_date = opt_str(args, "to");
    if let Some(f) = from_date
        && !crate::coerce::is_valid_iso_date(f)
    {
        return Err(format!("invalid 'from' date '{f}': expected YYYY-MM-DD"));
    }
    if let Some(t) = to_date
        && !crate::coerce::is_valid_iso_date(t)
    {
        return Err(format!("invalid 'to' date '{t}': expected YYYY-MM-DD"));
    }
    if let (Some(f), Some(t)) = (from_date, to_date)
        && f > t
    {
        return Err(format!(
            "inverted date range: 'from' ({f}) is after 'to' ({t})"
        ));
    }
    config.time_filter.window = opt_str(args, "window").map(str::to_string);
    config.time_filter.from = from_date.map(str::to_string);
    config.time_filter.to = to_date.map(str::to_string);
    config.time_filter.ago = opt_str(args, "ago").map(str::to_string);
    config.time_filter.span = opt_str(args, "span").map(str::to_string);
    if let Some(sources_val) = args.get("sources")
        && !sources_val.is_null()
    {
        let Some(arr) = sources_val.as_array() else {
            return Err("sources must be an array of strings".to_string());
        };
        let mut csv_parts = Vec::with_capacity(arr.len());
        for item in arr {
            let Some(s) = item.as_str() else {
                return Err("sources must be an array of strings".to_string());
            };
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                csv_parts.push(trimmed);
            }
        }
        if !csv_parts.is_empty() {
            let parsed =
                ResearchSource::parse_csv(&csv_parts.join(",")).map_err(|e| e.to_string())?;
            config.sources = Some(parsed);
        }
    }
    let engine = ResearchEngine::with_search_provider(
        Arc::clone(&services.fetcher),
        Arc::clone(&services.search),
        config,
    );
    let text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let dossier = engine.research(query).await.map_err(|e| e.to_string())?;
    if text_only {
        if !dossier.summary_markdown.trim().is_empty() {
            return Ok(dossier.summary_markdown);
        }
        return Ok(format!("Research completed for '{}'.", dossier.query));
    }
    to_json(&dossier)
}

pub(crate) async fn run_docs(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let has_explicit_target = opt_str(args, "target").is_some();
    let raw_target = opt_str(args, "target")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "target (or query) must be a non-empty string".to_string())?;
    let eco = match opt_str(args, "ecosystem") {
        None => None,
        Some(raw_eco) => Some(parse_doc_ecosystem(raw_eco).ok_or_else(|| {
            format_mcp_invalid_value(
                "ecosystem",
                raw_eco,
                &["docsrs", "mdn", "pypi", "npm", "go", "rfc"],
                r#"{"action":"docs","params_json":"{\"target\":\"tokio\",\"ecosystem\":\"docsrs\"}"}"#,
            )
        })?),
    };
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
    let query = if has_explicit_target {
        opt_str(args, "query").unwrap_or("")
    } else {
        ""
    };
    let mut req = DocsRequest::new(target, query);
    req.version = opt_str(args, "version").map(str::to_string);
    req.ecosystem = eco;
    let refresh = match args.get("refresh") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("refresh must be a boolean".to_string()),
    };
    let cache_only = match args.get("cache_only") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("cache_only must be a boolean".to_string()),
    };
    if refresh && cache_only {
        return Err("refresh and cache_only cannot both be true".to_string());
    }
    req.refresh = refresh;
    req.cache_only = cache_only;
    if let Some(mt) = args.get("max_tokens")
        && !mt.is_null()
    {
        let parsed = parse_number(Some(mt), 0);
        if parsed == 0 {
            return Err("max_tokens must be a positive number".to_string());
        }
        req.max_tokens = Some(parsed);
    } else if let Some(bt) = args.get("budget_tokens")
        && !bt.is_null()
    {
        let parsed = parse_number(Some(bt), 0);
        if parsed > 0 {
            req.max_tokens = Some(parsed);
        }
    }
    let text_only = args
        .get("text_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let res = lookup_docs(services.fetcher.as_ref(), &req)
        .await
        .map_err(|e| e.to_string())?;
    if text_only {
        if res.chunks.is_empty() {
            return Ok(format!("No docs chunks found for {}.", res.target));
        }
        let mut sections = Vec::with_capacity(res.chunks.len());
        for chunk in &res.chunks {
            if chunk.heading.is_empty() {
                sections.push(chunk.content.clone());
            } else {
                sections.push(format!("## {}\n{}", chunk.heading, chunk.content));
            }
        }
        return Ok(sections.join("\n\n"));
    }
    to_json(&res)
}

pub(crate) async fn run_dataset(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let query = req_str(args, "query")?;
    let mut req = DatasetSearchRequest::new(query);
    if let Some(src) = opt_str(args, "source") {
        let parsed = parse_dataset_source(src).ok_or_else(|| {
            format_mcp_invalid_value(
                "dataset source",
                src,
                &[
                    "huggingface",
                    "hf",
                    "zenodo",
                    "openml",
                    "worldbank",
                    "owid",
                    "datagov",
                ],
                r#"{"action":"dataset","query":"climate","source":"huggingface"}"#,
            )
        })?;
        req.sources = vec![parsed];
    }
    req.limit_per_source = parse_number(args.get("limit"), DEFAULT_LIMIT).min(25);
    if req.limit_per_source == 0 {
        if args
            .get("preview")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return to_json(&json!({
                "mode": "preview",
                "query": query,
                "count": 0,
                "previews": [],
            }));
        }
        return to_json(&json!({
            "query": query,
            "entries": [],
            "errors": [],
            "data_gov_rate": Value::Null,
        }));
    }
    let res = search_datasets(services.fetcher.as_ref(), &req)
        .await
        .map_err(|e| e.to_string())?;
    if args
        .get("preview")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let qcfg = bs_dev::dataset::quality::QualityConfig::default();
        let preview_limit = req.limit_per_source.clamp(1, 10);
        let previews: Vec<Value> = res
            .entries
            .iter()
            .take(preview_limit)
            .map(|e| {
                let sample = if e.description.trim().is_empty() {
                    e.title.as_str()
                } else {
                    e.description.as_str()
                };
                let quality = bs_dev::dataset::quality::score_text(sample, &qcfg);
                json!({
                    "source": e.source,
                    "title": e.title,
                    "url": e.url,
                    "quality_score": quality.score,
                    "quality_passed": quality.passed,
                    "line_count": quality.line_count,
                })
            })
            .collect();
        return to_json(&json!({
            "mode": "preview",
            "query": query,
            "count": previews.len(),
            "previews": previews,
        }));
    }
    to_json(&res)
}

pub(crate) async fn run_pkg(
    args: &Map<String, Value>,
    services: &McpServices,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    let include_advisories = args
        .get("advisories")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if let Some(manifest) = opt_str(args, "manifest") {
        let safe_manifest = crate::domain_exec::validate_local_path_for_mcp(
            manifest,
            allow_local_roots,
            "pkg.manifest",
        )?;
        let res = scan_manifest(
            services.fetcher.as_ref(),
            &safe_manifest,
            include_advisories,
        )
        .await
        .map_err(|e| e.to_string())?;
        return to_json(&res);
    }
    let name = opt_str(args, "name")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "name or query must be a non-empty string".to_string())?;
    let eco_str = opt_str(args, "ecosystem")
        .or_else(|| opt_str(args, "registry"))
        .unwrap_or("crates");
    let eco = parse_pkg_ecosystem(eco_str).ok_or_else(|| {
        format_mcp_invalid_value(
            "package ecosystem/registry",
            eco_str,
            &[
                "crates",
                "npm",
                "pypi",
                "go",
                "maven",
                "nuget",
                "rubygems",
                "packagist",
                "hex",
                "pub",
                "cocoapods",
                "homebrew",
            ],
            r#"{"action":"pkg","name":"serde","ecosystem":"crates"}"#,
        )
    })?;
    let res = lookup_package(services.fetcher.as_ref(), eco, name, include_advisories)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_osint(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    let explicit_action = opt_str(args, "kind").or_else(|| opt_str(args, "action"));
    let action = explicit_action.unwrap_or("pivot").to_ascii_lowercase();
    let engine = OsintEngine::builtin().map_err(|e| e.to_string())?;
    let fetcher = Arc::new(ArcFetcher(Arc::clone(&services.fetcher)));

    if action == "ioc" {
        let raw_window = opt_str(args, "ioc_window")
            .or_else(|| opt_str(args, "target"))
            .unwrap_or("today");
        let window = raw_window.parse::<IocWindow>().unwrap_or(IocWindow::Today);
        let ioc_type = opt_str(args, "ioc_type")
            .map(|t| t.parse::<IocType>())
            .transpose()
            .map_err(|e| e.to_string())?;
        let limit = args
            .get("limit")
            .map(|_| parse_number(args.get("limit"), 50).min(500));
        if limit == Some(0) {
            return to_json(&json!({
                "window": window.to_string(),
                "ioc_type": ioc_type.map(|t| t.to_string()),
                "entries": [],
                "count": 0,
            }));
        }
        let res = fetch_iocs(fetcher.as_ref(), window, ioc_type, limit)
            .await
            .map_err(|e| e.to_string())?;
        return to_json(&res);
    }

    let target = opt_str(args, "target")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "target (or query) must be a non-empty string".to_string())?;
    let effective_action = if explicit_action.is_none() || action == "pivot" {
        let trimmed = target.trim();
        let looks_like_handle = trimmed.starts_with('@')
            || (!trimmed.contains('.')
                && !trimmed.contains('/')
                && !trimmed.contains(':')
                && !trimmed.is_empty());
        if looks_like_handle && (explicit_action.is_none() || action == "pivot") {
            "handle"
        } else {
            action.as_str()
        }
    } else {
        action.as_str()
    };

    match effective_action {
        "handle" => {
            let clean_target = target.trim().trim_start_matches('@');
            let mut opts = HandleCheckOptions::default();
            if args.get("limit").is_some() {
                let lim = parse_number(args.get("limit"), 50).min(50);
                if lim == 0 {
                    return to_json(&Vec::<bs_osint::HandleCheckResult>::new());
                }
                opts.limit = Some(lim);
            }
            let res = engine
                .check_handle(fetcher, clean_target, &opts)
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
        "contact" | "reachability" => {
            let domain = target
                .trim()
                .trim_start_matches("https://")
                .trim_start_matches("http://")
                .split(['/', '?', '#'])
                .next()
                .unwrap_or(target)
                .trim_end_matches('.')
                .to_ascii_lowercase();
            let mut report = bs_osint::contact::DomainContactReport {
                domain: domain.clone(),
                ..Default::default()
            };
            let sec_url = format!("https://{domain}/.well-known/security.txt");
            let humans_url = format!("https://{domain}/humans.txt");
            let home_url = format!("https://{domain}/");
            let mx_url = bs_osint::sec::site_check::build_doh_url(&domain, "MX");
            let make_req = |u: String| {
                let mut r = FetchRequest::get(u);
                r.allow_fallbacks = false;
                r.solve_challenges = false;
                r.timeout_ms = 8_000;
                r
            };
            let (sec_r, hum_r, home_r, mx_r) = tokio::join!(
                fetcher.fetch(make_req(sec_url.clone())),
                fetcher.fetch(make_req(humans_url.clone())),
                fetcher.fetch(make_req(home_url.clone())),
                fetcher.fetch({
                    let mut r = make_req(mx_url);
                    r.headers
                        .push(("Accept".to_string(), "application/dns-json".to_string()));
                    r.stealthy_headers = false;
                    r
                }),
            );
            if let Ok(r) = sec_r
                && r.status < 400
            {
                let text = String::from_utf8_lossy(&r.body);
                report
                    .contacts
                    .extend(bs_osint::contact::parse_security_txt(&text, &sec_url));
            }
            if let Ok(r) = hum_r
                && r.status < 400
            {
                let text = String::from_utf8_lossy(&r.body);
                report
                    .contacts
                    .extend(bs_osint::contact::parse_humans_txt(&text, &humans_url));
            }
            if let Ok(r) = home_r
                && r.status < 400
            {
                let html = String::from_utf8_lossy(&r.body);
                report
                    .contacts
                    .extend(bs_osint::contact::extract_public_contacts_from_html(
                        &html, &home_url,
                    ));
            }
            match mx_r {
                Ok(r) if r.status < 400 => {
                    if let Ok(parsed) = bs_osint::sec::site_check::parse_doh_response(
                        &String::from_utf8_lossy(&r.body),
                    ) && parsed.status == 0
                    {
                        let mx_hosts: Vec<String> =
                            parsed.answer.into_iter().map(|a| a.data).collect();
                        report.mx_provider =
                            Some(bs_osint::contact::classify_mx_provider(&mx_hosts));
                        report.mx_hosts = mx_hosts;
                    }
                }
                Ok(_) => {}
                Err(e) => report.warnings.push(format!("dns.mx: {e}")),
            }
            if let (Some(first), Some(last)) = (opt_str(args, "first"), opt_str(args, "last")) {
                report
                    .contacts
                    .extend(bs_osint::contact::generate_email_pattern_hints(
                        first, last, &domain,
                    ));
            }
            to_json(&report)
        }
        other => Err(format!(
            "unsupported osint action '{other}': expected handle, rdap, subdomains, tech, pivot, ioc, check_url, check_ip, check_hash, contact, or reachability"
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
        let mut parsed = Vec::with_capacity(arr.len());
        for entry in arr {
            let s = entry
                .as_str()
                .ok_or_else(|| "sources must be an array of strings".to_string())?;
            let trimmed = s.trim();
            if trimmed.is_empty() {
                continue;
            }
            let src = match trimmed.to_ascii_lowercase().as_str() {
                "openlibrary" | "ol" => BookSource::OpenLibrary,
                "archive" | "internet_archive" | "ia" => BookSource::InternetArchive,
                "doab" => BookSource::Doab,
                "openstax" => BookSource::OpenStax,
                "gutendex" | "gutenberg" => BookSource::Gutendex,
                "google" | "google_books" | "googlebooks" => BookSource::GoogleBooks,
                other => {
                    return Err(format!(
                        "unsupported books source '{other}': expected openlibrary, archive, doab, openstax, gutendex, or google"
                    ));
                }
            };
            parsed.push(src);
        }
        if !parsed.is_empty() {
            bq.sources = parsed;
        }
    }
    bq.limit = parse_number(args.get("limit"), 15).min(50);
    if bq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "items": [],
            "warnings": [],
        }));
    }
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
        return match lookup_theme(theme_name) {
            Some(preset) => to_json(&preset),
            None => Err(format!(
                "unknown ui theme '{theme_name}': use theme='list' to inspect available presets"
            )),
        };
    }
    let limit = parse_limit_strict(args.get("limit"), 25, 0, 100)?;
    if limit == 0 {
        return to_json(&json!({
            "query": opt_str(args, "query"),
            "items": [],
            "count": 0,
        }));
    }
    let req = UiSearchRequest {
        query: opt_str(args, "query").map(str::to_string),
        framework: opt_str(args, "framework").map(str::to_string),
        category: opt_str(args, "category").map(str::to_string),
        style: opt_str(args, "style").map(str::to_string),
        kind: None,
        theme: None,
        limit,
    };
    to_json(&search_ui(&req))
}

fn parse_fonts_base_px(args: &Map<String, Value>) -> Result<f64, String> {
    match args.get("base_px") {
        None | Some(Value::Null) => Ok(16.0),
        Some(v) => {
            let px = v.as_f64().ok_or_else(|| {
                "INVALID_ARGS: base_px must be a positive finite number".to_string()
            })?;
            if !px.is_finite() || px <= 0.0 {
                return Err("INVALID_ARGS: base_px must be a positive finite number".to_string());
            }
            Ok(px)
        }
    }
}

pub(crate) async fn run_fonts(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    if let Some(act) = opt_str(args, "action").map(str::to_ascii_lowercase) {
        match act.as_str() {
            "grade" => {
                let heading_family = opt_str(args, "heading_family")
                    .or_else(|| opt_str(args, "heading"))
                    .or_else(|| opt_str(args, "query"))
                    .unwrap_or("Inter")
                    .to_string();
                let body_family = opt_str(args, "body_family")
                    .or_else(|| opt_str(args, "body"))
                    .unwrap_or(&heading_family)
                    .to_string();
                let mono_family = opt_str(args, "mono_family")
                    .or_else(|| opt_str(args, "mono"))
                    .map(str::to_string);
                let body_px = parse_fonts_base_px(args)?;
                let heading_px = args
                    .get("heading_px")
                    .and_then(Value::as_f64)
                    .unwrap_or(body_px * 2.0);
                let line_height = args
                    .get("line_height")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.55);
                let measure_chars = args
                    .get("measure_chars")
                    .or_else(|| args.get("measure"))
                    .and_then(Value::as_u64)
                    .map_or(65usize, |v| v as usize);
                let uses_tabular_nums = args
                    .get("uses_tabular_nums")
                    .or_else(|| args.get("tabular_nums"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let scale_sizes_px = args
                    .get("scale_sizes_px")
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_default();
                let weights_used = args
                    .get("weights_used")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u16::try_from(n).ok()))
                            .collect()
                    })
                    .unwrap_or_default();
                let fallback_stack = args
                    .get("fallback_stack")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let input = bs_dev::fonts::TypographyGradeInput {
                    heading_family,
                    body_family,
                    mono_family,
                    heading_px,
                    body_px,
                    scale_sizes_px,
                    weights_used,
                    line_height,
                    measure_chars,
                    fallback_stack,
                    uses_tabular_nums,
                };
                return to_json(&bs_dev::fonts::grade_typography(&input));
            }
            "psychology" => {
                let heading = opt_str(args, "heading_family")
                    .or_else(|| opt_str(args, "heading"))
                    .or_else(|| opt_str(args, "query"))
                    .ok_or_else(|| {
                        "heading_family (or heading/query) must be a non-empty string".to_string()
                    })?;
                let body = opt_str(args, "body_family")
                    .or_else(|| opt_str(args, "body"))
                    .unwrap_or(heading);
                let mono = opt_str(args, "mono_family").or_else(|| opt_str(args, "mono"));
                return to_json(&bs_dev::fonts::font_psychology(heading, body, mono));
            }
            other => {
                return Err(format!(
                    "unsupported fonts action '{other}': expected grade or psychology"
                ));
            }
        }
    }
    if args
        .get("hygiene")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let body_px = parse_fonts_base_px(args)?;
        let line_height = args
            .get("line_height")
            .and_then(Value::as_f64)
            .unwrap_or(1.55);
        let measure_chars = args
            .get("measure")
            .and_then(Value::as_u64)
            .map_or(65usize, |v| v as usize);
        let family_count = args
            .get("families")
            .and_then(Value::as_u64)
            .map_or(2usize, |v| v as usize);
        let tabular_nums = args
            .get("tabular_nums")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        return to_json(&bs_dev::fonts::audit_typography_hygiene(
            body_px,
            line_height,
            measure_chars,
            family_count,
            tabular_nums,
        ));
    }
    if args.get("scale").and_then(Value::as_bool).unwrap_or(false)
        || args.get("ratio").is_some()
        || args.get("base_px").is_some()
    {
        let base_px = parse_fonts_base_px(args)?;
        let raw_ratio = opt_str(args, "ratio").unwrap_or("major-third");
        let ratio = bs_dev::fonts::TypeScaleRatio::parse_loose(raw_ratio).ok_or_else(|| {
            format!(
                "unsupported fonts ratio '{raw_ratio}': expected minor-second, major-second, minor-third, major-third, perfect-fourth, augmented-fourth, perfect-fifth, or golden-ratio"
            )
        })?;
        return to_json(&bs_dev::fonts::generate_type_scale(
            base_px, ratio, 390.0, 1280.0,
        ));
    }
    if args
        .get("fontsource")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let entries =
            bs_dev::fonts::fetch_fontsource_catalog(services.fetcher.as_ref(), None, false)
                .await
                .map_err(|e| e.to_string())?;
        let cat = opt_str(args, "category")
            .or_else(|| opt_str(args, "style"))
            .and_then(FontCategory::parse_loose);
        let limit = parse_number(args.get("limit"), 25).clamp(1, entries.len().max(1));
        return to_json(&bs_dev::fonts::search_fontsource_entries(
            &entries,
            opt_str(args, "query"),
            cat,
            limit,
        ));
    }
    if let Some(p) = opt_str(args, "pairing") {
        return to_json(&suggest_pairings(p));
    }
    let cat = opt_str(args, "category")
        .or_else(|| opt_str(args, "style"))
        .and_then(FontCategory::parse_loose);
    let src = opt_str(args, "source").and_then(FontSource::parse_loose);
    let limit = parse_number(args.get("limit"), 25).clamp(1, font_catalog().len().max(1));
    to_json(&search_fonts(opt_str(args, "query"), cat, src, limit))
}

fn parse_palette_swatches_arg(
    args: &Map<String, Value>,
) -> Result<Vec<bs_dev::colors::PaletteSwatch>, String> {
    if let Some(arr) = args.get("swatches").and_then(Value::as_array) {
        let mut out = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            if let Some(obj) = item.as_object() {
                let hex = obj
                    .get("hex")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("swatches[{idx}].hex must be a non-empty string"))?;
                let name = obj
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(hex);
                let mut sw = bs_dev::colors::PaletteSwatch::new(name, hex);
                if let Some(role) = obj
                    .get("role")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    sw = sw.with_role(role);
                }
                if let Some(pct) = obj.get("usage_pct").and_then(Value::as_f64) {
                    sw = sw.with_usage_pct(pct);
                }
                out.push(sw);
            } else if let Some(hex) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                let role = match idx {
                    0 => Some("background"),
                    1 => Some("text"),
                    _ => Some("accent"),
                };
                let mut sw = bs_dev::colors::PaletteSwatch::new(hex, hex);
                if let Some(r) = role {
                    sw = sw.with_role(r);
                }
                out.push(sw);
            }
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    if let Some(a) = opt_str(args, "a") {
        let parts: Vec<&str> = a
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() > 1 {
            for (idx, hex) in parts.into_iter().enumerate() {
                let role = match idx {
                    0 => "background",
                    1 => "text",
                    _ => "accent",
                };
                out.push(bs_dev::colors::PaletteSwatch::new(hex, hex).with_role(role));
            }
            return Ok(out);
        }
        out.push(bs_dev::colors::PaletteSwatch::new("fg", a).with_role("text"));
    }
    if let Some(b) = opt_str(args, "b") {
        out.push(bs_dev::colors::PaletteSwatch::new("bg", b).with_role("background"));
    }
    Ok(out)
}

pub(crate) async fn run_colors(
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    if let Some(img_path) = opt_str(args, "from_image") {
        let safe_img = crate::domain_exec::validate_local_path_for_mcp(
            img_path,
            allow_local_roots,
            "colors.from_image",
        )?;
        let max_colors = parse_number(args.get("limit"), 6).clamp(1, 16);
        let palette = bs_dev::colors::extract_palette_from_file(&safe_img, max_colors)
            .map_err(|e| e.to_string())?;
        return to_json(&palette);
    }
    if args.get("shadcn").and_then(Value::as_bool).unwrap_or(false) {
        let primary = opt_str(args, "a")
            .or_else(|| opt_str(args, "query"))
            .unwrap_or("#2563eb");
        let name = opt_str(args, "name").unwrap_or("custom");
        let bg_light = opt_str(args, "b");
        let bg_dark = opt_str(args, "bg_dark");
        let theme = bs_dev::colors::emit_shadcn_theme(name, primary, bg_light, bg_dark)
            .map_err(|e| e.to_string())?;
        return to_json(&theme);
    }
    if args.get("combos").and_then(Value::as_bool).unwrap_or(false) {
        let base = opt_str(args, "a")
            .or_else(|| opt_str(args, "query"))
            .unwrap_or("#2563eb");
        let pairs =
            bs_dev::colors::accessible_palette_combinations(base).map_err(|e| e.to_string())?;
        return to_json(&pairs);
    }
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
        "grade" | "psychology" => {
            let swatches = parse_palette_swatches_arg(args)?;
            if swatches.is_empty() {
                return Err(
                    "colors grade/psychology requires 'swatches' array or hex color(s) in 'a' (and optional 'b')"
                        .to_string(),
                );
            }
            if action == "grade" {
                to_json(&bs_dev::colors::grade_palette(&swatches))
            } else {
                let industry = opt_str(args, "industry")
                    .map(|raw| {
                        bs_dev::colors::ColorIndustry::parse_loose(raw).ok_or_else(|| {
                            format!(
                                "unknown industry '{raw}': expected fintech, clinical, luxury_editorial, playful_consumer, or devtool_precision"
                            )
                        })
                    })
                    .transpose()?;
                to_json(&bs_dev::colors::color_psychology(&swatches, industry))
            }
        }
        "wcag_fix" => {
            let a = req_str(args, "a")?;
            let b = req_str(args, "b")?;
            let target_ratio = args
                .get("target_ratio")
                .and_then(Value::as_f64)
                .unwrap_or(4.5);
            to_json(
                &bs_dev::colors::suggest_oklch_wcag_fix(a, b, target_ratio)
                    .map_err(|e| e.to_string())?,
            )
        }
        other => Err(format!(
            "unsupported colors action '{other}': expected convert, contrast, diff, harmony, mix, lightness, palette, grade, psychology, or wcag_fix"
        )),
    }
}

pub(crate) async fn run_apis(args: &Map<String, Value>) -> Result<String, String> {
    let limit = parse_limit_strict(args.get("limit"), 25, 0, 125)?;
    if limit == 0 {
        return to_json(&json!({
            "query": opt_str(args, "query"),
            "items": [],
            "count": 0,
        }));
    }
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
        limit,
    };
    to_json(&search_apis(&req))
}

pub(crate) async fn run_free(args: &Map<String, Value>) -> Result<String, String> {
    let limit = parse_limit_strict(args.get("limit"), 25, 0, 100)?;
    if limit == 0 {
        return to_json(&json!({
            "query": opt_str(args, "query"),
            "items": [],
            "count": 0,
        }));
    }
    let req = FreeTierSearchRequest {
        query: opt_str(args, "query").map(str::to_string),
        category: opt_str(args, "category").map(str::to_string),
        subcategory: opt_str(args, "subcategory").map(str::to_string),
        limit,
    };
    to_json(&search_free_tiers(&req))
}

fn normalize_academia_region(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "eu" | "europe" | "eea" | "european union" | "european-union" | "european_union" => {
            "eu".to_string()
        }
        "na" | "north america" | "north-america" | "north_america" => "na".to_string(),
        "latam" | "latin america" | "latin-america" | "latin_america" | "south america"
        | "south-america" | "south_america" => "latam".to_string(),
        "americas" => "americas".to_string(),
        "apac" | "asia" | "asia-pacific" | "asia_pacific" => "apac".to_string(),
        "africa" => "africa".to_string(),
        "mena" | "middle east" | "middle-east" | "middle_east" => "mena".to_string(),
        "oceania" => "oceania".to_string(),
        "global" | "all" => "global".to_string(),
        other => other.to_string(),
    }
}

fn academia_sources_for_region(
    norm_region: Option<&str>,
    country: Option<&str>,
) -> Vec<bs_social::academia::UniversitySource> {
    use bs_social::academia::UniversitySource;
    let region_non_us =
        norm_region.is_some_and(|r| !matches!(r, "global" | "na" | "americas" | "us" | "usa"));
    let country_non_us = country.is_some_and(|c| {
        let cc = c.trim().to_ascii_lowercase();
        !cc.is_empty() && !matches!(cc.as_str(), "us" | "usa" | "united states")
    });
    let mut sources = UniversitySource::defaults();
    if region_non_us || country_non_us {
        sources.retain(|s| *s != UniversitySource::UrbanIpeds);
    }
    sources
}

fn region_matches_country(norm_region: &str, country_code: Option<&str>) -> bool {
    if norm_region == "global" {
        return true;
    }
    let Some(raw_cc) = country_code else {
        return false;
    };
    let cc = raw_cc.trim().to_ascii_uppercase();
    if cc.is_empty() {
        return false;
    }
    const EU_COUNTRIES: &[&str] = &[
        "AT", "BE", "BG", "HR", "CY", "CZ", "DK", "EE", "FI", "FR", "DE", "GR", "HU", "IE", "IT",
        "LV", "LT", "LU", "MT", "NL", "PL", "PT", "RO", "SK", "SI", "ES", "SE", "GB", "UK", "CH",
        "NO", "IS", "LI", "UA", "RS", "BA", "ME", "MK", "AL", "MD", "BY",
    ];
    const NA_COUNTRIES: &[&str] = &["US", "CA", "MX"];
    const LATAM_COUNTRIES: &[&str] = &[
        "AR", "BO", "BR", "CL", "CO", "CR", "CU", "DO", "EC", "SV", "GT", "HT", "HN", "MX", "NI",
        "PA", "PY", "PE", "PR", "UY", "VE",
    ];
    const APAC_COUNTRIES: &[&str] = &[
        "AU", "NZ", "JP", "KR", "CN", "HK", "TW", "SG", "MY", "ID", "TH", "VN", "PH", "IN", "PK",
        "BD", "LK", "NP", "MM", "KH", "LA", "MN", "KZ", "UZ",
    ];
    const AFRICA_COUNTRIES: &[&str] = &[
        "ZA", "NG", "EG", "KE", "GH", "ET", "MA", "TN", "DZ", "SN", "TZ", "UG", "RW", "CM", "CI",
        "ZW", "ZM", "BW", "NA", "MU",
    ];
    const MENA_COUNTRIES: &[&str] = &[
        "AE", "SA", "QA", "KW", "BH", "OM", "IL", "JO", "LB", "TR", "EG", "MA", "TN", "DZ", "IQ",
        "IR",
    ];
    const OCEANIA_COUNTRIES: &[&str] = &["AU", "NZ", "FJ", "PG", "WS", "TO", "VU", "SB"];

    match norm_region {
        "eu" => EU_COUNTRIES.contains(&cc.as_str()),
        "na" => NA_COUNTRIES.contains(&cc.as_str()),
        "latam" => LATAM_COUNTRIES.contains(&cc.as_str()),
        "americas" => NA_COUNTRIES.contains(&cc.as_str()) || LATAM_COUNTRIES.contains(&cc.as_str()),
        "apac" => APAC_COUNTRIES.contains(&cc.as_str()),
        "africa" => AFRICA_COUNTRIES.contains(&cc.as_str()),
        "mena" => MENA_COUNTRIES.contains(&cc.as_str()),
        "oceania" => OCEANIA_COUNTRIES.contains(&cc.as_str()),
        other if other.len() == 2 && other.chars().all(|c| c.is_ascii_alphabetic()) => {
            cc.eq_ignore_ascii_case(other)
        }
        _ => false,
    }
}

pub(crate) async fn run_academia(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::academia::{
        EntranceTestQuery, ScholarshipProfile, ScholarshipQuery, UniversityQuery,
        compare_universities, search_entrance_tests, search_scholarships, search_universities,
    };

    let action = opt_str(args, "action")
        .unwrap_or("uni")
        .to_ascii_lowercase();
    let country = opt_str(args, "country").map(str::to_string);
    let norm_region = opt_str(args, "region").map(normalize_academia_region);
    let level = opt_str(args, "level").map(str::to_string);
    let limit = parse_number(args.get("limit"), 12).min(50);

    match action.as_str() {
        "uni" | "university" | "universities" => {
            let query = req_str(args, "query")?;
            if limit == 0 {
                return to_json(&json!({
                    "query": query,
                    "items": [],
                    "warnings": [],
                }));
            }
            let compare = args
                .get("compare")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if compare {
                let names: Vec<String> = query
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut res = compare_universities(
                    Arc::clone(&services.fetcher),
                    &names,
                    country.as_deref(),
                    None,
                )
                .await
                .map_err(|e| e.to_string())?;
                if let Some(ref r) = norm_region {
                    res.universities
                        .retain(|u| region_matches_country(r, u.country_code.as_deref()));
                }
                return to_json(&res);
            }
            let mut uq = UniversityQuery::new(query);
            uq.country = country.clone();
            uq.sources = academia_sources_for_region(norm_region.as_deref(), country.as_deref());
            uq.limit = if norm_region.is_some() && country.is_none() {
                limit.saturating_mul(3).clamp(limit, 50)
            } else {
                limit
            };
            let mut res = search_universities(Arc::clone(&services.fetcher), uq)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(ref r) = norm_region {
                res.items
                    .retain(|u| region_matches_country(r, u.country_code.as_deref()));
                res.items.truncate(limit);
            }
            to_json(&res)
        }
        "scholarships" | "scholarship" => {
            if limit == 0 {
                return Ok("[]".to_string());
            }
            let norm_level = level.map(|l| match l.to_ascii_lowercase().as_str() {
                "undergraduate" => "ug".to_string(),
                "master" => "masters".to_string(),
                _ => l,
            });
            let mut sq = ScholarshipQuery {
                query: opt_str(args, "query").map(str::to_string),
                host_country: country.clone(),
                level: norm_level.clone(),
                limit,
                ..Default::default()
            };
            if country.is_some() || norm_level.is_some() {
                sq.profile = Some(ScholarshipProfile {
                    origin_country: country,
                    target_level: norm_level,
                    ..Default::default()
                });
            }
            let items = search_scholarships(sq).map_err(|e| e.to_string())?;
            to_json(&items)
        }
        "tests" | "test" | "exams" => {
            if limit == 0 {
                return Ok("[]".to_string());
            }
            let live_dates = args
                .get("live_dates")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let tq = EntranceTestQuery {
                query: opt_str(args, "query").map(str::to_string),
                country,
                live_dates,
                limit,
                ..Default::default()
            };
            let res = search_entrance_tests(Some(Arc::clone(&services.fetcher)), tq)
                .await
                .map_err(|e| e.to_string())?;
            to_json(&res)
        }
        "visa" | "visas" => {
            if let Some(ref cc) = country {
                let record = bs_social::academia::lookup_student_visa(cc)
                    .ok_or_else(|| format!("no official student visa portal for country '{cc}'"))?;
                to_json(&record)
            } else {
                let all = bs_social::academia::list_student_visa_portals();
                to_json(&all)
            }
        }
        "exchanges" | "exchange" => {
            let query = opt_str(args, "query");
            let norm_level = level
                .as_deref()
                .map(|l| match l.to_ascii_lowercase().as_str() {
                    "undergraduate" => "ug",
                    "master" => "masters",
                    _ => l,
                });
            let items = bs_social::academia::search_exchange_programs(
                query,
                norm_region.as_deref(),
                norm_level,
            );
            to_json(&items)
        }
        other => Err(format!(
            "unsupported academia action '{other}' (expected uni, scholarships, tests, visa, or exchanges)"
        )),
    }
}

pub(crate) async fn run_communities(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{CommunitiesQuery, CommunityPlatform, discover_communities};

    let query = req_str(args, "query")?;
    let mut cq = CommunitiesQuery::new(query);
    cq.persona = opt_str(args, "persona").map(str::to_string);
    if let Some(p_raw) = opt_str(args, "platform") {
        let mut platforms = Vec::new();
        for part in p_raw.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                let parsed: CommunityPlatform = trimmed
                    .parse()
                    .map_err(|e: bs_social::SocialError| e.to_string())?;
                platforms.push(parsed);
            }
        }
        cq.platforms = platforms;
    }
    cq.limit = parse_number(args.get("limit"), 25).min(100);
    if cq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "normalized_query": query.to_ascii_lowercase(),
            "hits": [],
            "platforms_checked": [],
            "warnings": [],
        }));
    }
    let report = discover_communities(Arc::clone(&services.fetcher), cq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_music(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{MusicKind, MusicQuery, search_music};

    let query = req_str(args, "query")?;
    let mut mq = MusicQuery::new(query);
    if let Some(k_raw) = opt_str(args, "kind") {
        mq.kind = k_raw.parse::<MusicKind>().map_err(|e| e.to_string())?;
    }
    mq.source = opt_str(args, "source").map(str::to_string);
    mq.artist = opt_str(args, "artist").map(str::to_string);
    mq.license_type = opt_str(args, "license_type").map(str::to_string);
    mq.audio_source = opt_str(args, "audio_source").map(str::to_string);
    mq.limit = parse_number(args.get("limit"), 10).min(50);
    if mq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "kind": mq.kind,
            "items": [],
            "lyrics": [],
            "stations": [],
            "sfx": [],
            "warnings": [],
        }));
    }
    let report = search_music(Arc::clone(&services.fetcher), mq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_sponsors(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{SponsorsQuery, discover_sponsors};

    let query = req_str(args, "query")?;
    let mut sq = SponsorsQuery::new(query);
    if let Some(handle) = opt_str(args, "handle") {
        let clean = handle.trim().trim_start_matches('@').to_string();
        sq.opencollective_slug = Some(clean.clone());
        sq.github_handles.push(clean);
    }
    if let Some(url) = opt_str(args, "url") {
        sq.event_urls.push(url.to_string());
    }
    sq.limit = parse_number(args.get("limit"), 25).min(100);
    if sq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "hits": [],
            "press_queries": [],
            "warnings": [],
        }));
    }
    let report = discover_sponsors(Arc::clone(&services.fetcher), sq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_investors(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{InvestorQuery, discover_investors};

    let query = req_str(args, "query")?;
    let mut iq = InvestorQuery::new(query);
    iq.stage = opt_str(args, "stage").map(str::to_string);
    iq.sector = opt_str(args, "sector").map(str::to_string);
    iq.geo = opt_str(args, "geo").map(str::to_string);
    iq.limit = parse_number(args.get("limit"), 25).min(100);
    if iq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "hits": [],
            "directory_links": [],
            "iard_fallback_url": "https://adviserinfo.sec.gov/",
            "warnings": [],
        }));
    }
    let report = discover_investors(Arc::clone(&services.fetcher), iq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_visas(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{VisaLookupQuery, VisaType, search_visas};

    let country = opt_str(args, "country")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "country or query must be a non-empty string".to_string())?;
    let limit = args
        .get("limit")
        .map(|v| parse_limit_strict(Some(v), 100, 0, 100))
        .transpose()?;
    if limit == Some(0) {
        return to_json(&json!({
            "country_iso2": country,
            "country_name": country,
            "visa_types": [],
            "portals": [],
            "live_checks": [],
            "warnings": [],
        }));
    }
    let mut q = VisaLookupQuery::new(country);
    if let Some(raw_type) = opt_str(args, "type").or_else(|| opt_str(args, "visa_type")) {
        q.visa_type = Some(raw_type.parse::<VisaType>().map_err(|e| e.to_string())?);
    }
    q.fetch_live = args.get("live").and_then(Value::as_bool).unwrap_or(false);
    let fetcher = q.fetch_live.then(|| Arc::clone(&services.fetcher));
    let mut report = search_visas(fetcher, q).await.map_err(|e| e.to_string())?;
    if let Some(cap) = limit {
        report.portals.truncate(cap);
    }
    to_json(&report)
}

pub(crate) async fn run_shop(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{ShopKind, ShopQuery, search_shop};

    let query = req_str(args, "query")?;
    let kind = match opt_str(args, "kind") {
        Some(raw) => raw.parse::<ShopKind>().map_err(|e| e.to_string())?,
        None => ShopKind::Product,
    };
    let limit = parse_limit_strict(args.get("limit"), 10, 0, 100)?;
    if limit == 0 {
        return to_json(&json!({
            "query": query,
            "currency": opt_str(args, "currency"),
            "fx_used": null,
            "products": [],
            "prices": [],
            "wikidata_matches": [],
            "warnings": [],
            "elapsed_ms": 0,
        }));
    }
    let mut sq = ShopQuery::new(query, kind).with_limit(limit);
    if let Some(cc) = opt_str(args, "country") {
        sq = sq.with_country(cc);
    }
    if let Some(cur) = opt_str(args, "currency") {
        sq = sq.with_currency(cur);
    }
    let report = search_shop(Arc::clone(&services.fetcher), sq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_deals(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{DealCategory, DealsQuery, search_deals};

    let query = opt_str(args, "query").unwrap_or("");
    let category = match opt_str(args, "category") {
        Some(raw) => raw.parse::<DealCategory>().map_err(|e| e.to_string())?,
        None => DealCategory::General,
    };
    let limit = parse_limit_strict(args.get("limit"), 15, 0, 100)?;
    if limit == 0 {
        return to_json(&json!({
            "query": query,
            "category": category,
            "region": opt_str(args, "region"),
            "deals": [],
            "official_offer_urls": [],
            "reddit_subreddits": [],
            "warnings": [],
            "elapsed_ms": 0,
        }));
    }
    let mut dq = DealsQuery::new(query, category).with_limit(limit);
    if let Some(reg) = opt_str(args, "region") {
        dq = dq.with_region(reg);
    }
    let report = search_deals(Arc::clone(&services.fetcher), dq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_prospects(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{ProspectMode, ProspectSource, ProspectsQuery, discover_prospects};

    let query = req_str(args, "query")?;
    let mode = match opt_str(args, "mode") {
        Some(raw) => raw.parse::<ProspectMode>().map_err(|e| e.to_string())?,
        None => ProspectMode::B2b,
    };
    let limit = parse_limit_strict(args.get("limit"), 25, 0, 100)?;
    if limit == 0 {
        return to_json(&json!({
            "query": query,
            "mode": mode,
            "signals": [],
            "warnings": [],
            "elapsed_ms": 0,
        }));
    }
    let mut pq = ProspectsQuery::new(query, mode);
    if let Some(arr) = args.get("sources").and_then(Value::as_array) {
        let mut sources = Vec::new();
        for item in arr {
            if let Some(raw) = item.as_str() {
                let parsed = raw.parse::<ProspectSource>().map_err(|e| e.to_string())?;
                sources.push(parsed);
            }
        }
        if !sources.is_empty() {
            pq.sources = sources;
        }
    }
    if let Some(arr) = args.get("ats_slugs").and_then(Value::as_array) {
        pq.ats_slugs = arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
    }
    pq.app_id = opt_str(args, "app_id").map(str::to_string);
    if let Some(cc) = opt_str(args, "country") {
        pq.country = cc.to_ascii_lowercase();
    }
    pq.limit = limit;
    let report = discover_prospects(Arc::clone(&services.fetcher), pq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

pub(crate) async fn run_safety(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{
        SafetyCategory, SafetyQuery, SafetyRegion, list_safety_sources, search_safety,
    };

    let region = match opt_str(args, "region") {
        Some(raw) => Some(raw.parse::<SafetyRegion>().map_err(|e| e.to_string())?),
        None => None,
    };
    let country = opt_str(args, "country").map(str::to_string);
    if args
        .get("list_sources")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return to_json(&list_safety_sources(region, country.as_deref()));
    }

    let query = req_str(args, "query")?;
    let limit = parse_limit_strict(args.get("limit"), 15, 0, 100)?;
    if let Some(ep_raw) = opt_str(args, "endpoint") {
        let endpoint = bs_social::safety::OpenFdaEndpoint::parse(ep_raw).ok_or_else(|| {
            format!(
                "unsupported openFDA endpoint '{ep_raw}': expected event, label, drugsfda, 510k, or ndc"
            )
        })?;
        if limit == 0 {
            return to_json(&json!({
                "query": query,
                "endpoint": endpoint.as_str(),
                "records": [],
                "warnings": [],
            }));
        }
        let (records, diag) = bs_social::safety::fetch_openfda_endpoint(
            services.fetcher.as_ref(),
            endpoint,
            query,
            limit,
        )
        .await;
        let warnings: Vec<_> = diag.into_iter().collect();
        return to_json(&json!({
            "query": query,
            "endpoint": endpoint.as_str(),
            "source": endpoint.source_name(),
            "records": records,
            "warnings": warnings,
        }));
    }
    let raw_category = opt_str(args, "category").or_else(|| opt_str(args, "kind"));
    let raw_action = opt_str(args, "action");
    let category = match (raw_category, raw_action) {
        (Some(cat), _) => cat.parse::<SafetyCategory>().map_err(|e| {
            format!(
                "{e}. Valid values for 'category'/'action': auto, all, food-recall, drug-recall, device-recall, drug-label, rxnorm, product-recall, vehicle-recall, financial-complaint, drug-pricing, food-score"
            )
        })?,
        (None, Some(act)) => act.parse::<SafetyCategory>().map_err(|e| {
            format!(
                "unknown safety action '{act}': {e}. Valid values for 'action'/'category': auto, all, food-recall, drug-recall, device-recall, drug-label, rxnorm, product-recall, vehicle-recall, financial-complaint, drug-pricing, food-score"
            )
        })?,
        (None, None) => SafetyCategory::All,
    };
    if limit == 0 {
        return to_json(&json!({
            "query": query,
            "category": category,
            "items": [],
            "warnings": [],
            "elapsed_ms": 0,
        }));
    }
    let mut sq = SafetyQuery::new(query, category)
        .with_limit(limit)
        .with_region(region)
        .with_country(country);
    if args.get("model_year").is_some() {
        let year = parse_number(args.get("model_year"), 0);
        if year > 0 && year <= u16::MAX as usize {
            sq = sq.with_model_year(Some(year as u16));
        }
    }
    if let Some(text_only) = args.get("text_only").and_then(Value::as_bool) {
        sq = sq.with_text_only(text_only);
    }
    let report = search_safety(Arc::clone(&services.fetcher), sq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

/// Handler for `markets` (#53): read-only global markets source routing via `bs_social::markets`.
pub(crate) async fn run_markets(args: &Map<String, Value>) -> Result<String, String> {
    let query_text = opt_str(args, "query").unwrap_or("").to_string();
    let country = opt_str(args, "country").map(str::to_string);
    let category = match opt_str(args, "category") {
        Some(raw) => {
            let parsed = bs_social::markets::MarketCategory::parse(raw).ok_or_else(|| {
                format!(
                    "unknown market category '{raw}'; expected one of: central-banks, equities, filings, crypto, defi, prediction, trade, commodities, sanctions, macro"
                )
            })?;
            Some(parsed)
        }
        None => None,
    };
    let limit = parse_number(args.get("limit"), bs_social::markets::DEFAULT_MARKETS_LIMIT).min(100);
    let offline = args
        .get("offline")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mq = bs_social::markets::MarketsQuery {
        query: query_text,
        country,
        category,
        limit,
        offline,
    };
    let report = if offline {
        bs_social::markets::execute_markets_offline_or_stub(&mq)
    } else {
        bs_social::markets::route_markets(&mq)
    };
    let supported_countries_count = bs_social::markets::supported_market_countries().len();

    to_json(&json!({
        "action": "markets",
        "query": report.query,
        "country": report.country,
        "category": report.category,
        "sources": report.sources,
        "disclaimer": bs_social::markets::MARKETS_DISCLAIMER,
        "supported_countries_count": supported_countries_count,
        "offline": report.offline,
        "warnings": report.warnings,
    }))
}

const MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES: usize = 512 * 1024;

/// Read-only handler for `watch` (`list`/`status` opt-in config-gated + stateless `diff`
/// with `previous_snapshot <= 512 KiB` wrapped in `delimit_untrusted`). Zero persistent writes.
pub(crate) async fn run_watch(args: &Map<String, Value>) -> Result<String, String> {
    let raw_mode = opt_str(args, "mode")
        .or_else(|| opt_str(args, "subaction"))
        .or_else(|| opt_str(args, "action"))
        .unwrap_or("status")
        .to_ascii_lowercase();

    let is_price_mode = raw_mode == "price";
    match raw_mode.as_str() {
        "add" | "remove" | "rm" | "delete" | "check" | "run" | "clear" | "update" => {
            return Err(format!(
                "watch.{raw_mode} is disabled in read-only MCP mode (use CLI `bs watch` for persistent operations)"
            ));
        }
        "status" | "list" | "diff" | "watch" | "price" => {}
        other => {
            return Err(format!(
                "unsupported watch mode '{other}': expected list, status, diff, or price"
            ));
        }
    }

    let css_selector = opt_str(args, "css").or_else(|| opt_str(args, "css_selector"));
    let json_path = opt_str(args, "json_path");
    let preset = opt_str(args, "preset");

    let validated_url = if let Some(raw_url) = opt_str(args, "url") {
        let parsed = bs_core::ssrf::validate_public_http_url(raw_url)
            .map_err(|e| format!("SSRF_BLOCKED: invalid watch url '{raw_url}': {e}"))?;
        Some(parsed.as_str().to_string())
    } else {
        None
    };

    if let Some(prev_val) = args.get("previous_snapshot")
        && !prev_val.is_null()
    {
        let prev = prev_val
            .as_str()
            .ok_or_else(|| "previous_snapshot must be a string".to_string())?;
        if prev.len() > MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES {
            return Err(format!(
                "previous_snapshot exceeds maximum size of 512 KiB ({MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES} bytes, got {})",
                prev.len()
            ));
        }
        let wrapped_prev = bs_core::compact::delimit_untrusted("watch.previous_snapshot", prev);
        let url = validated_url.as_deref();
        if let Some(curr_val) = args.get("current_snapshot")
            && !curr_val.is_null()
        {
            let curr = curr_val
                .as_str()
                .ok_or_else(|| "current_snapshot must be a string".to_string())?;
            if curr.len() > MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES {
                return Err(format!(
                    "current_snapshot exceeds maximum size of 512 KiB ({MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES} bytes, got {})",
                    curr.len()
                ));
            }
            let wrapped_curr = bs_core::compact::delimit_untrusted("watch.current_snapshot", curr);
            let prev_lines: std::collections::BTreeSet<&str> = prev.lines().collect();
            let curr_lines: std::collections::BTreeSet<&str> = curr.lines().collect();
            let added_lines: Vec<&str> = curr_lines.difference(&prev_lines).copied().collect();
            let removed_lines: Vec<&str> = prev_lines.difference(&curr_lines).copied().collect();
            let changed = !added_lines.is_empty() || !removed_lines.is_empty();
            return to_json(&json!({
                "action": "watch",
                "mode": if is_price_mode { "price" } else { "diff" },
                "read_only": true,
                "url": url,
                "css": css_selector,
                "json_path": json_path,
                "preset": preset,
                "changed": changed,
                "previous_snapshot_bytes": prev.len(),
                "current_snapshot_bytes": curr.len(),
                "added_lines": added_lines,
                "removed_lines": removed_lines,
                "previous_snapshot_untrusted": wrapped_prev,
                "current_snapshot_untrusted": wrapped_curr,
            }));
        }
        return to_json(&json!({
            "action": "watch",
            "mode": if is_price_mode { "price" } else { "diff" },
            "read_only": true,
            "url": url,
            "css": css_selector,
            "json_path": json_path,
            "preset": preset,
            "changed": Value::Null,
            "previous_snapshot_bytes": prev.len(),
            "previous_snapshot_untrusted": wrapped_prev,
            "note": "Pass current_snapshot alongside previous_snapshot to compute diff and changed boolean.",
        }));
    }

    let mode = match raw_mode.as_str() {
        "list" => "list",
        "price" => "price",
        _ => "status",
    };
    to_json(&json!({
        "status": "ok",
        "action": "watch",
        "mode": mode,
        "read_only": true,
        "configured": false,
        "enabled": false,
        "url": validated_url,
        "css": css_selector,
        "json_path": json_path,
        "preset": preset,
        "items": [],
        "note": "No watch jobs are configured in read-only MCP mode; manage watches via CLI `bs watch`."
    }))
}

/// Read-only handler for `analytics` (`query`/`summary`; zero DB file creation if absent).
pub(crate) async fn run_analytics(args: &Map<String, Value>) -> Result<String, String> {
    let raw_mode = opt_str(args, "mode")
        .or_else(|| opt_str(args, "subaction"))
        .or_else(|| opt_str(args, "action"))
        .unwrap_or("query")
        .to_ascii_lowercase();

    match raw_mode.as_str() {
        "record" | "prune" | "clear" | "delete" | "reset" | "write" => {
            return Err(format!(
                "analytics.{raw_mode} is disabled in read-only MCP mode (use CLI `bs analytics {raw_mode}`)"
            ));
        }
        "query" | "summary" | "analytics" => {}
        other => {
            return Err(format!(
                "unsupported analytics mode '{other}': expected query or summary"
            ));
        }
    }

    if raw_mode == "summary" {
        return to_json(&json!({
            "status": "ok",
            "action": "analytics",
            "mode": "summary",
            "read_only": true,
            "configured": false,
            "summary": {
                "total_events": 0,
                "days": []
            },
            "note": "No analytics events recorded yet; manage analytics via CLI `bs analytics`."
        }));
    }

    to_json(&json!({
        "status": "ok",
        "action": "analytics",
        "mode": "query",
        "read_only": true,
        "configured": false,
        "events": [],
        "note": "No analytics events recorded yet; manage analytics via CLI `bs analytics`."
    }))
}

fn canonical_runtime_models_dir() -> PathBuf {
    if let Some(cache) = std::env::var_os("BS_CACHE_DIR").filter(|s| !s.is_empty()) {
        return PathBuf::from(cache).join("models");
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|s| !s.is_empty()) {
        return PathBuf::from(xdg).join("beast-search").join("models");
    }
    #[cfg(target_os = "windows")]
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").filter(|s| !s.is_empty()) {
        return PathBuf::from(local_app_data)
            .join("beast-search")
            .join("models");
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".cache")
        .join("beast-search")
        .join("models")
}

/// Returns read-only 7-field `RuntimeAssetsStatus` JSON payload for `status`,
/// honoring the W05 split verdict (`compact-extract` = `NO-GO` / deterministic fallback,
/// `static-embed` = `ADJUST`).
pub(crate) fn run_status_payload() -> Value {
    let models_dir = canonical_runtime_models_dir();
    let mut status = bs_core::local_runtime::probe_runtime_assets_status(&models_dir);
    // W05 split verdict: compact-extract is NO-GO (deterministic fallback only);
    // never report fake neural compact-extract readiness.
    status.compact_extract_ready = false;
    status.ready =
        status.compact_extract_ready && status.static_embed_ready && status.last_error.is_none();
    json!({
        "runtime_assets_status": status,
    })
}

pub(crate) async fn run_skill_search(
    args: &Map<String, Value>,
    services: &McpServices,
    allow_local_roots: &[PathBuf],
) -> Result<String, String> {
    use bs_dev::skill_search::{
        DiscoveryOptions, SkillTarget, discover_skills, inspect_mcp_json_file, inspect_skill_dir,
        inspect_skill_zip, load_pin_file, parse_target,
    };
    let target = opt_str(args, "target")
        .or_else(|| opt_str(args, "query"))
        .ok_or_else(|| "target or query must be a non-empty string".to_string())?;
    if opt_str(args, "pin").is_some() {
        return Err(
            "skill_search.pin is disabled in read-only MCP mode (use CLI `bs skill-search --pin <path>` to write pin snapshots)"
                .to_string(),
        );
    }
    let baseline = match opt_str(args, "verify_pin") {
        Some(p) => {
            let safe_pin = crate::domain_exec::validate_local_path_for_mcp(
                p,
                allow_local_roots,
                "skill_search.verify_pin",
            )?;
            Some(load_pin_file(&safe_pin).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    // Classify lexically BEFORE `parse_target` so `parse_target`'s `.exists()` check
    // cannot act as a filesystem existence oracle or misroute `owner/repo` to CWD.
    let trimmed = target.trim();
    let lower = trimmed.to_ascii_lowercase();
    let is_remote_url = lower.starts_with("http://") || lower.starts_with("https://");
    if !is_remote_url {
        if lower.ends_with(".zip") {
            let safe_zip = crate::domain_exec::validate_local_path_for_mcp(
                trimmed,
                allow_local_roots,
                "skill_search.zip",
            )?;
            let report =
                inspect_skill_zip(&safe_zip, baseline.as_ref()).map_err(|e| e.to_string())?;
            return to_json(&report);
        }
        if lower.ends_with("mcp.json") {
            let safe_mcp = crate::domain_exec::validate_local_path_for_mcp(
                trimmed,
                allow_local_roots,
                "skill_search.mcp_json",
            )?;
            let report =
                inspect_mcp_json_file(&safe_mcp, baseline.as_ref()).map_err(|e| e.to_string())?;
            return to_json(&report);
        }
        if crate::domain_exec::looks_like_local_path_lexical(trimmed) {
            let safe_dir = crate::domain_exec::validate_local_path_for_mcp(
                trimmed,
                allow_local_roots,
                "skill_search.local_dir",
            )?;
            let report =
                inspect_skill_dir(&safe_dir, baseline.as_ref()).map_err(|e| e.to_string())?;
            return to_json(&report);
        }
        if crate::domain_exec::is_safe_github_slug(trimmed) {
            let limit = parse_limit_strict(args.get("limit"), 10, 0, 50)?;
            if limit == 0 {
                return to_json(&json!({
                    "query": trimmed,
                    "candidates": [],
                    "sources_queried": [],
                    "warnings": [],
                }));
            }
            let opts = DiscoveryOptions {
                limit,
                ..Default::default()
            };
            let res = discover_skills(Some(services.fetcher.as_ref()), trimmed, &opts).await;
            return to_json(&res);
        }
    }
    match parse_target(target) {
        SkillTarget::LocalDir(p) => {
            let safe_dir = crate::domain_exec::validate_local_path_for_mcp(
                &p,
                allow_local_roots,
                "skill_search.local_dir",
            )?;
            let report =
                inspect_skill_dir(&safe_dir, baseline.as_ref()).map_err(|e| e.to_string())?;
            to_json(&report)
        }
        SkillTarget::ZipArchive(p) => {
            let safe_zip = crate::domain_exec::validate_local_path_for_mcp(
                &p,
                allow_local_roots,
                "skill_search.zip",
            )?;
            let report =
                inspect_skill_zip(&safe_zip, baseline.as_ref()).map_err(|e| e.to_string())?;
            to_json(&report)
        }
        SkillTarget::McpJson(p) => {
            let safe_mcp = crate::domain_exec::validate_local_path_for_mcp(
                &p,
                allow_local_roots,
                "skill_search.mcp_json",
            )?;
            let report =
                inspect_mcp_json_file(&safe_mcp, baseline.as_ref()).map_err(|e| e.to_string())?;
            to_json(&report)
        }
        SkillTarget::Keywords(q) => {
            let limit = parse_limit_strict(args.get("limit"), 10, 0, 50)?;
            if limit == 0 {
                return to_json(&json!({
                    "query": q,
                    "candidates": [],
                    "sources_queried": [],
                    "warnings": [],
                }));
            }
            let opts = DiscoveryOptions {
                limit,
                ..Default::default()
            };
            let res = discover_skills(Some(services.fetcher.as_ref()), &q, &opts).await;
            to_json(&res)
        }
        SkillTarget::OwnerRepo { owner, repo } => {
            let limit = parse_limit_strict(args.get("limit"), 10, 0, 50)?;
            let query = format!("{owner}/{repo}");
            if limit == 0 {
                return to_json(&json!({
                    "query": query,
                    "candidates": [],
                    "sources_queried": [],
                    "warnings": [],
                }));
            }
            let opts = DiscoveryOptions {
                limit,
                ..Default::default()
            };
            let res = discover_skills(Some(services.fetcher.as_ref()), &query, &opts).await;
            to_json(&res)
        }
        SkillTarget::Url(u) => {
            let limit = parse_limit_strict(args.get("limit"), 10, 0, 50)?;
            if limit == 0 {
                return to_json(&json!({
                    "query": u,
                    "candidates": [],
                    "sources_queried": [],
                    "warnings": [],
                }));
            }
            let opts = DiscoveryOptions {
                limit,
                ..Default::default()
            };
            let res = discover_skills(Some(services.fetcher.as_ref()), &u, &opts).await;
            to_json(&res)
        }
    }
}

pub(crate) async fn run_vuln(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_dev::pkg::ManifestDep;
    use bs_osint::sec::{
        VulnReport, VulnSource,
        vuln::{
            fetch_cisa_kev, fetch_epss_scores, fetch_ghsa_advisory, fetch_nvd_cve, fetch_osv_vuln,
            lookup_cisa_kev,
        },
    };

    let query = req_str(args, "query")?;
    let ecosystem = opt_str(args, "ecosystem");
    let source = opt_str(args, "source")
        .unwrap_or("all")
        .to_ascii_lowercase();
    let limit = parse_number(args.get("limit"), 15).min(50);
    if limit == 0 {
        return to_json(&json!({
            "tool": "vuln",
            "query": query,
            "ecosystem": ecosystem,
            "source": source,
            "count": 0,
            "reports": [],
            "warnings": [],
        }));
    }
    let upper = query.to_ascii_uppercase();
    let fetcher = ArcFetcher(Arc::clone(&services.fetcher));
    let mut warnings: Vec<String> = Vec::new();
    let mut reports: Vec<VulnReport> = Vec::new();

    if upper.starts_with("CVE-") {
        let want_nvd = matches!(source.as_str(), "all" | "nvd");
        let want_kev = matches!(source.as_str(), "all" | "kev");
        let want_epss = matches!(source.as_str(), "all" | "epss");
        let (nvd_res, kev_res, epss_res) = tokio::join!(
            async {
                if want_nvd {
                    Some(fetch_nvd_cve(&fetcher, &upper).await)
                } else {
                    None
                }
            },
            async {
                if want_kev {
                    Some(fetch_cisa_kev(&fetcher).await)
                } else {
                    None
                }
            },
            async {
                if want_epss {
                    Some(fetch_epss_scores(&fetcher, &[upper.as_str()]).await)
                } else {
                    None
                }
            }
        );

        if let Some(res) = nvd_res {
            match res {
                Ok(mut r) => reports.append(&mut r),
                Err(e) => warnings.push(format!("nvd: {e}")),
            }
        }
        if let Some(res) = kev_res {
            match res {
                Ok(catalog) => {
                    if let Some(kev_hit) = lookup_cisa_kev(&catalog, &upper) {
                        if let Some(first) = reports.first_mut() {
                            first.kev = kev_hit.kev.clone();
                        } else {
                            reports.push(kev_hit.clone());
                        }
                    }
                }
                Err(e) => warnings.push(format!("cisa_kev: {e}")),
            }
        }
        if let Some(res) = epss_res {
            match res {
                Ok(epss_map) => {
                    if let Some(score) = epss_map.get(&upper) {
                        if let Some(first) = reports.first_mut() {
                            first.epss = Some(score.clone());
                        } else {
                            let mut r = VulnReport::new(&upper, VulnSource::Epss);
                            r.epss = Some(score.clone());
                            reports.push(r);
                        }
                    }
                }
                Err(e) => warnings.push(format!("first_epss: {e}")),
            }
        }
    } else if upper.starts_with("GHSA-") {
        match fetch_ghsa_advisory(&fetcher, &upper).await {
            Ok(r) => reports.push(r),
            Err(e) => {
                warnings.push(format!("ghsa: {e}"));
                if source == "all" {
                    match fetch_osv_vuln(&fetcher, &upper).await {
                        Ok(r) => reports.push(r),
                        Err(e2) => warnings.push(format!("osv: {e2}")),
                    }
                }
            }
        }
    } else if upper.starts_with("RUSTSEC-")
        || upper.starts_with("OSV-")
        || upper.starts_with("PYSEC-")
        || upper.starts_with("GO-")
        || upper.starts_with("DSA-")
        || upper.starts_with("ALAS-")
        || upper.starts_with("RHSA-")
    {
        match fetch_osv_vuln(&fetcher, &upper).await {
            Ok(r) => reports.push(r),
            Err(e) => warnings.push(format!("osv: {e}")),
        }
    } else if let Some(eco_raw) = ecosystem {
        let eco = parse_pkg_ecosystem(eco_raw).ok_or_else(|| {
            format_mcp_invalid_value(
                "package ecosystem",
                eco_raw,
                &[
                    "crates",
                    "npm",
                    "pypi",
                    "go",
                    "maven",
                    "nuget",
                    "rubygems",
                    "packagist",
                    "hex",
                    "pub",
                    "cocoapods",
                    "homebrew",
                ],
                r#"{"action":"vuln","query":"serde","ecosystem":"crates"}"#,
            )
        })?;
        let dep = ManifestDep {
            name: query.to_string(),
            version: None,
            ecosystem: eco,
        };
        let advisories = bs_dev::pkg::osv::check_advisories(&fetcher, &[dep])
            .await
            .map_err(|e| e.to_string())?;
        for adv in advisories.into_iter().flatten().take(limit) {
            let mut r = VulnReport::new(&adv.id, VulnSource::Osv);
            r.summary = (!adv.summary.is_empty()).then_some(adv.summary);
            r.aliases = adv.aliases;
            if let Some(sev) = adv.severity.as_deref() {
                r.severity = bs_osint::sec::Severity::from_label(sev);
            }
            if !adv.url.is_empty() {
                r.references.push(adv.url);
            }
            reports.push(r);
        }
    } else if query.contains('-') && !query.contains(' ') {
        match fetch_osv_vuln(&fetcher, query).await {
            Ok(r) => reports.push(r),
            Err(e) => warnings.push(format!("osv: {e}")),
        }
    } else {
        warnings.push(format!(
            "'{query}' is not a CVE-/GHSA-/OSV advisory ID; searching CISA KEV catalog by keyword (use a CVE-YYYY-NNNN or GHSA-... ID for exact lookup)"
        ));
        let needle = query.to_ascii_lowercase();
        match fetch_cisa_kev(&fetcher).await {
            Ok(catalog) => {
                for r in catalog {
                    let matched = r.id.to_ascii_lowercase().contains(&needle)
                        || r.title
                            .as_deref()
                            .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                        || r.summary
                            .as_deref()
                            .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                        || r.kev.as_ref().is_some_and(|k| {
                            k.vendor_project
                                .as_deref()
                                .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                                || k.product
                                    .as_deref()
                                    .is_some_and(|s| s.to_ascii_lowercase().contains(&needle))
                        });
                    if matched {
                        reports.push(r);
                    }
                }
            }
            Err(e) => warnings.push(format!("cisa_kev: {e}")),
        }
    }

    reports.truncate(limit);
    to_json(&json!({
        "tool": "vuln",
        "query": query,
        "ecosystem": ecosystem,
        "source": source,
        "count": reports.len(),
        "reports": reports,
        "warnings": warnings,
    }))
}

pub(crate) async fn run_site_check(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_core::traits::HttpMethod;
    use bs_osint::sec::site_check::{
        DnsPosture, SiteCheckReport, build_doh_url, build_site_check_advisories,
        evaluate_security_headers, is_dnssec_validated, is_valid_site_host, parse_doh_response,
        parse_urlhaus_response, urlhaus_lookup_url,
    };
    use std::collections::BTreeMap;

    let raw_url = req_str(args, "url")?;
    let checked_url = if raw_url
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        || raw_url
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
    {
        raw_url.to_string()
    } else if detect_non_http_rfc3986_scheme(raw_url).is_some() {
        return Err(format!(
            "invalid url '{raw_url}': only http:// and https:// schemes are allowed"
        ));
    } else {
        format!("https://{raw_url}")
    };
    let parsed_url = bs_core::ssrf::validate_public_http_url(&checked_url)
        .map_err(|e| format!("invalid url '{raw_url}': {e}"))?;
    let domain = parsed_url.host.to_ascii_lowercase();
    if !is_valid_site_host(&domain) {
        return Err(format!(
            "invalid url '{raw_url}': host '{domain}' must be a valid public domain with a TLD or public IP address"
        ));
    }
    let checked_url = parsed_url.as_str().to_string();

    let checks: Vec<String> = args
        .get("checks")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_else(|| {
            vec![
                "headers".to_string(),
                "dns".to_string(),
                "reputation".to_string(),
            ]
        });

    let want_headers = checks.iter().any(|c| c == "headers");
    let want_tls = checks.iter().any(|c| c == "tls");
    let want_dns = checks.iter().any(|c| c == "dns");
    let want_rep = checks.iter().any(|c| c == "reputation" || c == "blocklist");
    let fetcher = ArcFetcher(Arc::clone(&services.fetcher));
    let mut warnings: Vec<String> = Vec::new();
    if want_tls {
        warnings.push("tls: check is not implemented in MCP site_check (returns null)".to_string());
    }

    let (hdr_res, dns_res, rep_res) = tokio::join!(
        async {
            if !want_headers {
                return None;
            }
            let mut req = FetchRequest::get(&checked_url);
            req.allow_fallbacks = false;
            req.solve_challenges = false;
            req.timeout_ms = 12_000;
            Some(fetcher.fetch(req).await)
        },
        async {
            if !want_dns {
                return None;
            }
            let mx_url = build_doh_url(&domain, "MX");
            let txt_url = build_doh_url(&domain, "TXT");
            let dmarc_name = format!("_dmarc.{domain}");
            let dmarc_url = build_doh_url(&dmarc_name, "TXT");
            let make_req = |u: String| {
                let mut r = FetchRequest::get(u);
                r.impersonate = bs_core::traits::ImpersonateProfile::None;
                r.stealthy_headers = false;
                r.allow_fallbacks = false;
                r.solve_challenges = false;
                r.timeout_ms = 8_000;
                r.headers
                    .push(("Accept".to_string(), "application/dns-json".to_string()));
                r
            };
            let (mx_r, txt_r, dmarc_r) = tokio::join!(
                fetcher.fetch(make_req(mx_url)),
                fetcher.fetch(make_req(txt_url)),
                fetcher.fetch(make_req(dmarc_url)),
            );
            Some((mx_r, txt_r, dmarc_r))
        },
        async {
            if !want_rep {
                return None;
            }
            let auth_key = std::env::var("BS_URLHAUS_AUTH_KEY")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let mut headers = Vec::new();
            if let Some(key) = auth_key {
                headers.push(("Auth-Key".to_string(), key));
            }
            let req = FetchRequest {
                url: urlhaus_lookup_url(),
                method: HttpMethod::Post,
                headers,
                body: Some(format!("host={domain}").into_bytes()),
                content_type: Some("application/x-www-form-urlencoded".to_string()),
                allow_fallbacks: false,
                solve_challenges: false,
                timeout_ms: 8_000,
                ..Default::default()
            };
            Some(fetcher.fetch(req).await)
        }
    );

    let headers_map = match hdr_res {
        Some(Ok(resp)) => {
            let mut m = BTreeMap::new();
            for (k, v) in &resp.headers {
                m.insert(k.to_ascii_lowercase(), v.clone());
            }
            m
        }
        Some(Err(e)) => {
            warnings.push(format!("headers: {e}"));
            BTreeMap::new()
        }
        None => BTreeMap::new(),
    };
    let headers_report = evaluate_security_headers(&headers_map);

    let dns_posture = dns_res.map(|(mx_r, txt_r, dmarc_r)| {
        let mut dnssec = false;
        let mut mx_records = Vec::new();
        let mut txt_records = Vec::new();
        let mut dmarc_records = Vec::new();
        if let Ok(r) = mx_r {
            if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body))
                && parsed.status == 0
            {
                dnssec = dnssec || is_dnssec_validated(&parsed);
                mx_records = parsed.answer.into_iter().map(|a| a.data).collect();
            }
        } else if let Err(e) = mx_r {
            warnings.push(format!("dns.mx: {e}"));
        }
        if let Ok(r) = txt_r {
            if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body))
                && parsed.status == 0
            {
                dnssec = dnssec || is_dnssec_validated(&parsed);
                txt_records = parsed.answer.into_iter().map(|a| a.data).collect();
            }
        } else if let Err(e) = txt_r {
            warnings.push(format!("dns.txt: {e}"));
        }
        if let Ok(r) = dmarc_r {
            if let Ok(parsed) = parse_doh_response(&String::from_utf8_lossy(&r.body))
                && parsed.status == 0
            {
                dmarc_records = parsed.answer.into_iter().map(|a| a.data).collect();
            }
        } else if let Err(e) = dmarc_r {
            warnings.push(format!("dns.dmarc: {e}"));
        }
        DnsPosture::from_doh_records(dnssec, mx_records, txt_records, dmarc_records)
    });

    let mut blocklists = Vec::new();
    let has_urlhaus_key = std::env::var("BS_URLHAUS_AUTH_KEY")
        .ok()
        .is_some_and(|s| !s.trim().is_empty());
    match rep_res {
        Some(Ok(resp)) if resp.status == 401 => {
            if has_urlhaus_key {
                warnings
                    .push("reputation.urlhaus: HTTP 401 (check BS_URLHAUS_AUTH_KEY)".to_string());
            } else {
                warnings.push(
                    "reputation.urlhaus: skipped (HTTP 401; set BS_URLHAUS_AUTH_KEY to enable)"
                        .to_string(),
                );
            }
        }
        Some(Ok(resp)) => {
            let body = String::from_utf8_lossy(&resp.body);
            blocklists.push(parse_urlhaus_response(&domain, &body));
        }
        Some(Err(e)) => {
            let msg = e.to_string();
            if msg.contains("401") && !has_urlhaus_key {
                warnings.push(
                    "reputation.urlhaus: skipped (HTTP 401; set BS_URLHAUS_AUTH_KEY to enable)"
                        .to_string(),
                );
            } else {
                warnings.push(format!("reputation.urlhaus: {msg}"));
            }
        }
        None => {}
    }

    let advisories =
        build_site_check_advisories(&headers_report, None, dns_posture.as_ref(), &blocklists);
    let report = SiteCheckReport {
        domain,
        checked_url,
        headers: headers_report,
        tls: None,
        dns: dns_posture,
        blocklists,
        advisories,
    };

    to_json(&json!({
        "tool": "site_check",
        "checks": checks,
        "report": report,
        "warnings": warnings,
    }))
}

pub(crate) async fn run_patents(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{PatentQuery, search_patents};

    let query = req_str(args, "query")?;
    let mut pq = PatentQuery::new(query);
    pq.limit = parse_number(args.get("limit"), 10).min(50);
    if pq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "items": [],
            "warnings": [],
        }));
    }
    let res = search_patents(Arc::clone(&services.fetcher), pq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&res)
}

pub(crate) async fn run_legal(
    args: &Map<String, Value>,
    services: &McpServices,
) -> Result<String, String> {
    use bs_social::{
        LegalJurisdiction, LegalQuery, LegalSourceKind, list_legal_sources, search_legal,
    };

    if args
        .get("list_sources")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let country = opt_str(args, "country")
            .map(|c| {
                c.parse::<LegalJurisdiction>()
                    .map_err(|e: bs_social::SocialError| e.to_string())
            })
            .transpose()?;
        return to_json(&list_legal_sources(country));
    }
    let query = req_str(args, "query")?;
    let mut lq = LegalQuery::new(query);
    if let Some(c) = opt_str(args, "country") {
        let parsed = c
            .parse::<LegalJurisdiction>()
            .map_err(|e: bs_social::SocialError| e.to_string())?;
        lq.country = Some(parsed);
    }
    if let Some(k) = opt_str(args, "kind") {
        let parsed = k
            .parse::<LegalSourceKind>()
            .map_err(|e: bs_social::SocialError| e.to_string())?;
        lq.kind = Some(parsed);
    }
    lq.limit = parse_number(args.get("limit"), 15).min(50);
    if lq.limit == 0 {
        return to_json(&json!({
            "query": query,
            "jurisdictions": [],
            "items": [],
            "sources_consulted": [],
            "warnings": [],
        }));
    }
    let report = search_legal(Arc::clone(&services.fetcher), lq)
        .await
        .map_err(|e| e.to_string())?;
    to_json(&report)
}

/// Detects an RFC 3986 URI scheme (`^[A-Za-z][A-Za-z0-9+.-]*:`) other than `http:`/`https:`,
/// while excluding `host:port` (e.g. `example.com:8080`, `localhost:3000/path`) and Windows
/// drive letters (e.g. `C:\Windows`, `C:/foo`).
fn detect_non_http_rfc3986_scheme(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let (scheme, rest) = trimmed.split_once(':')?;
    let bytes = scheme.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return None;
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return None;
    }
    // Exclude Windows drive letters (e.g. C:\... or C:/...).
    if scheme.len() == 1 && (rest.starts_with('\\') || rest.starts_with('/')) {
        return None;
    }
    // Exclude host:port (e.g. example.com:8080 or localhost:3000/path).
    let authority_tail = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    if !authority_tail.is_empty() && authority_tail.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(scheme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bs_core::traits::{ExtractOptions, ExtractedPage, Extractor, SearchProvider, SearchResult};
    use std::sync::Mutex;

    struct RecordingFetcher {
        urls: Arc<Mutex<Vec<String>>>,
        responder: fn(&str) -> (u16, String),
    }

    #[async_trait]
    impl Fetcher for RecordingFetcher {
        async fn fetch(&self, req: FetchRequest) -> CoreResult<FetchResponse> {
            self.urls.lock().expect("lock").push(req.url.clone());
            let (status, body) = (self.responder)(&req.url);
            Ok(FetchResponse {
                url: req.url,
                status,
                headers: vec![("content-type".to_string(), "application/json".to_string())],
                body: body.into_bytes().into(),
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                title: None,
                text: None,
                elapsed_ms: 0,
            })
        }
    }

    struct EmptySearch;

    #[async_trait]
    impl SearchProvider for EmptySearch {
        fn name(&self) -> &'static str {
            "empty"
        }

        async fn search(&self, _query: &str, _limit: usize) -> CoreResult<SearchResult> {
            Ok(SearchResult::default())
        }
    }

    struct EmptyExtractor;

    impl Extractor for EmptyExtractor {
        fn extract_into(
            &self,
            _: &[u8],
            opts: &ExtractOptions,
            _: &mut String,
        ) -> CoreResult<ExtractedPage> {
            Ok(ExtractedPage {
                url: opts.base_url.clone(),
                title: String::new(),
                text: String::new(),
                link_count: 0,
            })
        }
    }

    fn make_services(fetcher: Arc<dyn Fetcher>) -> McpServices {
        McpServices {
            fetcher,
            search: Arc::new(EmptySearch),
            extractor: Arc::new(EmptyExtractor),
            challenge_solver: None,
            cdp_bridge: None,
        }
    }

    #[test]
    fn academia_region_normalization_and_matching() {
        assert_eq!(normalize_academia_region("Europe"), "eu");
        assert_eq!(normalize_academia_region("eu"), "eu");
        assert_eq!(normalize_academia_region("european union"), "eu");
        assert_eq!(normalize_academia_region("Asia"), "apac");
        assert_eq!(normalize_academia_region("global"), "global");

        assert!(!region_matches_country("eu", Some("US")));
        assert!(region_matches_country("eu", Some("DE")));
        assert!(region_matches_country("eu", Some("FR")));
        assert!(region_matches_country("eu", Some("GB")));
        assert!(!region_matches_country("eu", None));
        assert!(region_matches_country("global", Some("US")));
        assert!(region_matches_country("de", Some("DE")));
        assert!(!region_matches_country("de", Some("FR")));
    }

    #[tokio::test]
    async fn run_academia_filters_us_institutions_when_region_europe() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls,
            responder: |url| {
                if url.contains("openalex.org") {
                    (
                        200,
                        json!({
                            "results": [
                                {
                                    "id": "https://openalex.org/I1",
                                    "display_name": "US Institute",
                                    "country_code": "US",
                                    "homepage_url": "https://us.example.edu"
                                },
                                {
                                    "id": "https://openalex.org/I2",
                                    "display_name": "Berlin University",
                                    "country_code": "DE",
                                    "homepage_url": "https://de.example.edu"
                                }
                            ]
                        })
                        .to_string(),
                    )
                } else {
                    (200, json!({"items": [], "results": []}).to_string())
                }
            },
        });
        let services = make_services(fetcher);
        let mut args = Map::new();
        args.insert("action".to_string(), json!("uni"));
        args.insert("query".to_string(), json!("Institute"));
        args.insert("region".to_string(), json!("europe"));
        args.insert("limit".to_string(), json!(5));

        let out = run_academia(&args, &services)
            .await
            .expect("academia should succeed");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        let items = parsed["items"].as_array().expect("items array");
        assert!(
            !items
                .iter()
                .any(|item| item["country_code"].as_str() == Some("US")),
            "US institution must be excluded when region='europe': {items:?}"
        );
        assert!(
            items
                .iter()
                .any(|item| item["country_code"].as_str() == Some("DE")),
            "DE institution should remain when region='europe': {items:?}"
        );
    }

    #[tokio::test]
    async fn run_safety_routes_action_food_score_and_rejects_unknown_action() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| {
                (
                    200,
                    json!({
                        "status": 1,
                        "product": {
                            "code": "3017620422003",
                            "product_name": "Test Spread",
                            "brands": "TestBrand",
                            "nutriscore_grade": "e"
                        }
                    })
                    .to_string(),
                )
            },
        });
        let services = make_services(fetcher);

        let mut args = Map::new();
        args.insert("query".to_string(), json!("3017620422003"));
        args.insert("action".to_string(), json!("food-score"));
        let out = run_safety(&args, &services)
            .await
            .expect("food-score action should succeed");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(parsed["category"].as_str(), Some("food-score"));
        assert!(
            urls.lock()
                .expect("lock")
                .iter()
                .any(|u| u.contains("openfoodfacts")),
            "expected openfoodfacts request"
        );

        let mut bad_args = Map::new();
        bad_args.insert("query".to_string(), json!("aspirin"));
        bad_args.insert("action".to_string(), json!("not-a-real-action"));
        let err = run_safety(&bad_args, &services)
            .await
            .expect_err("unknown action must fail instead of falling back");
        assert!(
            err.contains("unknown safety action") && err.contains("food-score"),
            "unexpected error message: {err}"
        );
    }

    #[tokio::test]
    async fn run_pkg_maps_registry_or_errors_with_hint() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| {
                (
                    200,
                    json!({
                        "name": "left-pad",
                        "dist-tags": { "latest": "1.3.0" },
                        "versions": {
                            "1.3.0": { "name": "left-pad", "version": "1.3.0" }
                        }
                    })
                    .to_string(),
                )
            },
        });
        let services = make_services(fetcher);

        let mut valid_args = Map::new();
        valid_args.insert("name".to_string(), json!("left-pad"));
        valid_args.insert("registry".to_string(), json!("npm"));
        valid_args.insert("advisories".to_string(), json!(false));
        let out = run_pkg(&valid_args, &services, &[])
            .await
            .expect("registry='npm' should map to npm ecosystem");
        assert!(out.contains("left-pad"));
        assert!(
            urls.lock()
                .expect("lock")
                .iter()
                .any(|u| u.contains("registry.npmjs.org")),
            "expected npm registry URL"
        );

        let mut bad_args = Map::new();
        bad_args.insert("name".to_string(), json!("serde"));
        bad_args.insert("registry".to_string(), json!("bogus-registry"));
        bad_args.insert("advisories".to_string(), json!(false));
        let err = run_pkg(&bad_args, &services, &[])
            .await
            .expect_err("unrecognized registry must error instead of defaulting to crates_io");
        assert!(
            err.contains("bogus-registry") && err.contains("ecosystem"),
            "unexpected error message: {err}"
        );
    }

    #[tokio::test]
    async fn run_academia_europe_does_not_query_urban_ipeds() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, json!({"results": [], "items": []}).to_string()),
        });
        let services = make_services(fetcher);

        let mut args = Map::new();
        args.insert("action".to_string(), json!("uni"));
        args.insert("query".to_string(), json!("University"));
        args.insert("region".to_string(), json!("europe"));
        args.insert("limit".to_string(), json!(5));

        let _ = run_academia(&args, &services)
            .await
            .expect("academia should succeed");
        let requested = urls.lock().expect("lock").clone();
        assert!(
            !requested.iter().any(|u| u.contains("urban.org")),
            "urban_ipeds must not be queried for region='europe': {requested:?}"
        );
    }

    #[tokio::test]
    async fn run_site_check_rejects_ssrf_and_bare_hosts_before_fetching() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, "{}".to_string()),
        });
        let services = make_services(fetcher);

        for bad in [
            "http://127.0.0.1",
            "HTTP://169.254.169.254/latest/meta-data/",
            "http://localhost/admin",
            "http://service.internal/",
            "ftp://example.com/",
            "notadomain",
            "missing.invalid",
        ] {
            let mut args = Map::new();
            args.insert("url".to_string(), json!(bad));
            let res = run_site_check(&args, &services).await;
            assert!(res.is_err(), "expected site_check error for {bad}");
        }
        assert!(
            urls.lock().expect("lock").is_empty(),
            "no HTTP/DoH/URLhaus fetch should occur for invalid/SSRF URLs"
        );
    }

    #[tokio::test]
    async fn run_site_check_does_not_report_dnssec_on_nxdomain() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |url| {
                if url.contains("cloudflare-dns.com") {
                    (
                        200,
                        json!({"Status": 3, "AD": true, "Answer": []}).to_string(),
                    )
                } else {
                    (200, "{}".to_string())
                }
            },
        });
        let services = make_services(fetcher);

        let mut args = Map::new();
        args.insert("url".to_string(), json!("https://example.com"));
        args.insert("checks".to_string(), json!(["dns"]));

        let out = run_site_check(&args, &services)
            .await
            .expect("site_check should succeed");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(
            parsed["report"]["dns"]["dnssec_enabled"].as_bool(),
            Some(false),
            "NXDOMAIN with AD=true must not falsely set dnssec_enabled=true"
        );
    }

    #[tokio::test]
    async fn run_osint_handle_matches_github_og_title_overview() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls,
            responder: |url| {
                if url.contains("github.com") {
                    (
                        200,
                        r#"<html><head><meta property="og:title" content="torvalds - Overview" /></head></html>"#
                            .to_string(),
                    )
                } else {
                    (200, "<html></html>".to_string())
                }
            },
        });
        let services = make_services(fetcher);

        let mut args = Map::new();
        args.insert("action".to_string(), json!("handle"));
        args.insert("target".to_string(), json!("torvalds"));
        args.insert("limit".to_string(), json!(2));

        let out = run_osint(&args, &services)
            .await
            .expect("osint handle should succeed");
        let parsed: Value = serde_json::from_str(&out).expect("valid json");
        let arr = parsed.as_array().expect("array result");
        let gh = arr
            .iter()
            .find(|item| item["site"].as_str() == Some("GitHub"))
            .expect("GitHub entry");
        assert_eq!(gh["status"].as_str(), Some("found"));
    }

    #[tokio::test]
    async fn domain_ext_tools_short_circuit_limit_zero_without_fetching() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, "{}".to_string()),
        });
        let services = make_services(fetcher);

        let make_args = |pairs: &[(&str, Value)]| -> Map<String, Value> {
            let mut m = Map::new();
            for (k, v) in pairs {
                m.insert((*k).to_string(), v.clone());
            }
            m
        };

        let _ = run_jobs(
            &make_args(&[("query", json!("rust")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("jobs limit=0");
        let _ = run_dataset(
            &make_args(&[("query", json!("climate")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("dataset limit=0");
        let _ = run_osint(
            &make_args(&[("action", json!("ioc")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("osint ioc limit=0");
        let _ = run_osint(
            &make_args(&[
                ("action", json!("handle")),
                ("target", json!("torvalds")),
                ("limit", json!(0)),
            ]),
            &services,
        )
        .await
        .expect("osint handle limit=0");
        let _ = run_books(
            &make_args(&[("query", json!("rust")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("books limit=0");
        let _ = run_academia(
            &make_args(&[
                ("action", json!("uni")),
                ("query", json!("MIT")),
                ("limit", json!(0)),
            ]),
            &services,
        )
        .await
        .expect("academia limit=0");
        let _ = run_communities(
            &make_args(&[("query", json!("rust")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("communities limit=0");
        let _ = run_music(
            &make_args(&[("query", json!("bach")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("music limit=0");
        let _ = run_sponsors(
            &make_args(&[("query", json!("rust")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("sponsors limit=0");
        let _ = run_investors(
            &make_args(&[("query", json!("ai")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("investors limit=0");
        let _ = run_vuln(
            &make_args(&[("query", json!("CVE-2024-3094")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("vuln limit=0");
        let _ = run_patents(
            &make_args(&[("query", json!("lidar")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("patents limit=0");
        let _ = run_legal(
            &make_args(&[("query", json!("privacy")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("legal limit=0");
        let _ = run_ui(&make_args(&[
            ("query", json!("button")),
            ("limit", json!(0)),
        ]))
        .await
        .expect("ui limit=0");
        let _ = run_apis(&make_args(&[
            ("query", json!("weather")),
            ("limit", json!(0)),
        ]))
        .await
        .expect("apis limit=0");
        let _ = run_free(&make_args(&[
            ("query", json!("hosting")),
            ("limit", json!(0)),
        ]))
        .await
        .expect("free limit=0");
        let visas_zero = run_visas(
            &make_args(&[
                ("country", json!("US")),
                ("live", json!(true)),
                ("limit", json!(0)),
            ]),
            &services,
        )
        .await
        .expect("visas limit=0");
        let visas_json: Value = serde_json::from_str(&visas_zero).expect("visas json");
        assert_eq!(visas_json["portals"], json!([]));
        let _ = run_shop(
            &make_args(&[("query", json!("laptop")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("shop limit=0");
        let _ = run_deals(
            &make_args(&[("query", json!("laptop")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("deals limit=0");
        let _ = run_prospects(
            &make_args(&[("query", json!("saas")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("prospects limit=0");
        let _ = run_safety(
            &make_args(&[("query", json!("milk")), ("limit", json!(0))]),
            &services,
        )
        .await
        .expect("safety limit=0");
        let _ = run_skill_search(
            &make_args(&[("target", json!("rust")), ("limit", json!(0))]),
            &services,
            &[],
        )
        .await
        .expect("skill_search limit=0");

        assert!(
            urls.lock().expect("lock").is_empty(),
            "limit=0 must short-circuit without dispatching HTTP fetches: {:?}",
            *urls.lock().expect("lock")
        );
    }

    #[test]
    fn site_check_detects_non_http_rfc3986_schemes() {
        assert_eq!(
            detect_non_http_rfc3986_scheme("javascript:alert(1)"),
            Some("javascript")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("data:text/html,<script>alert(1)</script>"),
            Some("data")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("file:///etc/passwd"),
            Some("file")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("vbscript:msgbox(1)"),
            Some("vbscript")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("ftp://example.com/file"),
            Some("ftp")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("mailto:user@example.com"),
            Some("mailto")
        );
        assert_eq!(
            detect_non_http_rfc3986_scheme("custom+scheme-1.0:payload"),
            Some("custom+scheme-1.0")
        );
        // Exclusions: host:port, Windows drive letters, plain hostnames.
        assert_eq!(detect_non_http_rfc3986_scheme("example.com:8080"), None);
        assert_eq!(detect_non_http_rfc3986_scheme("localhost:3000/path"), None);
        assert_eq!(
            detect_non_http_rfc3986_scheme("C:\\Windows\\System32"),
            None
        );
        assert_eq!(detect_non_http_rfc3986_scheme("C:/Users/test"), None);
        assert_eq!(detect_non_http_rfc3986_scheme("example.com"), None);
    }

    #[tokio::test]
    async fn site_check_rejects_javascript_scheme_without_prepending_https() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, "{}".to_string()),
        });
        let services = make_services(fetcher);
        let mut args = Map::new();
        args.insert("url".to_string(), json!("javascript:alert(1)"));
        let err = run_site_check(&args, &services)
            .await
            .expect_err("javascript: must be rejected");
        assert!(
            err.contains("only http:// and https:// schemes are allowed"),
            "unexpected error: {err}"
        );
        assert!(
            !err.contains("https://javascript:"),
            "must not prepend https:// to javascript:: {err}"
        );
        assert!(
            urls.lock().expect("lock").is_empty(),
            "rejected scheme must not dispatch HTTP fetch"
        );
    }

    #[tokio::test]
    async fn books_unknown_source_and_ui_unknown_theme_error() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let mut books_args = Map::new();
        books_args.insert("query".to_string(), json!("rust"));
        books_args.insert("sources".to_string(), json!(["bogus-source"]));
        let books_err = run_books(&books_args, &services)
            .await
            .expect_err("unknown book source must error");
        assert!(books_err.contains("unsupported books source"));

        let mut ui_args = Map::new();
        ui_args.insert("theme".to_string(), json!("nonexistent-theme-xyz"));
        let ui_err = run_ui(&ui_args)
            .await
            .expect_err("unknown ui theme must error");
        assert!(ui_err.contains("unknown ui theme"));
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn academia_scholarships_and_tests_limit_zero_short_circuit() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        for action in ["scholarships", "tests"] {
            let mut args = Map::new();
            args.insert("action".to_string(), json!(action));
            args.insert("limit".to_string(), json!(0));
            let out = run_academia(&args, &services)
                .await
                .unwrap_or_else(|e| panic!("academia {action} limit=0: {e}"));
            assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), json!([]));
        }
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn skill_search_pin_is_rejected_in_readonly_mcp() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let mut args = Map::new();
        args.insert("target".to_string(), json!("."));
        args.insert("pin".to_string(), json!("./should-not-be-written.pin.json"));
        let err = run_skill_search(&args, &services, &[])
            .await
            .expect_err("skill_search.pin must be disabled in read-only MCP");
        assert!(err.contains("read-only MCP"));
        assert!(!std::path::Path::new("./should-not-be-written.pin.json").exists());
    }

    #[tokio::test]
    async fn markets_watch_analytics_stubs_and_status_payload() {
        let empty = Map::new();
        let markets: Value =
            serde_json::from_str(&run_markets(&empty).await.expect("markets route")).unwrap();
        assert_eq!(markets["action"], json!("markets"));
        assert_eq!(
            markets["disclaimer"],
            json!(bs_social::markets::MARKETS_DISCLAIMER)
        );
        assert!(markets["sources"].as_array().is_some_and(|s| !s.is_empty()));
        assert!(
            markets["supported_countries_count"]
                .as_u64()
                .is_some_and(|n| n > 0)
        );
        assert_eq!(markets["offline"], json!(false));
        assert!(markets["warnings"].is_array());

        let watch: Value =
            serde_json::from_str(&run_watch(&empty).await.expect("watch stub")).unwrap();
        assert_eq!(watch["action"], json!("watch"));
        assert_eq!(watch["read_only"], json!(true));

        let analytics: Value =
            serde_json::from_str(&run_analytics(&empty).await.expect("analytics stub")).unwrap();
        assert_eq!(analytics["action"], json!("analytics"));
        assert_eq!(analytics["read_only"], json!(true));

        let status = run_status_payload();
        assert!(status.get("runtime_assets_status").is_some());
    }

    #[test]
    fn status_payload_emits_exact_seven_field_runtime_assets_status() {
        let status = run_status_payload();
        let ras = status["runtime_assets_status"]
            .as_object()
            .expect("runtime_assets_status object");
        let expected_keys = [
            "ready",
            "version",
            "bytes",
            "cache_dir",
            "compact_extract_ready",
            "static_embed_ready",
            "last_error",
        ];
        assert_eq!(
            ras.len(),
            expected_keys.len(),
            "runtime_assets_status must have exactly 7 fields matching RuntimeAssetsStatus: {ras:?}"
        );
        for key in expected_keys {
            assert!(
                ras.contains_key(key),
                "missing required RuntimeAssetsStatus field '{key}'"
            );
        }
        // W05 split verdict honesty: compact-extract is NO-GO (deterministic fallback only).
        assert_eq!(ras["compact_extract_ready"], json!(false));
        assert_eq!(ras["ready"], json!(false));
        assert!(ras["bytes"].is_u64());
        assert!(ras["version"].is_string());
        assert!(ras["cache_dir"].is_string());
        assert!(ras["static_embed_ready"].is_boolean());
        assert!(ras["last_error"].is_null() || ras["last_error"].is_string());
    }

    #[tokio::test]
    async fn watch_readonly_enforces_snapshot_cap_wraps_untrusted_and_rejects_mutations() {
        // Default status and list are read-only.
        let mut list_args = Map::new();
        list_args.insert("mode".to_string(), json!("list"));
        let listed: Value =
            serde_json::from_str(&run_watch(&list_args).await.expect("watch list")).unwrap();
        assert_eq!(listed["mode"], json!("list"));
        assert_eq!(listed["read_only"], json!(true));

        // Mutating subactions must be rejected.
        for mutating in ["add", "remove", "rm", "delete", "clear", "run"] {
            let mut bad = Map::new();
            bad.insert("mode".to_string(), json!(mutating));
            let err = run_watch(&bad)
                .await
                .expect_err("mutating watch mode must be denied");
            assert!(err.contains("read-only MCP"), "unexpected err: {err}");
        }

        // Stateless diff wraps untrusted snapshot content via delimit_untrusted.
        let mut diff_args = Map::new();
        diff_args.insert("url".to_string(), json!("https://example.com/pricing"));
        diff_args.insert(
            "previous_snapshot".to_string(),
            json!("plan: free\nprice: $0"),
        );
        diff_args.insert(
            "current_snapshot".to_string(),
            json!("plan: pro\nprice: $10"),
        );
        let diff_out: Value =
            serde_json::from_str(&run_watch(&diff_args).await.expect("watch diff")).unwrap();
        assert_eq!(diff_out["mode"], json!("diff"));
        assert_eq!(diff_out["read_only"], json!(true));
        assert_eq!(diff_out["changed"], json!(true));
        let wrapped_prev = diff_out["previous_snapshot_untrusted"]
            .as_str()
            .expect("wrapped prev");
        assert!(
            wrapped_prev
                .starts_with("<<<UNTRUSTED_EXTERNAL_DATA source=\"watch.previous_snapshot\">>>\n")
        );
        assert!(wrapped_prev.ends_with(bs_core::compact::UNTRUSTED_CLOSE_TAG));
        let wrapped_curr = diff_out["current_snapshot_untrusted"]
            .as_str()
            .expect("wrapped curr");
        assert!(
            wrapped_curr
                .starts_with("<<<UNTRUSTED_EXTERNAL_DATA source=\"watch.current_snapshot\">>>\n")
        );
        assert!(wrapped_curr.ends_with(bs_core::compact::UNTRUSTED_CLOSE_TAG));

        // Oversized previous_snapshot (> 512 KiB) must be rejected.
        let mut big_args = Map::new();
        big_args.insert(
            "previous_snapshot".to_string(),
            json!("x".repeat(MAX_WATCH_PREVIOUS_SNAPSHOT_BYTES + 1)),
        );
        let big_err = run_watch(&big_args)
            .await
            .expect_err("oversized previous_snapshot must be rejected");
        assert!(big_err.contains("512 KiB"), "unexpected err: {big_err}");

        // Non-string previous_snapshot must be rejected.
        let mut bad_type = Map::new();
        bad_type.insert("previous_snapshot".to_string(), json!(12345));
        assert!(run_watch(&bad_type).await.is_err());
    }

    #[tokio::test]
    async fn analytics_readonly_supports_query_summary_and_rejects_mutations() {
        let mut query_args = Map::new();
        query_args.insert("mode".to_string(), json!("query"));
        let q: Value =
            serde_json::from_str(&run_analytics(&query_args).await.expect("analytics query"))
                .unwrap();
        assert_eq!(q["action"], json!("analytics"));
        assert_eq!(q["mode"], json!("query"));
        assert_eq!(q["read_only"], json!(true));
        assert_eq!(q["events"], json!([]));

        let mut summary_args = Map::new();
        summary_args.insert("mode".to_string(), json!("summary"));
        let s: Value = serde_json::from_str(
            &run_analytics(&summary_args)
                .await
                .expect("analytics summary"),
        )
        .unwrap();
        assert_eq!(s["action"], json!("analytics"));
        assert_eq!(s["mode"], json!("summary"));
        assert_eq!(s["read_only"], json!(true));
        assert_eq!(s["summary"]["total_events"], json!(0));

        for mutating in ["record", "prune", "clear", "delete", "reset"] {
            let mut bad = Map::new();
            bad.insert("mode".to_string(), json!(mutating));
            let err = run_analytics(&bad)
                .await
                .expect_err("mutating analytics mode must be denied");
            assert!(err.contains("read-only MCP"), "unexpected err: {err}");
        }
    }

    #[tokio::test]
    async fn markets_rejects_invalid_category_and_keeps_disclaimer() {
        let mut bad = Map::new();
        bad.insert("category".to_string(), json!("not-a-category"));
        let err = run_markets(&bad)
            .await
            .expect_err("invalid market category must fail");
        assert!(err.contains("unknown market category"));

        let mut valid = Map::new();
        valid.insert("category".to_string(), json!("macro"));
        valid.insert("country".to_string(), json!("US"));
        valid.insert("offline".to_string(), json!(true));
        valid.insert("limit".to_string(), json!(5));
        let out: Value =
            serde_json::from_str(&run_markets(&valid).await.expect("markets")).unwrap();
        assert_eq!(out["action"], json!("markets"));
        assert_eq!(out["country"], json!("US"));
        assert_eq!(out["offline"], json!(true));
        assert_eq!(
            out["disclaimer"],
            json!(bs_social::markets::MARKETS_DISCLAIMER)
        );
        assert!(out["warnings"].as_array().is_some_and(|w| {
            w.iter()
                .any(|v| v.as_str().is_some_and(|s| s.contains("Offline/stub")))
        }));
    }

    #[tokio::test]
    async fn params_json_edge_cases_research_and_docs_reject_invalid_args() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        // Research: inverted date range and non-array sources.
        let mut inv = Map::new();
        inv.insert("query".to_string(), json!("rust"));
        inv.insert("from".to_string(), json!("2026-05-01"));
        inv.insert("to".to_string(), json!("2026-01-01"));
        let err = run_research(&inv, &services)
            .await
            .expect_err("inverted dates must fail");
        assert!(err.contains("inverted date range"));

        let mut bad_src = Map::new();
        bad_src.insert("query".to_string(), json!("rust"));
        bad_src.insert("sources".to_string(), json!("arxiv"));
        assert!(run_research(&bad_src, &services).await.is_err());

        // Docs: refresh + cache_only conflict, non-bool refresh, zero max_tokens.
        let mut conflict = Map::new();
        conflict.insert("target".to_string(), json!("tokio"));
        conflict.insert("refresh".to_string(), json!(true));
        conflict.insert("cache_only".to_string(), json!(true));
        let err = run_docs(&conflict, &services)
            .await
            .expect_err("refresh + cache_only conflict must fail");
        assert!(err.contains("cannot both be true"));

        let mut bad_bool = Map::new();
        bad_bool.insert("target".to_string(), json!("tokio"));
        bad_bool.insert("refresh".to_string(), json!("yes"));
        assert!(run_docs(&bad_bool, &services).await.is_err());

        let mut zero_tok = Map::new();
        zero_tok.insert("target".to_string(), json!("tokio"));
        zero_tok.insert("max_tokens".to_string(), json!(0));
        assert!(run_docs(&zero_tok, &services).await.is_err());

        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn fonts_scale_hygiene_and_colors_shadcn_combos_and_safety_list_sources() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let mut scale_args = Map::new();
        scale_args.insert("scale".to_string(), json!(true));
        scale_args.insert("base_px".to_string(), json!(16.0));
        scale_args.insert("ratio".to_string(), json!("major-third"));
        let scale: Value = serde_json::from_str(
            &run_fonts(&scale_args, &services)
                .await
                .expect("fonts scale"),
        )
        .unwrap();
        assert!(scale["steps"].is_array());

        let mut hyg_args = Map::new();
        hyg_args.insert("hygiene".to_string(), json!(true));
        let hyg: Value = serde_json::from_str(
            &run_fonts(&hyg_args, &services)
                .await
                .expect("fonts hygiene"),
        )
        .unwrap();
        assert!(hyg.get("score").is_some());

        let mut shadcn_args = Map::new();
        shadcn_args.insert("shadcn".to_string(), json!(true));
        shadcn_args.insert("a".to_string(), json!("#2563eb"));
        let shadcn: Value =
            serde_json::from_str(&run_colors(&shadcn_args, &[]).await.expect("colors shadcn"))
                .unwrap();
        assert!(shadcn["css"].as_str().unwrap_or("").contains(":root"));

        let mut combos_args = Map::new();
        combos_args.insert("combos".to_string(), json!(true));
        combos_args.insert("a".to_string(), json!("#2563eb"));
        let combos: Value =
            serde_json::from_str(&run_colors(&combos_args, &[]).await.expect("colors combos"))
                .unwrap();
        assert!(combos.is_array());

        let mut safety_args = Map::new();
        safety_args.insert("list_sources".to_string(), json!(true));
        safety_args.insert("country".to_string(), json!("US"));
        let sources: Value = serde_json::from_str(
            &run_safety(&safety_args, &services)
                .await
                .expect("safety list_sources"),
        )
        .unwrap();
        assert!(sources.is_array());
        assert!(!sources.as_array().unwrap().is_empty());
        assert!(urls.lock().expect("lock").is_empty());
    }

    #[tokio::test]
    async fn visas_skill_search_pkg_osint_and_watch_accept_documented_aliases() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (200, "{}".to_string()),
        });
        let services = make_services(fetcher);

        // MCP-02: visas accepts query as fallback for country (limit=0 avoids network).
        let visas_raw = run_visas(
            json!({"query": "JP", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("visas should accept query");
        let visas_val: Value = serde_json::from_str(&visas_raw).unwrap();
        assert_eq!(visas_val["country_iso2"], "JP");

        // MCP-01: skill_search accepts query (passes missing-target check and fails cleanly on local root / pin).
        let skill_err = run_skill_search(
            json!({"query": "local.zip"}).as_object().unwrap(),
            &services,
            &[],
        )
        .await
        .expect_err("skill_search should accept query and reach target handling");
        assert!(
            !skill_err.contains("target or query must be a non-empty string"),
            "unexpected error: {skill_err}"
        );

        // MCP-07: pkg accepts query as fallback for name.
        let pkg_err = run_pkg(
            json!({"query": "serde", "ecosystem": "bogus"})
                .as_object()
                .unwrap(),
            &services,
            &[],
        )
        .await
        .expect_err("pkg should accept query and validate ecosystem");
        assert!(
            !pkg_err.contains("name or query must be a non-empty string"),
            "unexpected error: {pkg_err}"
        );

        // MCP-04: osint accepts kind as alias for action (ioc with limit=0 avoids network).
        let osint_raw = run_osint(
            json!({"kind": "ioc", "limit": 0}).as_object().unwrap(),
            &services,
        )
        .await
        .expect("osint should accept kind=ioc");
        let osint_val: Value = serde_json::from_str(&osint_raw).unwrap();
        assert_eq!(osint_val["count"], 0);

        // MCP-05: watch without current_snapshot returns changed: null and a clear note.
        let watch_raw = run_watch(
            json!({"url": "https://example.com", "previous_snapshot": "old"})
                .as_object()
                .unwrap(),
        )
        .await
        .expect("watch should succeed");
        let watch_val: Value = serde_json::from_str(&watch_raw).unwrap();
        assert!(watch_val["changed"].is_null());
        assert!(
            watch_val["note"]
                .as_str()
                .unwrap_or("")
                .contains("current_snapshot")
        );
    }

    #[tokio::test]
    async fn docs_osint_query_fallback_fonts_base_px_and_watch_ssrf_validation() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls: Arc::clone(&urls),
            responder: |_| (404, String::new()),
        });
        let services = make_services(fetcher);

        // MCP-N1: docs maps query -> target when target is omitted (cache_only fails on missing cache, not missing target).
        let docs_err = run_docs(
            json!({"query": "tokio", "ecosystem": "bogus"})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect_err("docs should map query -> target and reach ecosystem validation");
        assert!(
            docs_err.contains("ecosystem"),
            "unexpected docs error: {docs_err}"
        );

        // MCP-N1: osint maps query -> target when target is omitted.
        let osint_err = run_osint(
            json!({"action": "bogus", "query": "example.com"})
                .as_object()
                .unwrap(),
            &services,
        )
        .await
        .expect_err("osint should map query -> target and reach action validation");
        assert!(
            !osint_err.contains("must be a non-empty string"),
            "unexpected osint error: {osint_err}"
        );

        // MCP-N4: fonts rejects invalid base_px types/values.
        for bad in [json!("16"), json!(0), json!(-4.0)] {
            let err = run_fonts(
                json!({"scale": true, "base_px": bad}).as_object().unwrap(),
                &services,
            )
            .await
            .expect_err("invalid base_px must fail");
            assert!(err.contains("INVALID_ARGS"), "got: {err}");
        }

        // MCP-N6: watch rejects SSRF/non-public URLs.
        let watch_err = run_watch(
            json!({"url": "http://127.0.0.1:8080/admin"})
                .as_object()
                .unwrap(),
        )
        .await
        .expect_err("watch must reject loopback URL");
        assert!(watch_err.contains("SSRF_BLOCKED"), "got: {watch_err}");
    }

    #[tokio::test]
    async fn colors_grade_psychology_and_wcag_fix_route_offline() {
        let grade = run_colors(
            json!({
                "action": "grade",
                "swatches": [
                    {"name": "bg", "hex": "#ffffff", "role": "background"},
                    {"name": "fg", "hex": "#111827", "role": "text"},
                    {"name": "accent", "hex": "#2563eb", "role": "accent"}
                ]
            })
            .as_object()
            .unwrap(),
            &[],
        )
        .await
        .expect("colors grade");
        let grade_json: Value = serde_json::from_str(&grade).expect("valid JSON");
        assert!(grade_json.get("score").is_some());
        assert!(grade_json.get("grade").is_some());

        let psych = run_colors(
            json!({
                "action": "psychology",
                "a": "#ffffff,#111827,#2563eb",
                "industry": "fintech"
            })
            .as_object()
            .unwrap(),
            &[],
        )
        .await
        .expect("colors psychology");
        let psych_json: Value = serde_json::from_str(&psych).expect("valid JSON");
        assert_eq!(psych_json["is_heuristic"], json!(true));

        let fix = run_colors(
            json!({
                "action": "wcag_fix",
                "a": "#9ca3af",
                "b": "#ffffff",
                "target_ratio": 4.5
            })
            .as_object()
            .unwrap(),
            &[],
        )
        .await
        .expect("colors wcag_fix");
        let fix_json: Value = serde_json::from_str(&fix).expect("valid JSON");
        assert!(fix_json.get("css_diff").is_some());
    }

    #[tokio::test]
    async fn fonts_grade_and_psychology_route_offline() {
        let urls = Arc::new(Mutex::new(Vec::new()));
        let fetcher = Arc::new(RecordingFetcher {
            urls,
            responder: |_| (500, String::new()),
        });
        let services = make_services(fetcher);

        let grade = run_fonts(
            json!({
                "action": "grade",
                "heading_family": "Plus Jakarta Sans",
                "body_family": "Source Serif 4",
                "heading_px": 36.0,
                "body_px": 16.0,
                "line_height": 1.6,
                "measure": 64
            })
            .as_object()
            .unwrap(),
            &services,
        )
        .await
        .expect("fonts grade");
        let grade_json: Value = serde_json::from_str(&grade).expect("valid JSON");
        assert!(grade_json.get("score").is_some());
        assert!(grade_json.get("grade").is_some());

        let psych = run_fonts(
            json!({
                "action": "psychology",
                "heading_family": "Instrument Serif",
                "body_family": "Geist Sans"
            })
            .as_object()
            .unwrap(),
            &services,
        )
        .await
        .expect("fonts psychology");
        let psych_json: Value = serde_json::from_str(&psych).expect("valid JSON");
        assert_eq!(psych_json["is_heuristic"], json!(true));
    }

    #[tokio::test]
    async fn watch_mode_price_alias_and_selectors_work() {
        let out = run_watch(
            json!({
                "mode": "price",
                "url": "https://example.com/product",
                "css": ".price",
                "json_path": "offers.price",
                "preset": "pricing",
                "previous_snapshot": "$19",
                "current_snapshot": "$24"
            })
            .as_object()
            .unwrap(),
        )
        .await
        .expect("watch mode:price");
        let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
        assert_eq!(parsed["mode"], "price");
        assert_eq!(parsed["css"], ".price");
        assert_eq!(parsed["json_path"], "offers.price");
        assert_eq!(parsed["preset"], "pricing");
        assert_eq!(parsed["changed"], true);
    }
}
