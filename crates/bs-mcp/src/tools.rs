#![forbid(unsafe_code)]
//! MCP tool definitions, argument validation, and search result formatting.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Once};

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeSolver, ExtractFormat, Extractor, Fetcher, SearchProvider, SearchResult,
};
use serde_json::{Map, Value, json};
use url::Url;

use crate::cache::{PageCache, PageCacheKey};
pub(crate) use crate::coerce::normalize_tool_name;
use crate::discover::{discover_tool_definitions, run_call_tool, run_search_tools};
use crate::domain_exec::{
    run_audit, run_design, run_doomscroll, run_git, run_intent, run_local, run_maps, run_media,
    run_news, run_papers, run_reddit, run_social, run_startups, run_youtube,
};
use crate::domain_ext_exec::{
    ext_domain_tool_definitions, run_academia, run_analytics, run_apis, run_books, run_colors,
    run_communities, run_dataset, run_deals, run_docs, run_fonts, run_free, run_investors,
    run_jobs, run_legal, run_markets, run_music, run_osint, run_patents, run_pkg, run_prospects,
    run_research, run_safety, run_shop, run_site_check, run_skill_search, run_sponsors,
    run_status_payload, run_ui, run_visas, run_vuln, run_watch,
};
use crate::tools_exec::{
    run_batch_tool, run_extract, run_fetch, run_fetch_batch, run_map, run_search, run_search_batch,
};

/// Default search result count (`8`).
pub const DEFAULT_LIMIT: usize = 8;

/// Maximum search result count (`20`).
pub const MAX_LIMIT: usize = 20;

/// Maximum snippet character length before appending `"…"` (`500`).
pub const MAX_SNIPPET: usize = 500;

/// Maximum URLs accepted by `fetch_batch` in `--mode full`.
pub const MAX_BATCH_URLS: usize = 8;

/// Maximum queries accepted by `search_batch` in `--mode full`.
pub const MAX_BATCH_QUERIES: usize = 5;

/// Maximum URLs returned by `map` in `--mode full`.
pub const MAX_MAP_URLS: usize = 100;

/// Maximum timeout in milliseconds for `map` in `--mode full`.
pub const MAX_MAP_TIMEOUT_MS: usize = 30_000;

/// Canonical list of all **53** read-only `bs_run` actions matching `schema/bs_run_v050.json`
/// (`markets` = #53).
pub const BS_RUN_ACTIONS: &[&str] = &[
    "search",
    "search_batch",
    "fetch",
    "fetch_batch",
    "extract",
    "map",
    "research",
    "batch",
    "git",
    "docs",
    "pkg",
    "dataset",
    "apis",
    "free",
    "ui",
    "fonts",
    "colors",
    "design",
    "audit",
    "news",
    "reddit",
    "youtube",
    "social",
    "doomscroll",
    "intent",
    "communities",
    "media",
    "music",
    "papers",
    "patents",
    "books",
    "academia",
    "jobs",
    "startups",
    "investors",
    "sponsors",
    "maps",
    "visas",
    "shop",
    "deals",
    "watch",
    "prospects",
    "safety",
    "legal",
    "markets",
    "osint",
    "vuln",
    "site_check",
    "skill_search",
    "local",
    "analytics",
    "status",
    "help",
];

/// Canonical list of **52** leaf actions allowed inside `bs_run` `batch` steps
/// (excludes recursive `batch`).
pub const BS_RUN_BATCH_ACTIONS: &[&str] = &[
    "search",
    "search_batch",
    "fetch",
    "fetch_batch",
    "extract",
    "map",
    "research",
    "git",
    "docs",
    "pkg",
    "dataset",
    "apis",
    "free",
    "ui",
    "fonts",
    "colors",
    "design",
    "audit",
    "news",
    "reddit",
    "youtube",
    "social",
    "doomscroll",
    "intent",
    "communities",
    "media",
    "music",
    "papers",
    "patents",
    "books",
    "academia",
    "jobs",
    "startups",
    "investors",
    "sponsors",
    "maps",
    "visas",
    "shop",
    "deals",
    "watch",
    "prospects",
    "safety",
    "legal",
    "markets",
    "osint",
    "vuln",
    "site_check",
    "skill_search",
    "local",
    "analytics",
    "status",
    "help",
];

/// Returns `true` when `action` (after alias normalization) is one of the 53 canonical
/// `bs_run` actions.
#[must_use]
pub fn is_bs_run_action(action: &str) -> bool {
    let norm = normalize_tool_name(action);
    BS_RUN_ACTIONS.contains(&norm.as_str())
}

/// Emits a one-time deprecation warning on `stderr` when legacy `--mode` / `--tools`
/// flags or multi-tool MCP endpoints are used.
pub fn warn_legacy_mode_once(flag: &str) {
    static WARNED: Once = Once::new();
    WARNED.call_once(|| {
        eprintln!(
            "bs-mcp: deprecation warning: legacy {flag} is deprecated since 0.5.0; \
             MCP now exposes the single unified `bs_run` tool (use BS_POLICY_PROFILE / \
             BS_ALLOW_ACTIONS / BS_DENY_ACTIONS for action filtering)."
        );
    });
}

/// Returns the strict-safe flat `bs_run` MCP tool definition matching
/// `schema/bs_run_v050.json` with all 53 canonical read-only actions enabled.
#[must_use]
#[optimize(size)]
pub fn bs_run_tool_definition_all() -> Value {
    let all: Vec<String> = BS_RUN_ACTIONS.iter().map(|s| (*s).to_string()).collect();
    bs_run_tool_definition(&all)
}

/// Returns the strict-safe flat `bs_run` MCP tool definition matching
/// `schema/bs_run_v050.json`, restricting `action.enum` and `batch.items.action.enum`
/// to `allowed_actions` (preserving canonical order, excluding recursive `batch` from
/// `batch.items.action.enum`).
#[must_use]
#[optimize(size)]
pub fn bs_run_tool_definition(allowed_actions: &[String]) -> Value {
    let allow_set: HashSet<String> = allowed_actions
        .iter()
        .map(|s| normalize_tool_name(s))
        .collect();
    let action_enum: Vec<Value> = BS_RUN_ACTIONS
        .iter()
        .copied()
        .filter(|a| allow_set.contains(*a))
        .map(|a| Value::String(a.to_string()))
        .collect();
    let batch_enum: Vec<Value> = BS_RUN_BATCH_ACTIONS
        .iter()
        .copied()
        .filter(|a| allow_set.contains(*a))
        .map(|a| Value::String(a.to_string()))
        .collect();
    let action_count = action_enum.len();
    let batch_count = batch_enum.len();
    json!({
        "name": "bs_run",
        "description": "Zero-key read-only Rust search, stealth fetch, research, docs, packages, news, social, media, OSINT, jobs, startups, shop, stateless watch/diff, safety, legal, global markets, analytics query & optional local intel. Use action='help' with query='<action>' for flags/examples.",
        "annotations": {
            "readOnlyHint": true,
            "destructiveHint": false,
            "idempotentHint": true,
            "openWorldHint": true
        },
        "inputSchema": {
            "type": "object",
            "additionalProperties": false,
            "required": [
                "action",
                "query",
                "url",
                "urls",
                "limit",
                "format",
                "text_only",
                "budget_tokens",
                "max_chars",
                "wrap_untrusted",
                "params_json",
                "batch"
            ],
            "properties": {
                "action": {
                    "type": "string",
                    "description": format!("One of {action_count} canonical read-only actions (markets = #53). Use 'help' with query='<action>' for compact action schema and examples."),
                    "enum": action_enum
                },
                "query": {
                    "type": ["string", "null"],
                    "description": "Primary search query, identifier, or target action name when action='help'."
                },
                "url": {
                    "type": ["string", "null"],
                    "description": "Single public HTTP(S) target URL."
                },
                "urls": {
                    "type": ["array", "null"],
                    "items": { "type": "string" },
                    "description": "List of public HTTP(S) URLs. Max 8 URLs (enforced server-side)."
                },
                "limit": {
                    "type": ["integer", "null"],
                    "description": "Maximum results. Action-specific cap (search: 1..=20; domain actions: 1..=50; 0 short-circuits empty with zero network calls; negative values return INVALID_ARGS)."
                },
                "format": {
                    "type": ["string", "null"],
                    "description": "Optional output format hint (e.g. 'json', 'markdown', 'sarif', 'text')."
                },
                "text_only": {
                    "type": ["boolean", "null"],
                    "description": "Return compact plain text/markdown without extra metadata when true."
                },
                "budget_tokens": {
                    "type": ["integer", "null"],
                    "description": "Approximate response token budget. Clamped 64..=32000 (enforced server-side)."
                },
                "max_chars": {
                    "type": ["integer", "null"],
                    "description": "Maximum response character length. Clamped 256..=120000 (enforced server-side)."
                },
                "wrap_untrusted": {
                    "type": ["boolean", "null"],
                    "description": "Wrap externally fetched content in untrusted-data boundary delimiters when true."
                },
                "params_json": {
                    "type": ["string", "null"],
                    "description": "Optional JSON object string of action-specific parameters (run action='help' for keys; for batch: {compact, max_concurrency}; watch diff previous_snapshot <= 512 KiB)."
                },
                "batch": {
                    "type": ["array", "null"],
                    "description": "DAG steps for action='batch'. Max 32 steps (enforced server-side; max_concurrency clamped 1..=16; total timeout 120000 ms; outputs_by_id <= 1 MiB).",
                    "items": {
                        "type": "object",
                        "additionalProperties": false,
                        "required": [
                            "id",
                            "action",
                            "query",
                            "url",
                            "urls",
                            "limit",
                            "format",
                            "text_only",
                            "budget_tokens",
                            "max_chars",
                            "wrap_untrusted",
                            "params_json",
                            "depends_on",
                            "select"
                        ],
                        "properties": {
                            "id": {
                                "type": ["string", "null"],
                                "description": "Unique step identifier referenced by depends_on and $prev.<id>."
                            },
                            "action": {
                                "type": "string",
                                "description": format!("Leaf read-only action ({batch_count} actions; recursive 'batch' is disallowed)."),
                                "enum": batch_enum
                            },
                            "query": { "type": ["string", "null"] },
                            "url": { "type": ["string", "null"] },
                            "urls": {
                                "type": ["array", "null"],
                                "items": { "type": "string" },
                                "description": "Max 8 URLs (enforced server-side)."
                            },
                            "limit": {
                                "type": ["integer", "null"],
                                "description": "Action-specific cap (search: 1..=20; domain actions: 1..=50; enforced server-side)."
                            },
                            "format": { "type": ["string", "null"] },
                            "text_only": { "type": ["boolean", "null"] },
                            "budget_tokens": {
                                "type": ["integer", "null"],
                                "description": "Clamped 64..=32000 (enforced server-side)."
                            },
                            "max_chars": {
                                "type": ["integer", "null"],
                                "description": "Clamped 256..=120000 (enforced server-side)."
                            },
                            "wrap_untrusted": { "type": ["boolean", "null"] },
                            "params_json": { "type": ["string", "null"] },
                            "depends_on": {
                                "type": ["array", "null"],
                                "items": { "type": "string" },
                                "description": "Step IDs that must complete before this step runs."
                            },
                            "select": {
                                "type": ["array", "null"],
                                "items": { "type": "string" },
                                "description": "Optional field projection paths retained from step output."
                            }
                        }
                    }
                }
            }
        }
    })
}

struct ActionSpec {
    summary: &'static str,
    required: &'static [&'static str],
    optional: &'static [&'static str],
    conflicts: &'static str,
    example1: &'static str,
    example2: &'static str,
}

#[optimize(size)]
fn lookup_action_spec(action: &str) -> Option<ActionSpec> {
    let spec = match action {
        "search" => ActionSpec {
            summary: "Zero-key web meta-search returning titles, URLs, and snippets.",
            required: &["query"],
            optional: &["limit", "scope", "engines", "dedup_seen", "wrap_untrusted"],
            conflicts: "limit clamped 0..=20; limit=0 returns empty without network calls.",
            example1: r#"{"action":"search","query":"rust async runtime","limit":5}"#,
            example2: r#"{"action":"search","query":"serde","params_json":"{\"scope\":\"docs.rs\",\"dedup_seen\":true}"}"#,
        },
        "search_batch" => ActionSpec {
            summary: "Run up to 5 web searches sequentially with deduplicated results.",
            required: &["queries"],
            optional: &["limit"],
            conflicts: "Max 5 queries; limit < 0 rejected.",
            example1: r#"{"action":"search_batch","params_json":"{\"queries\":[\"rust\",\"zig\"],\"limit\":5}"}"#,
            example2: r#"{"action":"search_batch","query":"rust async","params_json":"{\"queries\":[\"tokio\",\"smol\"]}"}"#,
        },
        "fetch" => ActionSpec {
            summary: "Stealth HTTP fetch converted to Markdown/text/HTML with chunk pagination.",
            required: &["url"],
            optional: &[
                "offset",
                "format",
                "css_selector",
                "raw",
                "outline",
                "no_links",
                "max_chars",
                "snapshot_hash",
            ],
            conflicts: "url must be public http/https (SSRF blocked); stale snapshot_hash returns SNAPSHOT_STALE.",
            example1: r#"{"action":"fetch","url":"https://example.com"}"#,
            example2: r#"{"action":"fetch","url":"https://example.com","format":"markdown","params_json":"{\"offset\":40000,\"outline\":true}"}"#,
        },
        "fetch_batch" => ActionSpec {
            summary: "Concurrently fetch up to 8 public URLs as Markdown.",
            required: &["urls"],
            optional: &["max_chars"],
            conflicts: "Max 8 URLs; SSRF guard enforced on every URL.",
            example1: r#"{"action":"fetch_batch","urls":["https://example.com","https://www.rust-lang.org"]}"#,
            example2: r#"{"action":"fetch_batch","urls":["https://docs.rs/serde"],"max_chars":8000}"#,
        },
        "extract" => ActionSpec {
            summary: "Fetch a page and extract by format, preset, CSS selector, or regex.",
            required: &["url"],
            optional: &[
                "format",
                "preset",
                "css_selector",
                "regex",
                "main_content_only",
                "raw",
                "outline",
                "no_links",
                "max_chars",
            ],
            conflicts: "url must be public http/https; format in markdown|text|html; preset in article|tables|links|json_ld|og|pricing|forms|headings.",
            example1: r#"{"action":"extract","url":"https://example.com","params_json":"{\"preset\":\"tables\"}"}"#,
            example2: r#"{"action":"extract","url":"https://example.com","format":"text","params_json":"{\"regex\":\"v[0-9]+\"}"}"#,
        },
        "map" => ActionSpec {
            summary: "Discover site URLs from llms.txt, robots.txt, sitemaps, and 1-hop links.",
            required: &["url"],
            optional: &["max_urls", "include_links", "timeout_ms"],
            conflicts: "max_urls clamped 1..=100; timeout_ms max 30000.",
            example1: r#"{"action":"map","url":"https://docs.rs/tokio"}"#,
            example2: r#"{"action":"map","url":"https://example.com","params_json":"{\"max_urls\":25,\"include_links\":false}"}"#,
        },
        "research" => ActionSpec {
            summary: "Deep multi-source research dossier with RRF/BM25 synthesis and citations.",
            required: &["query"],
            optional: &[
                "depth", "window", "from", "to", "ago", "span", "sources", "limit",
            ],
            conflicts: "from/to must be YYYY-MM-DD with from <= to.",
            example1: r#"{"action":"research","query":"webassembly component model","limit":10}"#,
            example2: r#"{"action":"research","query":"rust async","params_json":"{\"from\":\"2025-01-01\",\"to\":\"2025-12-31\",\"depth\":2}"}"#,
        },
        "batch" => ActionSpec {
            summary: "Execute a heterogeneous DAG of up to 32 leaf steps with $prev.<id> chaining.",
            required: &["batch"],
            optional: &["params_json"],
            conflicts: "Max 32 steps; recursive action='batch' forbidden; max_concurrency 1..=16; 120000ms timeout.",
            example1: r#"{"action":"batch","batch":[{"id":"s1","action":"search","query":"rust","url":null,"urls":null,"limit":3,"format":null,"text_only":null,"budget_tokens":null,"max_chars":null,"wrap_untrusted":null,"params_json":null,"depends_on":null,"select":null}]}"#,
            example2: r#"{"action":"batch","params_json":"{\"compact\":true,\"max_concurrency\":4}","batch":[]}"#,
        },
        "git" => ActionSpec {
            summary: "Ingest repos, build rebuild prompts, inspect file history, generate Mermaid diagrams/wikis, or search registries. reverse and history_file are options under action='ingest' (not standalone action values).",
            required: &[],
            optional: &[
                "action",
                "target",
                "url",
                "subpath",
                "query",
                "category",
                "ecosystem",
                "branch",
                "compress",
                "anatomy",
                "reverse",
                "history_file",
                "limit",
            ],
            conflicts: "action in ingest|diagram|wiki|search|awesome (reverse and history_file are boolean/string options under action='ingest', not standalone actions); provide target/url for ingest|diagram|wiki or query for search|awesome.",
            example1: r#"{"action":"git","params_json":"{\"action\":\"search\",\"query\":\"serde\",\"ecosystem\":\"crates\"}"}"#,
            example2: r#"{"action":"git","params_json":"{\"action\":\"ingest\",\"target\":\"owner/repo\",\"subpath\":\"src\",\"reverse\":true}"}"#,
        },
        "docs" => ActionSpec {
            summary: "Look up library docs (docs.rs, MDN, RFC, llms.txt) with local caching.",
            required: &["target"],
            optional: &[
                "ecosystem",
                "version",
                "refresh",
                "cache_only",
                "max_tokens",
            ],
            conflicts: "refresh and cache_only cannot both be true; max_tokens must be positive.",
            example1: r#"{"action":"docs","params_json":"{\"target\":\"tokio\",\"ecosystem\":\"docsrs\"}"}"#,
            example2: r#"{"action":"docs","params_json":"{\"target\":\"fetch\",\"ecosystem\":\"mdn\",\"cache_only\":true}"}"#,
        },
        "pkg" => ActionSpec {
            summary: "Inspect package registries, OSV advisories, licenses, SBOM, or manifests.",
            required: &["name"],
            optional: &["ecosystem", "manifest", "advisories", "limit"],
            conflicts: "Provide name or manifest; ecosystem in crates|npm|pypi|go|maven|nuget|rubygems|packagist|hex|pub|cocoapods|homebrew.",
            example1: r#"{"action":"pkg","params_json":"{\"name\":\"serde\",\"ecosystem\":\"crates\"}"}"#,
            example2: r#"{"action":"pkg","params_json":"{\"name\":\"axios\",\"ecosystem\":\"npm\",\"advisories\":true}"}"#,
        },
        "dataset" => ActionSpec {
            summary: "Search open datasets across Hugging Face, Zenodo, OpenML, World Bank, OWID.",
            required: &["query"],
            optional: &["source", "limit"],
            conflicts: "source in huggingface|zenodo|openml|worldbank|owid|datagov.",
            example1: r#"{"action":"dataset","query":"climate","limit":5}"#,
            example2: r#"{"action":"dataset","query":"vision","params_json":"{\"source\":\"zenodo\",\"limit\":5}"}"#,
        },
        "apis" => ActionSpec {
            summary: "Search public no-key REST API catalogs.",
            required: &[],
            optional: &["query", "category", "no_auth", "https", "limit"],
            conflicts: "Offline catalog lookup; limit clamped 1..=100.",
            example1: r#"{"action":"apis","query":"weather","limit":5}"#,
            example2: r#"{"action":"apis","params_json":"{\"category\":\"finance\",\"no_auth\":true}"}"#,
        },
        "free" => ActionSpec {
            summary: "Search free tiers, developer credits, hosting, and student perks.",
            required: &[],
            optional: &["query", "category", "limit"],
            conflicts: "Offline catalog lookup; limit clamped 1..=100.",
            example1: r#"{"action":"free","query":"hosting","limit":5}"#,
            example2: r#"{"action":"free","params_json":"{\"category\":\"students\"}"}"#,
        },
        "ui" => ActionSpec {
            summary: "Search UI component libraries, themes, and framework kits.",
            required: &[],
            optional: &["query", "framework", "cro", "limit"],
            conflicts: "Offline catalog lookup.",
            example1: r#"{"action":"ui","query":"table","params_json":"{\"framework\":\"react\"}"}"#,
            example2: r#"{"action":"ui","params_json":"{\"cro\":true,\"limit\":5}"}"#,
        },
        "fonts" => ActionSpec {
            summary: "Search Google/Fontshare typography, grade systems, and inspect font psychology.",
            required: &[],
            optional: &[
                "action",
                "query",
                "category",
                "style",
                "limit",
                "scale",
                "base_px",
                "heading_px",
                "heading_family",
                "body_family",
                "mono_family",
                "ratio",
                "hygiene",
                "line_height",
                "measure",
                "families",
                "tabular_nums",
            ],
            conflicts: "Offline catalog lookup. action in grade|psychology; 'style' aliases 'category'.",
            example1: r#"{"action":"fonts","query":"serif","limit":5}"#,
            example2: r#"{"action":"fonts","params_json":"{\"action\":\"psychology\",\"heading_family\":\"Inter\",\"body_family\":\"Source Serif 4\"}"}"#,
        },
        "colors" => ActionSpec {
            summary: "Convert, diff, mix, check WCAG contrast, grade palettes, fix contrast, and inspect color psychology.",
            required: &["action"],
            optional: &["a", "b", "ratio", "swatches", "industry", "target_ratio"],
            conflicts: "action in convert|contrast|diff|harmony|mix|lightness|palette|grade|psychology|wcag_fix; ratio in 0.0..=1.0.",
            example1: r##"{"action":"colors","params_json":"{\"action\":\"contrast\",\"a\":\"#111827\",\"b\":\"#ffffff\"}"}"##,
            example2: r##"{"action":"colors","params_json":"{\"action\":\"grade\",\"a\":\"#111827\",\"b\":\"#ffffff\"}"}"##,
        },
        "design" => ActionSpec {
            summary: "Extract DESIGN.md tokens, palette, typography, motion DNA, or grade design quality.",
            required: &["url"],
            optional: &["cdp_url", "export", "grade", "action"],
            conflicts: "url must be public http/https.",
            example1: r#"{"action":"design","url":"https://example.com"}"#,
            example2: r#"{"action":"design","url":"https://example.com","params_json":"{\"grade\":true}"}"#,
        },
        "audit" => ActionSpec {
            summary: "Run SEO/GEO/AEO or CRO/psychology audit (alias: seo).",
            required: &["url"],
            optional: &["cro", "format", "max_graph_pages"],
            conflicts: "max_graph_pages clamped 0..=50; format json|sarif.",
            example1: r#"{"action":"audit","url":"https://example.com","format":"json"}"#,
            example2: r#"{"action":"audit","url":"https://example.com","format":"sarif","params_json":"{\"cro\":true}"}"#,
        },
        "news" => ActionSpec {
            summary: "Search HN, Lobsters, Product Hunt, Dev.to, Google News RSS, Forex Factory.",
            required: &[],
            optional: &[
                "query", "sources", "topic", "currency", "impact", "window", "days", "since",
                "until", "limit",
            ],
            conflicts: "sources must be an array or CSV string; since/until in YYYY-MM-DD.",
            example1: r#"{"action":"news","query":"rust","params_json":"{\"window\":\"7d\"}","limit":8}"#,
            example2: r#"{"action":"news","query":"ai","params_json":"{\"sources\":[\"hn\",\"lobsters\"],\"days\":3}"}"#,
        },
        "reddit" => ActionSpec {
            summary: "Search Reddit posts, threads, comments, and user activity.",
            required: &[],
            optional: &["query", "url", "subreddit", "text_only", "limit"],
            conflicts: "Provide query or url.",
            example1: r#"{"action":"reddit","query":"rust async","limit":5}"#,
            example2: r#"{"action":"reddit","url":"https://www.reddit.com/r/rust/comments/abc/title/"}"#,
        },
        "youtube" => ActionSpec {
            summary: "Search YouTube videos, channel RSS feeds, or extract transcripts.",
            required: &[],
            optional: &["query", "video", "channel_id", "quote", "limit"],
            conflicts: "Provide query, video, or channel_id.",
            example1: r#"{"action":"youtube","query":"rust lifetimes","limit":5}"#,
            example2: r#"{"action":"youtube","params_json":"{\"video\":\"dQw4w9WgXcQ\",\"quote\":\"never\"}"}"#,
        },
        "social" => ActionSpec {
            summary: "Search public social profiles/posts (aliases: x, twitter, linkedin, insta, tiktok, fb).",
            required: &["query"],
            optional: &["platform", "text_only", "limit"],
            conflicts: "platform in x|linkedin|insta|tiktok|facebook.",
            example1: r#"{"action":"social","query":"rustlang","params_json":"{\"platform\":\"x\",\"limit\":5}"}"#,
            example2: r#"{"action":"social","query":"tokio rs","params_json":"{\"platform\":\"x\",\"limit\":5}"}"#,
        },
        "doomscroll" => ActionSpec {
            summary: "Concurrent multi-platform trend radar across Reddit, News, YouTube, GitHub, X.",
            required: &["topic"],
            optional: &["text_only", "limit"],
            conflicts: "limit clamped 1..=100.",
            example1: r#"{"action":"doomscroll","params_json":"{\"topic\":\"local llms\",\"limit\":10}"}"#,
            example2: r#"{"action":"doomscroll","params_json":"{\"topic\":\"rust\",\"text_only\":true}"}"#,
        },
        "intent" => ActionSpec {
            summary: "Discover user pain points and alternatives for a product or topic.",
            required: &["topic"],
            optional: &["text_only", "limit"],
            conflicts: "limit clamped 1..=50.",
            example1: r#"{"action":"intent","params_json":"{\"topic\":\"linear alternative\",\"limit\":8}"}"#,
            example2: r#"{"action":"intent","params_json":"{\"topic\":\"postgres\",\"text_only\":true}"}"#,
        },
        "communities" => ActionSpec {
            summary: "Search public forums, Lemmy, Matrix, Discord/community directories.",
            required: &["query"],
            optional: &["platform", "limit"],
            conflicts: "Public read-only directories only.",
            example1: r#"{"action":"communities","query":"rust","limit":5}"#,
            example2: r#"{"action":"communities","query":"gamedev","params_json":"{\"platform\":\"lemmy\"}"}"#,
        },
        "media" => ActionSpec {
            summary: "Search open/CC media (Openverse, Wikimedia, Archive, Iconify, NASA, Met, Poly Haven).",
            required: &["query"],
            optional: &["kind", "sources", "text_only", "limit"],
            conflicts: "kind in all|image|audio|video|icon|gif|3d.",
            example1: r#"{"action":"media","query":"nebula","params_json":"{\"kind\":\"image\",\"limit\":5}"}"#,
            example2: r#"{"action":"media","query":"search","params_json":"{\"kind\":\"icon\",\"sources\":[\"iconify\"]}"}"#,
        },
        "music" => ActionSpec {
            summary: "Search MusicBrainz, lyrics/LRC, radio, cover art, and CC0 SFX.",
            required: &["query"],
            optional: &["kind", "limit"],
            conflicts: "Read-only public metadata/audio discovery.",
            example1: r#"{"action":"music","query":"ambient rain","limit":5}"#,
            example2: r#"{"action":"music","query":"beethoven","params_json":"{\"kind\":\"artist\"}"}"#,
        },
        "papers" => ActionSpec {
            summary: "Search academic papers across arXiv, OpenAlex, Semantic Scholar, Europe PMC, PubMed, bioRxiv, medRxiv, and ClinicalTrials.gov.",
            required: &["query"],
            optional: &["sources", "limit"],
            conflicts: "limit clamped 1..=50; sources in arxiv|openalex|semanticscholar|europepmc|pubmed|biorxiv|medrxiv|clinicaltrials.",
            example1: r#"{"action":"papers","query":"flash attention","limit":5}"#,
            example2: r#"{"action":"papers","query":"mrna vaccine","params_json":"{\"sources\":[\"pubmed\",\"biorxiv\"]}"}"#,
        },
        "patents" => ActionSpec {
            summary: "Search patent filings, assignees, and inventors.",
            required: &["query"],
            optional: &["limit"],
            conflicts: "limit clamped 1..=50.",
            example1: r#"{"action":"patents","query":"solid state battery","limit":5}"#,
            example2: r#"{"action":"patents","query":"zero knowledge proof","text_only":true}"#,
        },
        "books" => ActionSpec {
            summary: "Search Open Library, Archive, OpenStax, Gutendex, and DOAB books.",
            required: &["query"],
            optional: &["sources", "limit"],
            conflicts: "sources must be array or CSV string.",
            example1: r#"{"action":"books","query":"distributed systems","limit":5}"#,
            example2: r#"{"action":"books","query":"linear algebra","params_json":"{\"sources\":[\"openstax\"]}"}"#,
        },
        "academia" => ActionSpec {
            summary: "Search universities, scholarships, exams, and exchange programs.",
            required: &["query"],
            optional: &[
                "action",
                "country",
                "region",
                "level",
                "kind",
                "compare",
                "live_dates",
                "limit",
            ],
            conflicts: "Filter by country/region/level as needed.",
            example1: r#"{"action":"academia","query":"erasmus","params_json":"{\"region\":\"europe\"}"}"#,
            example2: r#"{"action":"academia","query":"ETH Zurich","limit":5}"#,
        },
        "jobs" => ActionSpec {
            summary: "Search job boards and ATS listings with optional country filter.",
            required: &["query"],
            optional: &["company", "country", "remote", "limit"],
            conflicts: "country must be ISO-3166 alpha-2 (e.g. US, IN, GB, UK, DE).",
            example1: r#"{"action":"jobs","query":"rust engineer","params_json":"{\"country\":\"US\",\"remote\":true}"}"#,
            example2: r#"{"action":"jobs","query":"systems","params_json":"{\"company\":\"cloudflare\",\"limit\":10}"}"#,
        },
        "startups" => ActionSpec {
            summary: "Search startup launches, open funding/grants, funded precedents, and launch directories.",
            required: &["query"],
            optional: &[
                "mode",
                "batch",
                "country",
                "type",
                "open_only",
                "equity_free",
                "limit",
            ],
            conflicts: "mode in launches|funding|funded|launch; limit clamped 1..=50; 0 returns empty.",
            example1: r#"{"action":"startups","query":"developer tools","limit":10}"#,
            example2: r#"{"action":"startups","query":"ai agents","params_json":"{\"mode\":\"funding\",\"open_only\":true,\"equity_free\":true}"}"#,
        },
        "investors" => ActionSpec {
            summary: "Search public investor, VC, EDGAR Form D, and funding records.",
            required: &["query"],
            optional: &["limit"],
            conflicts: "Public filings only.",
            example1: r#"{"action":"investors","query":"seed developer tools","limit":5}"#,
            example2: r#"{"action":"investors","query":"climate tech vc","text_only":true}"#,
        },
        "sponsors" => ActionSpec {
            summary: "Search Open Collective, GitHub Sponsors, and ProPublica 990 funders.",
            required: &["query"],
            optional: &["limit"],
            conflicts: "Public sponsorship records only.",
            example1: r#"{"action":"sponsors","query":"open source rust","limit":5}"#,
            example2: r#"{"action":"sponsors","query":"developer conference","text_only":true}"#,
        },
        "maps" => ActionSpec {
            summary: "Search places and POIs via OpenStreetMap Nominatim/Overpass.",
            required: &[],
            optional: &["query", "preset", "city", "lat", "lon", "limit"],
            conflicts: "Provide query, city+preset, or lat+lon.",
            example1: r#"{"action":"maps","query":"coffee in Zurich","limit":5}"#,
            example2: r#"{"action":"maps","params_json":"{\"preset\":\"events-venues\",\"city\":\"Austin\"}"}"#,
        },
        "visas" => ActionSpec {
            summary: "Look up official government travel, work, student, and nomad visa rules.",
            required: &[],
            optional: &["country", "query", "limit"],
            conflicts: "Provide country (or query). Read-only official source aggregation.",
            example1: r#"{"action":"visas","params_json":"{\"country\":\"japan\"}"}"#,
            example2: r#"{"action":"visas","query":"germany","limit":5}"#,
        },
        "shop" => ActionSpec {
            summary: "Compare products, barcodes/GTIN, prices, flights/trains, and FX.",
            required: &["query"],
            optional: &["limit"],
            conflicts: "limit clamped 1..=50; 0 returns empty.",
            example1: r#"{"action":"shop","query":"mechanical keyboard","limit":5}"#,
            example2: r#"{"action":"shop","query":"mechanical keyboard","text_only":true}"#,
        },
        "deals" => ActionSpec {
            summary: "Search public deals, coupons, discounts, and student offers.",
            required: &["query"],
            optional: &["limit"],
            conflicts: "limit clamped 1..=50; 0 returns empty.",
            example1: r#"{"action":"deals","query":"steam indie sale","limit":5}"#,
            example2: r#"{"action":"deals","query":"cloud credits","text_only":true}"#,
        },
        "watch" => ActionSpec {
            summary: "Stateless page/price snapshot & diff (requires previous_snapshot and current_snapshot; <= 512 KiB each).",
            required: &["url"],
            optional: &[
                "mode",
                "css",
                "css_selector",
                "json_path",
                "preset",
                "params_json",
                "format",
            ],
            conflicts: "Excluded under BS_POLICY_PROFILE=read-only; mode in list|status|diff|price; snapshots <= 512 KiB.",
            example1: r#"{"action":"watch","url":"https://example.com/pricing","params_json":"{\"mode\":\"price\",\"css\":\".price\"}"}"#,
            example2: r#"{"action":"watch","url":"https://example.com/pricing","params_json":"{\"previous_snapshot\":\"old text\",\"current_snapshot\":\"new text\"}"}"#,
        },
        "prospects" => ActionSpec {
            summary: "Ethical public B2B/B2C prospect discovery (HN, ATS, GLEIF, EDGAR).",
            required: &["query"],
            optional: &["limit"],
            conflicts: "Public non-PII corporate/registry sources only.",
            example1: r#"{"action":"prospects","query":"fintech hiring rust","limit":5}"#,
            example2: r#"{"action":"prospects","query":"series a devtools","text_only":true}"#,
        },
        "safety" => ActionSpec {
            summary: "Query FDA (incl. openFDA event/label/drugsfda/510k/ndc), CPSC, NHTSA, CFPB recalls and food/product safety notices.",
            required: &["query"],
            optional: &["category", "kind", "endpoint", "limit"],
            conflicts: "limit clamped 1..=50; 0 returns empty. 'kind' aliases 'category'; endpoint in event|label|drugsfda|510k|ndc.",
            example1: r#"{"action":"safety","query":"ibuprofen","params_json":"{\"endpoint\":\"label\"}"}"#,
            example2: r#"{"action":"safety","query":"3017620422003","params_json":"{\"category\":\"food-score\"}"}"#,
        },
        "legal" => ActionSpec {
            summary: "Search public legislation, Federal Register, eCFR, EUR-Lex, and case law.",
            required: &[],
            optional: &["query", "country", "kind", "list_sources", "limit"],
            conflicts: "query required unless list_sources=true; limit clamped 1..=50; 0 returns empty.",
            example1: r#"{"action":"legal","query":"ai transparency regulation","limit":5}"#,
            example2: r#"{"action":"legal","params_json":"{\"list_sources\":true,\"country\":\"US\"}"}"#,
        },
        "markets" => ActionSpec {
            summary: "Query public global markets, macro indicators, and FX/equity snapshots (#53).",
            required: &[],
            optional: &["query", "country", "category", "format", "limit"],
            conflicts: "Read-only public market data.",
            example1: r#"{"action":"markets","params_json":"{\"country\":\"US\"}","limit":5}"#,
            example2: r#"{"action":"markets","query":"CPI","params_json":"{\"country\":\"US\"}","format":"json"}"#,
        },
        "osint" => ActionSpec {
            summary: "Public identity/domain lookup: handle, rdap, subdomains, tech, ioc, contact, reachability (alias: hunter).",
            required: &["target"],
            optional: &["kind", "query", "first", "last"],
            conflicts: "kind (or action) in handle|rdap|subdomains|tech|pivot|ioc|check_url|check_ip|check_hash|contact|reachability.",
            example1: r#"{"action":"osint","params_json":"{\"kind\":\"rdap\",\"target\":\"example.com\"}"}"#,
            example2: r#"{"action":"osint","params_json":"{\"kind\":\"contact\",\"target\":\"example.com\"}"}"#,
        },
        "vuln" => ActionSpec {
            summary: "Search CVEs, NVD, CISA KEV, EPSS, OSV, and GHSA advisories (aliases: cve, sec).",
            required: &["query"],
            optional: &["limit"],
            conflicts: "Read-only defensive advisory lookup.",
            example1: r#"{"action":"vuln","query":"CVE-2024-3094"}"#,
            example2: r#"{"action":"vuln","query":"openssl","limit":5}"#,
        },
        "site_check" => ActionSpec {
            summary: "Inspect HTTP security headers, HSTS/CSP, TLS, DoH DNS, SPF/DMARC, URLhaus.",
            required: &["url"],
            optional: &["format"],
            conflicts: "Public domains only; SSRF guard enforced.",
            example1: r#"{"action":"site_check","url":"https://example.com"}"#,
            example2: r#"{"action":"site_check","url":"https://example.com","params_json":"{\"format\":\"json\"}"}"#,
        },
        "skill_search" => ActionSpec {
            summary: "Search and audit agent skills & MCP servers (aliases: mcp_search, skill).",
            required: &[],
            optional: &["query", "target", "limit"],
            conflicts: "Provide query or target. Read-only catalog & prompt-injection/pinning check.",
            example1: r#"{"action":"skill_search","query":"postgres mcp","limit":5}"#,
            example2: r#"{"action":"skill_search","query":"code review","limit":5}"#,
        },
        "local" => ActionSpec {
            summary: "Read-only search over configured allow_local_roots (alias: files).",
            required: &[],
            optional: &[
                "query",
                "mode",
                "sessions",
                "roots",
                "props",
                "all_drives",
                "scan",
                "limit",
            ],
            conflicts: "Excluded under BS_POLICY_PROFILE=read-only; returns LOCAL_ROOT_DENIED if roots empty.",
            example1: r#"{"action":"local","query":"timeout","params_json":"{\"mode\":\"bm25\",\"limit\":10}"}"#,
            example2: r#"{"action":"local","params_json":"{\"all_drives\":true}"}"#,
        },
        "analytics" => ActionSpec {
            summary: "Read-only query over local/configured Beast Search usage analytics.",
            required: &[],
            optional: &["query", "format", "limit"],
            conflicts: "Excluded under BS_POLICY_PROFILE=read-only.",
            example1: r#"{"action":"analytics","query":"top_actions","limit":10}"#,
            example2: r#"{"action":"analytics","format":"json"}"#,
        },
        "status" => ActionSpec {
            summary: "Return compact server version, policy summary, and cache stats (offline).",
            required: &[],
            optional: &["format"],
            conflicts: "Zero network calls.",
            example1: r#"{"action":"status"}"#,
            example2: r#"{"action":"status","format":"json"}"#,
        },
        "help" => ActionSpec {
            summary: "Return a compact (<350 token) help card for any single bs_run action.",
            required: &[],
            optional: &["query"],
            conflicts: "Zero network calls; omit query for grouped 53-action index.",
            example1: r#"{"action":"help","query":"fetch"}"#,
            example2: r#"{"action":"help","query":"osint"}"#,
        },
        _ => return None,
    };
    Some(spec)
}

/// Returns a compact JSON Schema echo (`~40-100` tokens) for a single `bs_run` action
/// (used in `ErrorEnvelope.error.expected_schema` and `bs://schema/{action}`).
#[must_use]
#[optimize(size)]
pub fn compact_action_schema(action: &str) -> Option<Value> {
    let norm = normalize_tool_name(action);
    let spec = lookup_action_spec(&norm)?;
    let mut props = Map::new();
    for &key in spec.required.iter().chain(spec.optional.iter()) {
        let ty = match key {
            "limit" | "offset" | "depth" | "max_urls" | "timeout_ms" | "max_tokens"
            | "max_chars" | "budget_tokens" | "max_graph_pages" | "measure" | "families" => {
                "integer"
            }
            "ratio" | "lat" | "lon" | "base_px" | "line_height" => "number",
            "text_only" | "wrap_untrusted" | "dedup_seen" | "refresh" | "cache_only" | "remote"
            | "raw" | "outline" | "no_links" | "main_content_only" | "include_links"
            | "compress" | "anatomy" | "reverse" | "advisories" | "no_auth" | "https" | "cro"
            | "sessions" | "all_drives" | "scale" | "hygiene" | "tabular_nums" => "boolean",
            "urls" | "queries" | "sources" | "roots" | "batch" => "array",
            _ => "string",
        };
        props.insert(key.to_string(), json!({ "type": ty }));
    }
    Some(json!({
        "action": norm,
        "type": "object",
        "required": spec.required,
        "properties": props,
        "conflicts": spec.conflicts
    }))
}

/// Formats a compact `<350`-token help card for `action` (or a grouped 53-action index
/// when `action` is empty or `"help"`).
#[optimize(size)]
pub fn action_help_card(action: &str) -> std::result::Result<String, String> {
    let trimmed = action.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("help") {
        return Ok(
            "bs_run (53 read-only actions):\n\
             core: search, search_batch, fetch, fetch_batch, extract, map, research, batch\n\
             dev: git, docs, pkg, dataset, apis, free, audit, skill_search\n\
             design: ui, fonts, colors, design\n\
             social/media: news, reddit, youtube, social, doomscroll, intent, communities, media, music\n\
             research: papers, patents, books, academia, jobs, startups, investors, sponsors, maps, visas\n\
             commerce/trust: shop, deals, watch, prospects, safety, legal, markets\n\
             sec/sys: osint, vuln, site_check, local, analytics, status, help\n\
             Call {\"action\":\"help\",\"query\":\"<name>\"} for params, 2 examples & conflicts."
                .to_string(),
        );
    }
    let norm = normalize_tool_name(trimmed);
    let Some(spec) = lookup_action_spec(&norm) else {
        let matches = bs_core::error_envelope::did_you_mean(&norm, BS_RUN_ACTIONS, 3, 3);
        let hint = if matches.is_empty() {
            "Call {\"action\":\"help\"} to list all 53 actions.".to_string()
        } else {
            format!("Did you mean: {}?", matches.join(", "))
        };
        return Err(format!("UNKNOWN_ACTION: '{trimmed}'. {hint}"));
    };
    let req = if spec.required.is_empty() {
        "none".to_string()
    } else {
        spec.required.join(", ")
    };
    let opt = if spec.optional.is_empty() {
        "none".to_string()
    } else {
        spec.optional.join(", ")
    };
    Ok(format!(
        "action: {norm}\n\
         {summary}\n\
         required: {req}\n\
         optional: {opt}\n\
         conflicts: {conflicts}\n\
         examples:\n\
         1. {ex1}\n\
         2. {ex2}",
        summary = spec.summary,
        conflicts = spec.conflicts,
        ex1 = spec.example1,
        ex2 = spec.example2,
    ))
}
/// Legacy MCP tool exposure profile (deprecated in v0.5.0 in favor of unified `bs_run`).
#[deprecated(
    since = "0.5.0",
    note = "Use the unified bs_run tool with action policy filtering instead of legacy MCP modes."
)]
#[allow(deprecated)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum McpMode {
    /// Default ultra-minimal 2-tool mode (`search` and `fetch` only, `<= 1,100` chars).
    #[default]
    Lean,
    /// Progressive-discovery meta-router exposing `search_tools` and `call_tool` over all 53 canonical `bs_run` actions.
    Discover,
    /// Full scraper mode adding `extract`, `fetch_batch`, `map`, `search_batch`, and `batch`.
    Full,
    /// Custom mode filtering exposed tools to an explicit allowlist (`--tools` / config).
    Custom,
}

/// Optional external WebSocket CDP bridge hook for rare visual CAPTCHA fallback.
#[async_trait]
pub trait CdpBridge: Send + Sync {
    /// Returns the configured `ws://` or `wss://` endpoint URL.
    fn endpoint(&self) -> &str;

    /// Fetches rendered HTML from an external Chromium instance over CDP.
    async fn fetch_html(&self, url: &str) -> Result<String>;
}

/// Validates a `--cdp-url` WebSocket URL (`ws://` or `wss://` with non-empty host).
pub fn validate_cdp_url(raw: &str) -> Result<Url> {
    let redacted = bs_core::ssrf::redact_url(raw.trim());
    let parsed = Url::parse(raw.trim())
        .map_err(|e| BeastError::Config(format!("invalid --cdp-url '{redacted}': {e}")))?;
    if !matches!(parsed.scheme(), "ws" | "wss") || parsed.host_str().is_none() {
        return Err(BeastError::Config(format!(
            "--cdp-url must be a ws:// or wss:// URL with a host: {redacted}"
        )));
    }
    Ok(parsed)
}

/// Dependency-injected service container powering [`crate::McpServer`].
#[derive(Clone)]
pub struct McpServices {
    /// SSRF-safe HTTP fetcher.
    pub fetcher: Arc<dyn Fetcher>,
    /// Meta-search provider.
    pub search: Arc<dyn SearchProvider>,
    /// HTML-to-Markdown / text / selector extractor.
    pub extractor: Arc<dyn Extractor>,
    /// Optional offline JS challenge solver reference.
    pub challenge_solver: Option<Arc<dyn ChallengeSolver>>,
    /// Optional external WebSocket CDP bridge hook.
    pub cdp_bridge: Option<Arc<dyn CdpBridge>>,
}

/// Parses a comma-separated `--tools` string into normalized tool names.
#[must_use]
pub fn parse_tools_list(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in raw.split(',') {
        let norm = normalize_tool_name(part);
        if !norm.is_empty() && seen.insert(norm.clone()) {
            out.push(norm);
        }
    }
    out
}

fn resolved_custom_allowlist(enabled_tools: &[String]) -> HashSet<String> {
    let set: HashSet<String> = enabled_tools
        .iter()
        .map(|s| normalize_tool_name(s))
        .filter(|s| !s.is_empty())
        .collect();
    if set.is_empty() {
        ["search".to_string(), "fetch".to_string()]
            .into_iter()
            .collect()
    } else {
        set
    }
}

/// Returns the JSON tool schemas for `tools/list`.
///
/// In [`McpMode::Lean`] with `extended_params = false`, only `search` and `fetch`
/// are emitted and the serialized array stays well under `1,100` characters.
///
/// # Examples
///
/// ```
/// use bs_mcp::tools::{McpMode, tool_definitions};
///
/// let tools = tool_definitions(McpMode::Lean, false);
/// assert_eq!(tools.len(), 2);
/// let json = serde_json::to_string(&tools).unwrap();
/// assert!(json.len() <= 1_100, "lean schema length was {}", json.len());
/// ```
#[deprecated(
    since = "0.5.0",
    note = "Use bs_run_tool_definition / bs_run_tool_definition_all instead."
)]
#[allow(deprecated)]
#[must_use]
pub fn tool_definitions(mode: McpMode, extended_params: bool) -> Vec<Value> {
    tool_definitions_filtered(mode, extended_params, &[])
}

/// Returns the JSON tool schemas for `tools/list` with optional [`McpMode::Custom`] allowlist filtering.
#[deprecated(since = "0.5.0", note = "Use bs_run_tool_definition instead.")]
#[allow(deprecated)]
#[must_use]
pub fn tool_definitions_filtered(
    mode: McpMode,
    extended_params: bool,
    enabled_tools: &[String],
) -> Vec<Value> {
    tool_definitions_for_config(mode, extended_params, enabled_tools, &[])
}

/// Returns the JSON tool schemas for `tools/list` with [`McpMode::Custom`] filtering and `local` root gating.
#[deprecated(since = "0.5.0", note = "Use bs_run_tool_definition instead.")]
#[allow(deprecated)]
#[must_use]
pub fn tool_definitions_for_config(
    mode: McpMode,
    extended_params: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
) -> Vec<Value> {
    if mode == McpMode::Discover {
        return discover_tool_definitions();
    }
    let include_full_params = matches!(mode, McpMode::Full | McpMode::Custom);
    let mut fetch_props = json!({
        "url": {"type": "string", "description": "http or https URL"},
        "offset": {"type": "number", "description": "Character offset to start from (default 0)"}
    });
    if (extended_params || include_full_params)
        && let Some(obj) = fetch_props.as_object_mut()
    {
        obj.insert(
            "format".to_string(),
            json!({"type": "string", "description": "Output format: markdown, text, or html"}),
        );
        obj.insert(
            "css_selector".to_string(),
            json!({"type": "string", "description": "Optional CSS selector filter"}),
        );
    }
    if include_full_params && let Some(obj) = fetch_props.as_object_mut() {
        obj.insert(
            "raw".to_string(),
            json!({"type": "boolean", "description": "Disable Markdown negotiation and content pruning (default false)"}),
        );
        obj.insert(
            "outline".to_string(),
            json!({"type": "boolean", "description": "Prepend H1-H3 heading outline with character offsets (default false)"}),
        );
        obj.insert(
            "no_links".to_string(),
            json!({"type": "boolean", "description": "Strip hyperlink targets, keeping anchor text (default false)"}),
        );
        obj.insert(
            "max_chars".to_string(),
            json!({"type": "number", "description": "Max characters for fence-safe Markdown truncation"}),
        );
    }

    let mut tools = vec![
        json!({
            "name": "search",
            "description": "Search the web. Returns the title, URL and snippet of each result. Use fetch to read a page.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum number of results (default 8, at most 20)"},
                    "scope": {"type": "string", "description": "Optional domain/scope"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "fetch",
            "description": "Fetch a web page as Markdown. Reads pages that other fetch tools often can't, such as Reddit and sites behind bot checks. Long pages are split into chunks; to continue, pass the offset given at the end of the previous chunk.",
            "inputSchema": {
                "type": "object",
                "properties": fetch_props,
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
    ];

    if include_full_params {
        tools.push(json!({
            "name": "extract",
            "description": "Fetch a web page and extract content by format, CSS selector, or regex.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "http or https URL"},
                    "format": {"type": "string", "description": "markdown, text, or html (default markdown)"},
                    "css_selector": {"type": "string", "description": "CSS selector to filter elements"},
                    "regex": {"type": "string", "description": "Regex to match element text"},
                    "main_content_only": {"type": "boolean", "description": "Focus on main/article content (default true)"},
                    "raw": {"type": "boolean", "description": "Disable Markdown negotiation and content pruning (default false)"},
                    "outline": {"type": "boolean", "description": "Prepend H1-H3 heading outline with character offsets (default false)"},
                    "no_links": {"type": "boolean", "description": "Strip hyperlink targets, keeping anchor text (default false)"},
                    "max_chars": {"type": "number", "description": "Max characters for fence-safe Markdown truncation"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "fetch_batch",
            "description": "Concurrently fetch up to 8 URLs as Markdown under bounded memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "urls": {"type": "array", "items": {"type": "string"}, "description": "List of http/https URLs (max 8)"},
                    "max_chars": {"type": "number", "description": "Max characters per page (default 8000)"}
                },
                "required": ["urls"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "map",
            "description": "Discover site URLs from llms.txt, robots.txt, sitemaps, and 1-hop seed links.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Seed http or https URL"},
                    "max_urls": {"type": "number", "description": "Maximum URLs to return (default 100, max 100)"},
                    "include_links": {"type": "boolean", "description": "Include 1-hop links from seed page (default true)"},
                    "timeout_ms": {"type": "number", "description": "Total timeout in ms (default 15000, max 30000)"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "search_batch",
            "description": "Run up to 5 web searches sequentially and return per-query deduplicated results.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "queries": {"type": "array", "items": {"type": "string"}, "description": "List of search queries (max 5)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results per query (default 8, at most 20)"}
                },
                "required": ["queries"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }));
        tools.push(json!({
            "name": "batch",
            "description": "Execute a heterogeneous DAG of up to 32 steps concurrently with $prev.<id> output chaining, per-host rate-limiting, and partial-failure resilience.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "steps": {
                        "type": "array",
                        "description": "Ordered DAG steps with id, tool, args, and optional depends_on",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": {"type": "string"},
                                "tool": {"type": "string"},
                                "args": {"type": "object"},
                                "depends_on": {"type": "array", "items": {"type": "string"}},
                                "select": {"type": "array", "items": {"type": "string"}, "description": "Optional dot-path JSON fields to retain"}
                            },
                            "required": ["tool"]
                        }
                    },
                    "compact": {"type": "boolean", "description": "Emit condensed per-step output (default false)"},
                    "max_concurrency": {"type": "number", "description": "Max concurrent steps (1..=16, default 8)"}
                },
                "required": ["steps"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }));
        tools.extend(domain_tool_definitions(allow_local_roots));
        tools.extend(ext_domain_tool_definitions());
    }

    if mode == McpMode::Custom {
        let allow = resolved_custom_allowlist(enabled_tools);
        tools.retain(|t| {
            t.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| allow.contains(&normalize_tool_name(n)))
        });
    }

    sort_tools_alphabetically(&mut tools);
    tools
}

/// Deterministically sorts tool definitions alphabetically by `name` to keep
/// LLM prompt-cache prefixes stable across calls and modes.
pub(crate) fn sort_tools_alphabetically(tools: &mut [Value]) {
    tools.sort_by(|a, b| {
        let an = a.get("name").and_then(Value::as_str).unwrap_or("");
        let bn = b.get("name").and_then(Value::as_str).unwrap_or("");
        an.cmp(bn)
    });
}

/// Formats a [`SearchResult`] into compact plain text (`MAX_SNIPPET = 500`, `…`).
#[must_use]
pub fn format_search_result(result: &SearchResult, limit: usize) -> String {
    let mut blocks = Vec::new();

    for ans in &result.answers {
        let text = clean_snippet(ans);
        if !text.is_empty() {
            blocks.push(text);
        }
    }

    for box_item in &result.infoboxes {
        let content = clean_snippet(&box_item.content);
        if !content.is_empty() {
            let title = clean_snippet(&box_item.title);
            if title.is_empty() {
                blocks.push(content);
            } else {
                blocks.push(format!("{title}: {content}"));
            }
        }
    }

    let valid_hits = result.hits.iter().filter(|h| !h.url.is_empty()).take(limit);
    for (idx, hit) in valid_hits.enumerate() {
        let rank = idx + 1;
        let title = clean_snippet(&hit.title);
        let snippet = clean_snippet(&hit.snippet);
        let heading = if title.is_empty() {
            hit.url.as_str()
        } else {
            title.as_str()
        };
        let mut entry = format!("{rank}. {heading}\n   {}", hit.url);
        if !snippet.is_empty() {
            entry.push_str("\n   ");
            entry.push_str(&snippet);
        }
        blocks.push(entry);
    }

    if !blocks.is_empty() {
        return blocks.join("\n\n");
    }

    if !result.unresponsive_engines.is_empty() {
        let failed: Vec<String> = result
            .unresponsive_engines
            .iter()
            .map(|(engine, reason)| format!("{engine}: {reason}"))
            .collect();
        return format!(
            "No results found. Engines that failed: {}",
            failed.join("; ")
        );
    }

    "No results found".to_string()
}

fn clean_snippet(raw: &str) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let prefix: String = chars.by_ref().take(MAX_SNIPPET).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Executes an MCP tool call and returns text output or a human-readable error message.
#[deprecated(since = "0.5.0", note = "Use McpServer bs_run dispatch instead.")]
#[allow(deprecated)]
pub async fn execute_tool(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
) -> std::result::Result<String, String> {
    execute_tool_with_filter(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        &[],
    )
    .await
}

/// Executes an MCP tool call, enforcing [`McpMode::Custom`] `enabled_tools` filtering.
#[deprecated(since = "0.5.0", note = "Use McpServer bs_run dispatch instead.")]
#[allow(deprecated, clippy::too_many_arguments)]
pub async fn execute_tool_with_filter(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
) -> std::result::Result<String, String> {
    execute_tool_with_config(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        enabled_tools,
        &[],
    )
    .await
}

/// Executes an MCP tool call, enforcing [`McpMode::Custom`] filtering and `allow_local_roots` gating.
#[deprecated(since = "0.5.0", note = "Use McpServer bs_run dispatch instead.")]
#[allow(deprecated, clippy::too_many_arguments)]
pub async fn execute_tool_with_config(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
) -> std::result::Result<String, String> {
    execute_tool_with_options(
        name,
        args,
        services,
        cache,
        mode,
        extended_params,
        no_fallbacks,
        enabled_tools,
        allow_local_roots,
        false,
    )
    .await
}

/// Executes an MCP tool call with full configuration including `compact_schemas` for `Discover` mode.
#[deprecated(since = "0.5.0", note = "Use McpServer bs_run dispatch instead.")]
#[allow(deprecated, clippy::too_many_arguments)]
pub async fn execute_tool_with_options(
    name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    enabled_tools: &[String],
    allow_local_roots: &[PathBuf],
    compact_schemas: bool,
) -> std::result::Result<String, String> {
    let norm = normalize_tool_name(name);
    if mode == McpMode::Discover {
        return match norm.as_str() {
            "search_tools" => run_search_tools(args, allow_local_roots, compact_schemas),
            "call_tool" => {
                run_call_tool(
                    args,
                    services,
                    cache,
                    no_fallbacks,
                    allow_local_roots,
                    compact_schemas,
                )
                .await
            }
            _ => Err(format!(
                "Unknown tool: {name} (use bs_run(action=\"help\") or search_tools/call_tool in legacy discover mode)"
            )),
        };
    }
    if mode == McpMode::Custom {
        let allow = resolved_custom_allowlist(enabled_tools);
        if !allow.contains(&norm) {
            return Err(format!("Unknown tool: {name}"));
        }
    }

    let allow_extended_tools = matches!(mode, McpMode::Full | McpMode::Custom);
    let exec_mode = if mode == McpMode::Custom {
        McpMode::Full
    } else {
        mode
    };

    match norm.as_str() {
        "batch" if allow_extended_tools => {
            let policy = crate::protocol::ActionPolicy::from_env();
            run_batch_tool(
                args,
                services,
                cache,
                no_fallbacks,
                allow_local_roots,
                &policy,
            )
            .await
        }
        _ => {
            execute_leaf_tool(
                &norm,
                args,
                services,
                cache,
                exec_mode,
                extended_params,
                no_fallbacks,
                allow_extended_tools,
                allow_local_roots,
            )
            .await
        }
    }
}

/// Canonical list of all 52 leaf tool/action names accepted by [`execute_leaf_tool`] and `batch`
/// (matches [`BS_RUN_BATCH_ACTIONS`], excluding recursive `batch`).
pub(crate) const LEAF_TOOL_NAMES: &[&str] = BS_RUN_BATCH_ACTIONS;

/// Returns `true` if `name` is a known leaf tool name in [`LEAF_TOOL_NAMES`].
pub(crate) fn is_leaf_tool(name: &str) -> bool {
    let norm = normalize_tool_name(name);
    LEAF_TOOL_NAMES.contains(&norm.as_str())
}

fn check_url_no_userinfo(raw: &str) -> std::result::Result<(), String> {
    let trimmed = raw.trim();
    if let Ok(parsed) = Url::parse(trimmed)
        && matches!(parsed.scheme(), "http" | "https")
        && (!parsed.username().is_empty() || parsed.password().is_some())
    {
        return Err(format!(
            "SSRF_BLOCKED: URL with embedded credentials (userinfo) is not allowed: {}",
            bs_core::ssrf::redact_url(trimmed)
        ));
    }
    Ok(())
}

pub(crate) fn validate_no_userinfo_urls(
    args: &Map<String, Value>,
) -> std::result::Result<(), String> {
    if let Some(u) = args.get("url").and_then(Value::as_str) {
        check_url_no_userinfo(u)?;
    }
    if let Some(arr) = args.get("urls").and_then(Value::as_array) {
        for item in arr {
            if let Some(u) = item.as_str() {
                check_url_no_userinfo(u)?;
            }
        }
    }
    Ok(())
}

#[deprecated(
    since = "0.5.0",
    note = "Use bs_run dispatch instead of direct leaf tool execution."
)]
#[allow(deprecated, clippy::too_many_arguments)]
pub(crate) async fn execute_leaf_tool(
    norm_name: &str,
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    exec_mode: McpMode,
    extended_params: bool,
    no_fallbacks: bool,
    allow_extended_tools: bool,
    allow_local_roots: &[PathBuf],
) -> std::result::Result<String, String> {
    if matches!(
        norm_name,
        "fetch" | "extract" | "fetch_batch" | "map" | "design" | "audit" | "site_check" | "watch"
    ) {
        validate_no_userinfo_urls(args)?;
    }
    match norm_name {
        "search" => run_search(args, services).await,
        "fetch" => {
            run_fetch(
                args,
                services,
                cache,
                exec_mode,
                extended_params,
                no_fallbacks,
            )
            .await
        }
        "extract" if allow_extended_tools => run_extract(args, services, no_fallbacks).await,
        "fetch_batch" if allow_extended_tools => {
            run_fetch_batch(args, services, no_fallbacks).await
        }
        "map" if allow_extended_tools => run_map(args, services).await,
        "search_batch" if allow_extended_tools => run_search_batch(args, services).await,
        "news" if allow_extended_tools => run_news(args, services).await,
        "reddit" if allow_extended_tools => run_reddit(args, services).await,
        "youtube" if allow_extended_tools => run_youtube(args, services).await,
        "doomscroll" if allow_extended_tools => run_doomscroll(args, services).await,
        "intent" if allow_extended_tools => run_intent(args, services).await,
        "media" if allow_extended_tools => run_media(args, services).await,
        "papers" if allow_extended_tools => run_papers(args, services).await,
        "startups" if allow_extended_tools => run_startups(args, services).await,
        "maps" if allow_extended_tools => run_maps(args, services).await,
        "social" if allow_extended_tools => run_social(args, services).await,
        "git" if allow_extended_tools => run_git(args, services, allow_local_roots).await,
        "design" if allow_extended_tools => run_design(args, services, allow_local_roots).await,
        "audit" if allow_extended_tools => run_audit(args, services).await,
        "jobs" if allow_extended_tools => run_jobs(args, services).await,
        "research" if allow_extended_tools => run_research(args, services).await,
        "docs" if allow_extended_tools => run_docs(args, services).await,
        "dataset" if allow_extended_tools => run_dataset(args, services).await,
        "pkg" if allow_extended_tools => run_pkg(args, services, allow_local_roots).await,
        "osint" | "hunter" if allow_extended_tools => run_osint(args, services).await,
        "books" if allow_extended_tools => run_books(args, services).await,
        "ui" if allow_extended_tools => run_ui(args).await,
        "fonts" if allow_extended_tools => run_fonts(args, services).await,
        "colors" if allow_extended_tools => run_colors(args, allow_local_roots).await,
        "apis" if allow_extended_tools => run_apis(args).await,
        "free" if allow_extended_tools => run_free(args).await,
        "skill_search" if allow_extended_tools => {
            run_skill_search(args, services, allow_local_roots).await
        }
        "academia" if allow_extended_tools => run_academia(args, services).await,
        "communities" if allow_extended_tools => run_communities(args, services).await,
        "music" if allow_extended_tools => run_music(args, services).await,
        "sponsors" if allow_extended_tools => run_sponsors(args, services).await,
        "investors" if allow_extended_tools => run_investors(args, services).await,
        "visas" if allow_extended_tools => run_visas(args, services).await,
        "shop" if allow_extended_tools => run_shop(args, services).await,
        "deals" if allow_extended_tools => run_deals(args, services).await,
        "prospects" if allow_extended_tools => run_prospects(args, services).await,
        "safety" if allow_extended_tools => run_safety(args, services).await,
        "vuln" if allow_extended_tools => run_vuln(args, services).await,
        "site_check" if allow_extended_tools => run_site_check(args, services).await,
        "patents" if allow_extended_tools => run_patents(args, services).await,
        "legal" if allow_extended_tools => run_legal(args, services).await,
        "help" => {
            let target = args.get("query").and_then(Value::as_str).unwrap_or("");
            action_help_card(target)
        }
        "status" => {
            let (cached_pages, cached_bytes) = cache.stats();
            let mut payload = json!({
                "tool": "bs_run",
                "version": env!("CARGO_PKG_VERSION"),
                "actions_total": BS_RUN_ACTIONS.len(),
                "batch_actions_total": BS_RUN_BATCH_ACTIONS.len(),
                "cache_entries": cached_pages,
                "cache_bytes": cached_bytes,
                "local_enabled": !allow_local_roots.is_empty(),
                "byo_sources": byo_sources_summary(),
            });
            if let (Some(obj), Some(extra)) = (
                payload.as_object_mut(),
                run_status_payload().as_object().cloned(),
            ) {
                obj.extend(extra);
            }
            Ok(payload.to_string())
        }
        "watch" if allow_extended_tools => run_watch(args).await,
        "analytics" if allow_extended_tools => run_analytics(args).await,
        "markets" if allow_extended_tools => run_markets(args).await,
        "local" if allow_extended_tools && allow_local_roots.is_empty() => Err(
            "LOCAL_ROOT_DENIED: local action is disabled because no allow_local_roots are configured"
                .to_string(),
        ),
        "local" if allow_extended_tools && !allow_local_roots.is_empty() => {
            run_local(args, allow_local_roots).await
        }
        _ => Err(format!("Unknown tool: {norm_name}")),
    }
}

fn domain_tool_definitions(allow_local_roots: &[PathBuf]) -> Vec<Value> {
    let mut defs = vec![
        json!({
            "name": "news",
            "description": "Search tech/global news (HN, Lobsters, Product Hunt, Dev.to, Hashnode, Google News RSS) and Forex Factory economic calendar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional sources (hn, lobsters, producthunt, devto, hashnode, google, forexfactory)"},
                    "topic": {"type": "string", "description": "Optional topic (e.g. technology, business, finance)"},
                    "currency": {"type": "string", "description": "Optional Forex Factory currency filter (e.g. USD, EUR)"},
                    "impact": {"type": "string", "description": "Optional Forex Factory impact filter (High, Medium, Low, Holiday)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "reddit",
            "description": "Search Reddit posts, fetch user posts/comments, or extract a thread/post and comment tree.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "search (default), thread, post, user_posts, or user_comments"},
                    "query": {"type": "string", "description": "Search query, username, or keyword (auto-resolves for thread/post)"},
                    "url": {"type": "string", "description": "Reddit thread URL or permalink to extract"},
                    "subreddit": {"type": "string", "description": "Optional subreddit filter"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "youtube",
            "description": "Search YouTube videos, watch channel RSS feeds, or extract video transcripts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Video search query"},
                    "video": {"type": "string", "description": "Video ID or URL for transcript extraction"},
                    "channel_id": {"type": "string", "description": "Channel ID for RSS feed"},
                    "quote": {"type": "string", "description": "Timestamped quote search in transcript"},
                    "media_sidecar": {"type": "boolean", "description": "Optional: use local media sidecar when available for fallback extraction (default false)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "doomscroll",
            "description": "Concurrent multi-platform trend radar across Reddit, News, YouTube, GitHub, and X.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {"type": "string", "description": "Topic to monitor"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum trend items (default 20, max 100)"}
                },
                "required": ["topic"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "intent",
            "description": "Discover user pain points and alternatives for a product or topic.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "topic": {"type": "string", "description": "Product or problem topic"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["topic"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "media",
            "description": "Search Creative Commons and open-source media (Openverse, Wikimedia, Archive, Iconify, NASA, Met, Art Institute, Poly Haven).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Media search query"},
                    "kind": {"type": "string", "description": "all (default), image, audio, video, icon, gif, or 3d"},
                    "sources": {"type": "array", "items": {"type": "string"}, "description": "Optional sources (openverse, wikimedia, archive, iconify, nasa, met, artinstitute, polyhaven)"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "papers",
            "description": "Search academic papers across arXiv, OpenAlex, Semantic Scholar, and Europe PMC.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Research query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "startups",
            "description": "Search startup launches across YC directory, Show HN, and Product Hunt.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Startup or market query"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "maps",
            "description": "Search places and points of interest via OpenStreetMap Nominatim/Overpass.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Place or address query"},
                    "preset": {"type": "string", "description": "Optional Overpass preset (events-venues, events-vendors, transit)"},
                    "city": {"type": "string", "description": "Optional city name for preset/place search"},
                    "lat": {"type": "number", "description": "Optional latitude"},
                    "lon": {"type": "number", "description": "Optional longitude"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "social",
            "description": "Search public social platforms (x, linkedin, insta, tiktok, facebook) with auth diagnostics.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "platform": {"type": "string", "description": "Platform: x, linkedin, insta, tiktok, or facebook (default x)"},
                    "query": {"type": "string", "description": "Search query, @handle, or URL"},
                    "text_only": {"type": "boolean", "description": "Trim redundant URL/mode fields to save tokens"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 8, max 50)"}
                },
                "required": ["query"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "git",
            "description": "Ingest repos, generate Mermaid diagrams or wikis, and search GitHub/crates.io/npm/PyPI/awesome.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "description": "ingest, diagram, wiki, search, or awesome (default ingest)"},
                    "target": {"type": "string", "description": "Repo slug, URL, or path (for ingest/diagram/wiki)"},
                    "query": {"type": "string", "description": "Search query (for search/awesome)"},
                    "ecosystem": {"type": "string", "description": "github, crates, npm, or pypi (for search)"},
                    "branch": {"type": "string", "description": "Optional git branch, tag, or commit SHA (defaults to repo default branch)"},
                    "compress": {"type": "boolean", "description": "Compress ingested output"},
                    "anatomy": {"type": "boolean", "description": "Optional: emit compact repository anatomy summary (languages, entrypoints, modules)"},
                    "reverse": {"type": "boolean", "description": "Optional: emit a ready-to-paste rebuild prompt for the repo (gitreverse)"},
                    "history_file": {"type": "string", "description": "Optional: repository-relative file path to inspect commit history (githistory)"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "design",
            "description": "Extract a DESIGN.md specification, color tokens, typography, and motion DNA from a URL.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Target http or https URL"},
                    "cdp_url": {"type": "string", "description": "Optional CDP HTTP endpoint for rendered styles"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "audit",
            "description": "Run a unified SEO, GEO, AEO, or CRO/psychology audit on a URL.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "Target http/https URL (or 'checklist' with cro=true)"},
                    "cro": {"type": "boolean", "description": "Run CRO & behavioral psychology audit instead of SEO/GEO/AEO"},
                    "max_graph_pages": {"type": "number", "description": "Additional internal pages for PageRank graph (default 0, max 50)"}
                },
                "required": ["url"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
    ];

    if !allow_local_roots.is_empty() {
        defs.push(json!({
            "name": "local",
            "description": "Search allowed local filesystem roots (fuzzy path, BM25 content, AI session logs, and read-only file intel).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Search query (optional when props, all_drives, or scan is set)"},
                    "mode": {"type": "string", "description": "fuzzy, bm25, or hybrid (default hybrid)"},
                    "sessions": {"type": "boolean", "description": "Search local AI session logs (default false)"},
                    "roots": {"type": "array", "items": {"type": "string"}, "description": "Subset of allowed local roots"},
                    "props": {"type": "string", "description": "Optional file path for read-only properties/SHA-256/MIME inspection"},
                    "all_drives": {"type": "boolean", "description": "List mounted drives/volumes (read-only)"},
                    "scan": {"type": "string", "description": "Optional file path for read-only threat/signature scan"},
                    "limit": {"type": "integer", "minimum": 0, "description": "Maximum results (default 25, max 200)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }));
    }

    defs
}

pub(crate) fn parse_format(raw: &str) -> std::result::Result<ExtractFormat, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "markdown" | "md" => Ok(ExtractFormat::Markdown),
        "text" | "txt" => Ok(ExtractFormat::Text),
        "html" => Ok(ExtractFormat::Html),
        other => Err(format!(
            "Unsupported format '{other}': expected markdown, text, or html"
        )),
    }
}

pub(crate) fn parse_number(value: Option<&Value>, default: usize) -> usize {
    let Some(v) = value else {
        return default;
    };
    if v.is_boolean() {
        return default;
    }
    if let Some(u) = v.as_u64() {
        return usize::try_from(u).unwrap_or(usize::MAX);
    }
    if let Some(i) = v.as_i64() {
        return if i < 0 { 0 } else { i as usize };
    }
    if let Some(f) = v.as_f64()
        && f.is_finite()
    {
        return if f < 0.0 { 0 } else { f as usize };
    }
    default
}

/// Strictly parses a `limit` argument, rejecting negative numbers, non-integer floats,
/// strings, booleans, arrays, objects, and explicit `null`.
/// When omitted (`None`), returns `default.clamp(min, max)`.
pub(crate) fn parse_limit_strict(
    value: Option<&Value>,
    default: usize,
    min: usize,
    max: usize,
) -> std::result::Result<usize, String> {
    let Some(v) = value else {
        return Ok(default.clamp(min, max));
    };
    if v.is_null() {
        return Err(
            "invalid limit: null is not allowed; expected a non-negative integer".to_string(),
        );
    }
    if v.is_boolean() {
        return Err(
            "invalid limit: boolean is not allowed; expected a non-negative integer".to_string(),
        );
    }
    if let Some(u) = v.as_u64() {
        let parsed = usize::try_from(u).unwrap_or(max);
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    if let Some(i) = v.as_i64() {
        if i < 0 {
            return Err(format!(
                "invalid limit: {i} is negative; expected an integer >= {min}"
            ));
        }
        let parsed = usize::try_from(i).unwrap_or(max);
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    if let Some(f) = v.as_f64() {
        if !f.is_finite() {
            return Err("invalid limit: expected a finite non-negative integer".to_string());
        }
        if f < 0.0 {
            return Err(format!(
                "invalid limit: {f} is negative; expected an integer >= {min}"
            ));
        }
        if f.fract() != 0.0 {
            return Err(format!(
                "invalid limit: {f} is not an integer; expected a whole number >= {min}"
            ));
        }
        let parsed = f as usize;
        if parsed < min {
            return Err(format!("invalid limit: {parsed} is below minimum {min}"));
        }
        return Ok(parsed.min(max));
    }
    Err(format!(
        "invalid limit: expected an integer >= {min}, got {v}"
    ))
}

/// RFC 4648 standard base64 encoder (with `=` padding) for HTTP Basic auth headers.
fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Returns a concise, secret-free summary of configured BYO custom sources for `status`.
pub(crate) fn byo_sources_summary() -> Value {
    use bs_core::auth::{OsKeyring, default_auth_dir, load_secret_for_id};
    use bs_core::overlay::{CustomSourceAuthMode, load_custom_sources_default};

    let loaded = load_custom_sources_default();
    let auth_dir = default_auth_dir();
    let keyring = OsKeyring::new();
    let sources: Vec<Value> = loaded
        .items
        .iter()
        .map(|spec| {
            let auth_ready = if spec.auth == CustomSourceAuthMode::None {
                true
            } else {
                let has_ref = spec
                    .auth_ref
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_some_and(|r| {
                        load_secret_for_id(&auth_dir, r, &keyring)
                            .ok()
                            .flatten()
                            .is_some()
                    });
                let has_env = spec
                    .api_key_env
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_some_and(|k| std::env::var(k).is_ok_and(|v| !v.trim().is_empty()));
                has_ref || has_env
            };
            json!({
                "id": spec.id,
                "enabled": spec.is_enabled(),
                "auth_mode": spec.auth.as_str(),
                "auth_ready": auth_ready,
            })
        })
        .collect();
    json!({
        "count": sources.len(),
        "sources": sources,
    })
}

/// Read-only BYO custom source execution helper returning `(output, cache_hit)`.
pub async fn execute_custom_source_readonly_with_meta(
    source_id: &str,
    query: &str,
    limit: usize,
    wrap_untrusted: bool,
    services: &McpServices,
    cache: &PageCache,
) -> std::result::Result<(String, bool), String> {
    use bs_core::auth::{OsKeyring, default_auth_dir, load_secret_for_id};
    use bs_core::overlay::{
        CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod,
        custom_source_cache_fingerprint, find_custom_source, load_custom_sources_default,
        render_json_body_template, url_encode_component, validate_custom_source_spec,
    };
    use bs_core::ssrf::{redact_url_with_params, validate_public_http_url};
    use bs_core::traits::{ExtractOptions, FetchRequest, HttpMethod};
    use bs_extract::selector::{JqLimits, Selector, eval_jq};

    let loaded = load_custom_sources_default();
    let Some(spec) = find_custom_source(&loaded.items, source_id) else {
        let known: Vec<&str> = loaded.items.iter().map(|s| s.id.as_str()).collect();
        let matches = bs_core::error_envelope::did_you_mean(source_id, &known, 3, 3);
        let hint = if matches.is_empty() {
            "Configure a custom source with `bs sources add <id> --url <url>`.".to_string()
        } else {
            format!("Did you mean: {}?", matches.join(", "))
        };
        return Err(format!(
            "SOURCE_NOT_FOUND: custom source '{source_id}' not found. {hint}"
        ));
    };
    if !spec.is_enabled() {
        return Err(format!(
            "SOURCE_DISABLED: custom source '{}' is disabled",
            spec.id
        ));
    }
    if let Err(errs) = validate_custom_source_spec(spec) {
        return Err(format!(
            "INVALID_SOURCE: custom source '{}': {}",
            spec.id,
            errs.join("; ")
        ));
    }

    let cap = limit.clamp(1, 100);
    let mut target_url = spec
        .resolve_target_url(query, cap)
        .ok_or_else(|| format!("INVALID_SOURCE: source '{}' has no url/query_url", spec.id))?;
    check_url_no_userinfo(&target_url)?;
    validate_public_http_url(&target_url).map_err(|e| e.to_string())?;

    let mut headers: Vec<(String, String)> = spec
        .headers
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut cred_hash: Option<String> = None;
    let mut resolved_secret: Option<bs_core::auth::SecretString> = None;

    if spec.auth != CustomSourceAuthMode::None {
        let auth_dir = default_auth_dir();
        let keyring = OsKeyring::new();
        let mut secret = None;
        if let Some(auth_ref) = spec
            .auth_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            secret = load_secret_for_id(&auth_dir, auth_ref, &keyring).map_err(|e| {
                format!(
                    "AUTH_ERROR: failed to resolve auth_ref '{auth_ref}' for '{}': {e}",
                    spec.id
                )
            })?;
        }
        if secret.is_none()
            && let Some(env_name) = spec
                .api_key_env
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            && let Ok(val) = std::env::var(env_name)
            && !val.trim().is_empty()
        {
            secret = Some(bs_core::auth::SecretString::new(val));
        }
        if let Some(sec) = secret {
            resolved_secret = Some(sec.clone());
            cred_hash = Some(bs_core::auth::account_hash(sec.as_bytes()));
            let raw = sec
                .expose_secret()
                .map_err(|_| "AUTH_ERROR: secret must be valid UTF-8".to_string())?;
            match spec.auth {
                CustomSourceAuthMode::Bearer => {
                    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
                    headers.push(("Authorization".to_string(), format!("Bearer {raw}")));
                }
                CustomSourceAuthMode::Header => {
                    if let Some(name) = spec.header_name.as_deref().map(str::trim) {
                        headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
                        headers.push((name.to_string(), raw.to_string()));
                    }
                }
                CustomSourceAuthMode::Cookie => {
                    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("cookie"));
                    headers.push(("Cookie".to_string(), raw.to_string()));
                }
                CustomSourceAuthMode::ApiKeyPath => {
                    if raw.is_empty()
                        || raw.chars().any(char::is_control)
                        || !target_url.contains("{api_key}")
                    {
                        return Err(format!(
                            "INVALID_SOURCE: source '{}' auth='api_key_path' requires a valid non-empty key and '{{api_key}}' placeholder in url/query_url",
                            spec.id
                        ));
                    }
                    let encoded = url_encode_component(raw);
                    target_url = target_url.replace("{api_key}", &encoded);
                }
                CustomSourceAuthMode::ApiKeyBody => {}
                CustomSourceAuthMode::Basic => {
                    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("authorization"));
                    let encoded = encode_base64(raw.as_bytes());
                    headers.push(("Authorization".to_string(), format!("Basic {encoded}")));
                }
                CustomSourceAuthMode::QueryParam => {
                    if let Some(param) = spec.param_name.as_deref().map(str::trim) {
                        let sep = if target_url.contains('?') { '&' } else { '?' };
                        target_url.push(sep);
                        target_url.push_str(&url_encode_component(param));
                        target_url.push('=');
                        target_url.push_str(&url_encode_component(raw));
                    }
                }
                CustomSourceAuthMode::None => {}
            }
        } else {
            return Err(format!(
                "AUTH_MISSING: custom source '{}' requires auth='{}' but no credential was found (configure via `bs auth set source:{}` or env `{}`)",
                spec.id,
                spec.auth.as_str(),
                spec.id,
                spec.api_key_env.as_deref().unwrap_or("<api_key_env>")
            ));
        }
    }

    let method = match spec.method {
        CustomSourceMethod::Get => HttpMethod::Get,
        CustomSourceMethod::Post => HttpMethod::Post,
    };
    let rendered_post_body = if method == HttpMethod::Post {
        let tpl = spec
            .body_template
            .as_deref()
            .unwrap_or(r#"{"query":"{query}","limit":{limit}}"#);
        let mut rendered = render_json_body_template(tpl, query, cap);
        if spec.auth == CustomSourceAuthMode::ApiKeyBody
            && let Some(ref sec) = resolved_secret
            && let Ok(raw_sec) = sec.expose_secret()
            && let Ok(mut json_val) = serde_json::from_str::<serde_json::Value>(&rendered)
            && let Some(obj) = json_val.as_object_mut()
        {
            let key_field = spec
                .param_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("api_key");
            obj.insert(
                key_field.to_string(),
                serde_json::Value::String(raw_sec.to_string()),
            );
            if let Ok(serialized) = serde_json::to_string(&json_val) {
                rendered = serialized;
            }
        }
        Some(rendered)
    } else {
        None
    };

    let auth_fp = custom_source_cache_fingerprint(spec, cred_hash.as_deref());
    let filter_opt = spec.jq.as_deref().or(spec.css_selector.as_deref());
    let cache_key = PageCacheKey::for_custom_source_request(
        &target_url,
        &auth_fp,
        ExtractFormat::Text,
        filter_opt,
        query,
        cap,
        rendered_post_body.as_deref(),
    );
    if let Some(hit) = cache.get_entry(&cache_key) {
        let out = if wrap_untrusted {
            bs_core::compact::delimit_untrusted(&hit.url, &hit.text)
        } else {
            hit.text
        };
        return Ok((out, true));
    }

    let mut req = FetchRequest::get(target_url);
    req.headers = headers;
    req.sensitive_headers = spec
        .sensitive_header_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    req.sensitive_query_params = spec
        .sensitive_param_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    req.method = method;
    if let Some(rendered) = rendered_post_body {
        req.body = Some(rendered.into_bytes());
        req.content_type = Some(
            spec.content_type
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("application/json")
                .to_string(),
        );
    }

    let resp = services
        .fetcher
        .fetch(req)
        .await
        .map_err(|e| e.to_string())?;
    let secret_params = spec.sensitive_param_names();
    let mut redacted_url = redact_url_with_params(&resp.url, &secret_params);
    if spec.auth == CustomSourceAuthMode::ApiKeyPath
        && let Some(ref sec) = resolved_secret
        && let Ok(raw_sec) = sec.expose_secret()
        && !raw_sec.is_empty()
    {
        let enc = url_encode_component(raw_sec);
        redacted_url = redacted_url
            .replace(&enc, "[REDACTED]")
            .replace(raw_sec, "[REDACTED]");
    }

    // Never cache or return HTTP 4xx/5xx bodies as successful results.
    if matches!(resp.status, 401 | 403) {
        return Err(format!(
            "AUTH_FAILED: custom source '{}' returned HTTP {} ({})",
            spec.id, resp.status, redacted_url
        ));
    }
    if resp.status == 429 {
        return Err(format!(
            "RATE_LIMITED: custom source '{}' returned HTTP 429 ({})",
            spec.id, redacted_url
        ));
    }
    if resp.status >= 500 {
        return Err(format!(
            "UPSTREAM_ERROR: custom source '{}' returned HTTP {} ({})",
            spec.id, resp.status, redacted_url
        ));
    }
    if (400..500).contains(&resp.status) {
        let code = match resp.status {
            404 => "NOT_FOUND",
            400 | 422 => "BAD_REQUEST",
            _ => "HTTP_ERROR",
        };
        return Err(format!(
            "{code}: custom source '{}' returned HTTP {} ({})",
            spec.id, resp.status, redacted_url
        ));
    }
    let body_str = String::from_utf8_lossy(&resp.body);
    let ct = resp.content_type.to_ascii_lowercase();

    let effective_fmt = if spec.format != CustomSourceFormat::Auto {
        spec.format
    } else if ct.contains("json") || body_str.trim_start().starts_with(['{', '[']) {
        CustomSourceFormat::Json
    } else if ct.contains("atom") || body_str.contains("<feed") {
        CustomSourceFormat::Atom
    } else if ct.contains("rss") || body_str.contains("<rss") {
        CustomSourceFormat::Rss
    } else if ct.contains("html") {
        CustomSourceFormat::Html
    } else {
        CustomSourceFormat::Text
    };

    let output = match effective_fmt {
        CustomSourceFormat::Json => {
            if let Some(jq) = spec.jq.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                let vals =
                    eval_jq(&body_str, jq, &JqLimits::default()).map_err(|e| e.to_string())?;
                serde_json::to_string_pretty(&vals).unwrap_or_else(|_| body_str.into_owned())
            } else {
                body_str.into_owned()
            }
        }
        CustomSourceFormat::Rss | CustomSourceFormat::Atom => {
            let items: Vec<_> = bs_social::parse_feed_xml(&body_str, &spec.id)
                .into_iter()
                .take(cap)
                .collect();
            serde_json::to_string_pretty(&items).unwrap_or_else(|_| body_str.into_owned())
        }
        CustomSourceFormat::Html => {
            if let Some(css) = spec
                .css_selector
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let sel = Selector::parse_bytes(&resp.body, &redacted_url, resp.charset.as_deref());
                let elems = sel.css(css).map_err(|e| e.to_string())?;
                elems
                    .into_iter()
                    .take(cap)
                    .map(|el| el.text())
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                let opts = ExtractOptions::markdown(&redacted_url);
                services
                    .extractor
                    .extract(&resp.body, &opts)
                    .map_err(|e| e.to_string())?
                    .text
            }
        }
        CustomSourceFormat::Text | CustomSourceFormat::Auto => body_str.into_owned(),
    };

    cache.insert_entry(
        cache_key,
        redacted_url.clone(),
        spec.id.clone(),
        output.clone(),
    );
    let out = if wrap_untrusted {
        bs_core::compact::delimit_untrusted(&redacted_url, &output)
    } else {
        output
    };
    Ok((out, false))
}

/// Read-only BYO custom source execution helper for `bs_run` integration.
///
/// Loads `source_id` from `sources/custom.toml` / `BS_SOURCES_DIR` / OS config dir, enforces
/// SSRF validation (`validate_public_http_url`), resolves credentials via `bs_core::auth` or
/// `api_key_env` (never logging or exposing raw secrets), caches responses isolated by hashed
/// auth-mode/credential fingerprint + format + filter, and wraps untrusted external output
/// with [`bs_core::compact::delimit_untrusted`] when `wrap_untrusted` is `true`.
///
/// # Errors
///
/// Returns a structured error message (including `did_you_mean` for unknown source IDs).
pub async fn execute_custom_source_readonly(
    source_id: &str,
    query: &str,
    limit: usize,
    wrap_untrusted: bool,
    services: &McpServices,
    cache: &PageCache,
) -> std::result::Result<String, String> {
    execute_custom_source_readonly_with_meta(
        source_id,
        query,
        limit,
        wrap_untrusted,
        services,
        cache,
    )
    .await
    .map(|(out, _cache_hit)| out)
}

#[cfg(test)]
mod limit_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_limit_strict_accepts_omitted_and_valid_integers() {
        assert_eq!(parse_limit_strict(None, 8, 0, 20), Ok(8));
        assert_eq!(parse_limit_strict(Some(&json!(0)), 8, 0, 20), Ok(0));
        assert_eq!(parse_limit_strict(Some(&json!(5)), 8, 0, 20), Ok(5));
        assert_eq!(parse_limit_strict(Some(&json!(100)), 8, 0, 20), Ok(20));
        assert_eq!(parse_limit_strict(Some(&json!(3.0)), 8, 0, 20), Ok(3));
    }

    #[test]
    fn parse_limit_strict_rejects_invalid_types_and_values() {
        assert!(parse_limit_strict(Some(&json!(-1)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(1.5)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!("abc")), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!("5")), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(true)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(false)), 8, 0, 20).is_err());
        assert!(parse_limit_strict(Some(&json!(null)), 8, 0, 20).is_err());
    }

    #[test]
    fn validate_no_userinfo_urls_rejects_embedded_credentials() {
        let mut args = Map::new();
        args.insert("url".to_string(), json!("http://user:pass@example.com"));
        let err = validate_no_userinfo_urls(&args).expect_err("must block http userinfo");
        assert!(err.contains("SSRF_BLOCKED"));
        assert!(!err.contains("pass"));

        args.insert("url".to_string(), json!("https://user:pass@example.com"));
        let err = validate_no_userinfo_urls(&args).expect_err("must block https userinfo");
        assert!(err.contains("SSRF_BLOCKED"));

        args.insert("url".to_string(), json!("https://example.com/path"));
        assert!(validate_no_userinfo_urls(&args).is_ok());

        let mut batch_args = Map::new();
        batch_args.insert(
            "urls".to_string(),
            json!(["https://example.com", "https://tok@example.com"]),
        );
        let err = validate_no_userinfo_urls(&batch_args).expect_err("must block urls[] userinfo");
        assert!(err.contains("SSRF_BLOCKED"));
    }

    #[test]
    fn compact_action_schema_types_and_help_specs_match_handlers() {
        let fonts = compact_action_schema("fonts").expect("fonts schema");
        let fprops = fonts["properties"].as_object().unwrap();
        assert_eq!(fprops["base_px"]["type"], "number");
        assert_eq!(fprops["line_height"]["type"], "number");
        assert_eq!(fprops["measure"]["type"], "integer");
        assert_eq!(fprops["families"]["type"], "integer");
        assert_eq!(fprops["scale"]["type"], "boolean");
        assert_eq!(fprops["hygiene"]["type"], "boolean");
        assert_eq!(fprops["tabular_nums"]["type"], "boolean");

        let git = compact_action_schema("git").expect("git schema");
        let gprops = git["properties"].as_object().unwrap();
        assert_eq!(gprops["reverse"]["type"], "boolean");
        assert!(gprops.contains_key("branch"));

        let visas = compact_action_schema("visas").expect("visas schema");
        assert!(visas["properties"]["country"].is_object());
        assert!(visas["properties"]["query"].is_object());

        let skill = compact_action_schema("skill_search").expect("skill_search schema");
        assert!(skill["properties"]["query"].is_object());
        assert!(skill["properties"]["target"].is_object());

        let git_help = action_help_card("git").expect("git help");
        assert!(git_help.contains("subpath"));
        assert!(git_help.contains("url"));
        assert!(git_help.contains("category"));
        assert!(git_help.contains("action='ingest'"));
    }

    #[test]
    #[allow(deprecated)]
    fn all_exposed_tools_have_four_explicit_boolean_annotations() {
        let mut all_tools = Vec::new();
        all_tools.push(bs_run_tool_definition_all());
        all_tools.extend(tool_definitions_for_config(
            McpMode::Full,
            true,
            &[],
            &[PathBuf::from(".")],
        ));
        all_tools.extend(discover_tool_definitions());

        assert!(!all_tools.is_empty());
        for tool in all_tools {
            let name = tool["name"].as_str().unwrap_or("<unnamed>");
            let ann = tool["annotations"]
                .as_object()
                .unwrap_or_else(|| panic!("tool '{name}' missing annotations"));
            for hint in [
                "readOnlyHint",
                "destructiveHint",
                "idempotentHint",
                "openWorldHint",
            ] {
                assert!(
                    ann.get(hint).and_then(Value::as_bool).is_some(),
                    "tool '{name}' missing explicit boolean annotation '{hint}'"
                );
            }
        }
    }
}
