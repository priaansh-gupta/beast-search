#![forbid(unsafe_code)]
//! Progressive-discovery meta-router (`--mode discover`) and tiered JSON schema
//! compaction (`--compact-schemas`) for `bs-mcp`.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::cache::PageCache;
#[allow(deprecated)]
use crate::tools::{McpMode, McpServices, execute_leaf_tool, tool_definitions_for_config};
use crate::tools_exec::run_batch_tool;

/// Maximum results returned by a single `search_tools` query.
pub const MAX_DISCOVER_LIMIT: usize = 50;

/// Default results returned by `search_tools`.
pub const DEFAULT_DISCOVER_LIMIT: usize = 10;

/// Returns the 2-tool meta-router schema exposed in [`McpMode::Discover`].
#[must_use]
#[optimize(size)]
pub fn discover_tool_definitions() -> Vec<Value> {
    let mut tools = vec![
        json!({
            "name": "call_tool",
            "description": "Invoke any Beast Search tool by name with JSON arguments.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": {"type": "string", "description": "Tool name from search_tools"},
                    "arguments": {"type": "object", "description": "Tool arguments object"}
                },
                "required": ["name"]
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true}
        }),
        json!({
            "name": "search_tools",
            "description": "Search Beast Search tools by keyword/category. Set include_schema=true for inputSchema.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Keyword or tool name (empty lists all)"},
                    "category": {"type": "string", "description": "core, social, research, dev, design, osint, local"},
                    "include_schema": {"type": "boolean", "description": "Include inputSchema (default: exact match only)"},
                    "limit": {"type": "number", "description": "Max matches (default 10, max 50)"}
                }
            },
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }),
    ];
    crate::tools::sort_tools_alphabetically(&mut tools);
    tools
}

/// Applies tiered lossless-structure compaction to a single MCP tool definition.
///
/// Preserves `name`, `inputSchema.type`, `required`, `enum`, property `type`,
/// nested `properties`, and `items` schemas while dropping `annotations` and
/// trimming verbose prose descriptions.
#[must_use]
pub fn compact_tool_schema(tool: &Value) -> Value {
    let Some(obj) = tool.as_object() else {
        return tool.clone();
    };
    let mut out = Map::new();
    if let Some(title) = obj
        .get("title")
        .or_else(|| obj.get("annotations").and_then(|a| a.get("title")))
    {
        out.insert("title".to_string(), title.clone());
    }
    if let Some(name) = obj.get("name") {
        out.insert("name".to_string(), name.clone());
    }
    if let Some(desc) = obj.get("description").and_then(Value::as_str) {
        let short = compact_tool_description(desc, 68);
        if !short.is_empty() {
            out.insert("description".to_string(), Value::String(short));
        }
    }
    if let Some(schema) = obj.get("inputSchema") {
        let hoisted = hoist_internal_refs(schema);
        out.insert(
            "inputSchema".to_string(),
            compact_schema_node(&hoisted, true),
        );
    }
    Value::Object(out)
}

/// Compacts a slice of MCP tool definitions via [`compact_tool_schema`] and
/// sorts them alphabetically by `name`.
#[must_use]
pub fn compact_tool_definitions(tools: Vec<Value>) -> Vec<Value> {
    let mut compacted: Vec<Value> = tools.iter().map(compact_tool_schema).collect();
    crate::tools::sort_tools_alphabetically(&mut compacted);
    compacted
}

fn compact_schema_node(node: &Value, is_root: bool) -> Value {
    let Some(obj) = node.as_object() else {
        return node.clone();
    };
    let mut out = Map::new();
    for key in ["type", "required", "enum", "$ref", "definitions", "$defs"] {
        if let Some(val) = obj.get(key) {
            if matches!(key, "definitions" | "$defs")
                && let Some(defs_map) = val.as_object()
            {
                let mut compact_defs = Map::with_capacity(defs_map.len());
                for (dk, dv) in defs_map {
                    compact_defs.insert(dk.clone(), compact_schema_node(dv, false));
                }
                out.insert(key.to_string(), Value::Object(compact_defs));
            } else {
                out.insert(key.to_string(), val.clone());
            }
        }
    }
    if let Some(items) = obj.get("items") {
        out.insert("items".to_string(), compact_schema_node(items, false));
    }
    if let Some(props) = obj.get("properties").and_then(Value::as_object) {
        let mut compact_props = Map::with_capacity(props.len());
        for (prop_name, prop_val) in props {
            compact_props.insert(prop_name.clone(), compact_schema_node(prop_val, false));
        }
        out.insert("properties".to_string(), Value::Object(compact_props));
    }
    // Keep terse option cues only for non-root fields whose description enumerates values
    // without an explicit JSON Schema `enum` array.
    if !is_root
        && !obj.contains_key("enum")
        && let Some(desc) = obj.get("description").and_then(Value::as_str)
        && let Some(hint) = extract_compact_value_hint(desc)
    {
        out.insert("description".to_string(), Value::String(hint));
    }
    Value::Object(out)
}

fn compact_tool_description(raw: &str, max_chars: usize) -> String {
    let first_lead = raw
        .split("\n\n")
        .flat_map(str::lines)
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let collapsed = first_lead.split_whitespace().collect::<Vec<_>>().join(" ");
    let without_parens = strip_parentheticals(&collapsed);
    let first_clause = without_parens
        .split(['.', ';'])
        .next()
        .unwrap_or(without_parens.as_str())
        .trim();
    let trimmed = if first_clause.is_empty() {
        without_parens.trim()
    } else {
        first_clause
    };
    truncate_words_utf8(trimmed, max_chars)
}

/// Hoists in-document JSON pointer `$ref` targets (`#/properties/...`) into
/// `#/definitions/InlineRef_<n>` before schema compaction drops sibling metadata.
fn hoist_internal_refs(schema: &Value) -> Value {
    let mut cloned = schema.clone();
    let mut refs = Vec::new();
    collect_internal_refs(&cloned, &mut refs);
    let mut hoisted: Map<String, Value> = Map::new();
    let mut rewrite_map: Vec<(String, String)> = Vec::new();
    for pointer in refs {
        if !pointer.starts_with("#/properties/") {
            continue;
        }
        if rewrite_map.iter().any(|(old, _)| old == &pointer) {
            continue;
        }
        let json_ptr = &pointer[1..];
        if let Some(target) = cloned.pointer(json_ptr).cloned() {
            let def_name = format!("InlineRef_{}", hoisted.len() + 1);
            let new_ref = format!("#/definitions/{def_name}");
            hoisted.insert(def_name, target);
            rewrite_map.push((pointer, new_ref));
        }
    }
    if !hoisted.is_empty() {
        rewrite_internal_refs(&mut cloned, &rewrite_map);
        if let Some(root) = cloned.as_object_mut() {
            let defs = root
                .entry("definitions".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(defs_map) = defs.as_object_mut() {
                for (k, v) in hoisted {
                    defs_map.entry(k).or_insert(v);
                }
            }
        }
    }
    cloned
}

fn collect_internal_refs(node: &Value, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if let Some(r) = map.get("$ref").and_then(Value::as_str) {
                out.push(r.to_string());
            }
            for v in map.values() {
                collect_internal_refs(v, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_internal_refs(item, out);
            }
        }
        _ => {}
    }
}

fn rewrite_internal_refs(node: &mut Value, map: &[(String, String)]) {
    match node {
        Value::Object(obj) => {
            if let Some(Value::String(r)) = obj.get_mut("$ref")
                && let Some((_, replacement)) = map.iter().find(|(old, _)| old == r)
            {
                *r = replacement.clone();
            }
            for v in obj.values_mut() {
                rewrite_internal_refs(v, map);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                rewrite_internal_refs(item, map);
            }
        }
        _ => {}
    }
}

fn strip_parentheticals(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0usize;
    let mut prev_space = false;
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            c if c.is_whitespace() => {
                if !prev_space && !out.is_empty() {
                    out.push(' ');
                    prev_space = true;
                }
            }
            c => {
                out.push(c);
                prev_space = false;
            }
        }
    }
    out.trim().to_string()
}

fn extract_compact_value_hint(desc: &str) -> Option<String> {
    let trimmed = desc.trim();
    // Preserve explicit value-set descriptions (e.g., "a, b, or c" / "x|y") concisely.
    let lower = trimmed.to_ascii_lowercase();
    let looks_like_enum = lower.contains(" or ") && trimmed.contains(',');
    let has_prefix_list = lower.contains(':');
    if !looks_like_enum && !has_prefix_list {
        return None;
    }
    let candidate = if let Some((_, rhs)) = trimmed.split_once(':') {
        rhs.trim()
    } else {
        trimmed
    };
    let clean = strip_parentheticals(candidate);
    let short = truncate_words_utf8(&clean, 48);
    (!short.is_empty() && short.len() <= 48).then_some(short)
}

fn truncate_words_utf8(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    let prefix: String = s.chars().take(max_chars).collect();
    if let Some(pos) = prefix.rfind(' ')
        && pos > max_chars / 2
    {
        return prefix[..pos].trim_end_matches([',', ';', ':']).to_string();
    }
    prefix.trim_end_matches([',', ';', ':']).to_string()
}

#[derive(Debug, Clone, Copy)]
struct ToolMeta {
    name: &'static str,
    category: &'static str,
    keywords: &'static [&'static str],
}

const TOOL_CATALOG: &[ToolMeta] = &[
    ToolMeta {
        name: "search",
        category: "core",
        keywords: &["web", "meta", "query", "serp", "google", "ddg", "links"],
    },
    ToolMeta {
        name: "fetch",
        category: "core",
        keywords: &["web", "page", "markdown", "http", "stealth", "chunk", "url"],
    },
    ToolMeta {
        name: "extract",
        category: "core",
        keywords: &["html", "css", "selector", "regex", "markdown", "scrape"],
    },
    ToolMeta {
        name: "fetch_batch",
        category: "core",
        keywords: &["multi", "concurrent", "urls", "bulk", "pages"],
    },
    ToolMeta {
        name: "map",
        category: "core",
        keywords: &["sitemap", "robots", "llms.txt", "discover", "links", "site"],
    },
    ToolMeta {
        name: "search_batch",
        category: "core",
        keywords: &["multi", "queries", "bulk", "web", "dedupe"],
    },
    ToolMeta {
        name: "batch",
        category: "core",
        keywords: &["dag", "workflow", "pipeline", "chain", "select", "parallel"],
    },
    ToolMeta {
        name: "news",
        category: "social",
        keywords: &[
            "hn",
            "hackernews",
            "lobsters",
            "producthunt",
            "devto",
            "google",
            "rss",
            "forexfactory",
            "forex",
            "calendar",
            "economic",
        ],
    },
    ToolMeta {
        name: "reddit",
        category: "social",
        keywords: &["subreddit", "thread", "comments", "post", "user"],
    },
    ToolMeta {
        name: "youtube",
        category: "social",
        keywords: &["video", "transcript", "captions", "rss", "channel", "quote"],
    },
    ToolMeta {
        name: "doomscroll",
        category: "social",
        keywords: &["trend", "radar", "velocity", "trending", "viral"],
    },
    ToolMeta {
        name: "intent",
        category: "social",
        keywords: &["pain", "alternatives", "comparison", "reviews", "howto"],
    },
    ToolMeta {
        name: "media",
        category: "social",
        keywords: &[
            "image",
            "audio",
            "video",
            "icon",
            "svg",
            "iconify",
            "openverse",
            "wikimedia",
            "archive",
        ],
    },
    ToolMeta {
        name: "social",
        category: "social",
        keywords: &[
            "x",
            "twitter",
            "linkedin",
            "instagram",
            "insta",
            "tiktok",
            "facebook",
            "fb",
        ],
    },
    ToolMeta {
        name: "papers",
        category: "research",
        keywords: &["academic", "arxiv", "openalex", "semantic", "europepmc"],
    },
    ToolMeta {
        name: "startups",
        category: "research",
        keywords: &["yc", "ycombinator", "launches", "showhn", "founders"],
    },
    ToolMeta {
        name: "maps",
        category: "research",
        keywords: &[
            "places",
            "osm",
            "openstreetmap",
            "nominatim",
            "overpass",
            "geo",
        ],
    },
    ToolMeta {
        name: "jobs",
        category: "research",
        keywords: &["hiring", "careers", "ats", "remote", "salary", "boards"],
    },
    ToolMeta {
        name: "research",
        category: "research",
        keywords: &["deep", "citations", "dossier", "rrf", "bm25", "synthesis"],
    },
    ToolMeta {
        name: "dataset",
        category: "research",
        keywords: &[
            "data",
            "huggingface",
            "zenodo",
            "openml",
            "worldbank",
            "owid",
        ],
    },
    ToolMeta {
        name: "books",
        category: "research",
        keywords: &[
            "isbn",
            "openlibrary",
            "archive",
            "openstax",
            "gutendex",
            "doab",
        ],
    },
    ToolMeta {
        name: "git",
        category: "dev",
        keywords: &[
            "github", "repo", "ingest", "diagram", "mermaid", "wiki", "awesome", "crates", "npm",
            "pypi",
        ],
    },
    ToolMeta {
        name: "docs",
        category: "dev",
        keywords: &[
            "documentation",
            "docsrs",
            "mdn",
            "rfc",
            "llms.txt",
            "library",
        ],
    },
    ToolMeta {
        name: "pkg",
        category: "dev",
        keywords: &[
            "package",
            "registry",
            "osv",
            "advisories",
            "cve",
            "manifest",
            "lockfile",
            "crates",
            "npm",
            "pypi",
        ],
    },
    ToolMeta {
        name: "apis",
        category: "dev",
        keywords: &["public", "rest", "free", "cors", "no_auth", "catalog"],
    },
    ToolMeta {
        name: "free",
        category: "dev",
        keywords: &[
            "tiers", "credits", "hosting", "students", "startups", "cloud",
        ],
    },
    ToolMeta {
        name: "audit",
        category: "dev",
        keywords: &[
            "seo",
            "geo",
            "aeo",
            "cro",
            "psychology",
            "pagerank",
            "checklist",
        ],
    },
    ToolMeta {
        name: "skill_search",
        category: "dev",
        keywords: &[
            "skill",
            "mcp",
            "security",
            "audit",
            "pin",
            "rugpull",
            "skills.sh",
            "prompt-injection",
        ],
    },
    ToolMeta {
        name: "design",
        category: "design",
        keywords: &[
            "design.md",
            "tokens",
            "palette",
            "typography",
            "motion",
            "style",
        ],
    },
    ToolMeta {
        name: "ui",
        category: "design",
        keywords: &[
            "components",
            "libraries",
            "themes",
            "react",
            "vue",
            "svelte",
            "cro",
        ],
    },
    ToolMeta {
        name: "fonts",
        category: "design",
        keywords: &[
            "typography",
            "pairing",
            "google",
            "fontshare",
            "serif",
            "mono",
        ],
    },
    ToolMeta {
        name: "colors",
        category: "design",
        keywords: &[
            "hex", "oklch", "wcag", "contrast", "harmony", "mix", "diff", "palette", "shades",
        ],
    },
    ToolMeta {
        name: "osint",
        category: "osint",
        keywords: &[
            "hunter",
            "handle",
            "username",
            "rdap",
            "subdomains",
            "crt.sh",
            "tech",
            "fingerprint",
            "ioc",
            "threat",
            "hash",
            "ip",
        ],
    },
    ToolMeta {
        name: "academia",
        category: "research",
        keywords: &[
            "university",
            "college",
            "openalex",
            "ror",
            "ipeds",
            "scholarship",
            "exam",
            "gre",
            "sat",
            "ielts",
            "gate",
            "visa",
            "exchange",
            "erasmus",
            "fulbright",
        ],
    },
    ToolMeta {
        name: "communities",
        category: "social",
        keywords: &[
            "discord",
            "threads",
            "whatsapp",
            "reddit",
            "forum",
            "lemmy",
            "matrix",
            "slack",
            "group",
            "community",
        ],
    },
    ToolMeta {
        name: "music",
        category: "social",
        keywords: &[
            "musicbrainz",
            "track",
            "album",
            "artist",
            "lyrics",
            "lrc",
            "radio",
            "cover",
            "openverse",
            "sfx",
            "sound",
            "freesound",
            "cc0",
        ],
    },
    ToolMeta {
        name: "sponsors",
        category: "research",
        keywords: &[
            "sponsor",
            "sponsorship",
            "opencollective",
            "github",
            "propublica",
            "990",
            "funder",
            "grant",
            "event",
        ],
    },
    ToolMeta {
        name: "investors",
        category: "research",
        keywords: &[
            "investor",
            "vc",
            "venture",
            "angel",
            "seed",
            "edgar",
            "form-d",
            "iard",
            "fundraising",
            "funding",
        ],
    },
    ToolMeta {
        name: "visas",
        category: "research",
        keywords: &[
            "visa",
            "travel",
            "immigration",
            "tourist",
            "business",
            "digital-nomad",
            "startup",
            "investor",
            "work",
            "student",
            "transit",
            "gov",
        ],
    },
    ToolMeta {
        name: "shop",
        category: "research",
        keywords: &[
            "shop",
            "shopping",
            "price",
            "prices",
            "product",
            "barcode",
            "gtin",
            "ean",
            "upc",
            "flights",
            "trains",
            "fx",
            "currency",
            "marketplace",
        ],
    },
    ToolMeta {
        name: "deals",
        category: "research",
        keywords: &[
            "deals",
            "deal",
            "coupon",
            "coupons",
            "discount",
            "discounts",
            "promo",
            "sale",
            "cheapshark",
            "ozbargain",
            "dealnews",
            "student",
            "tickets",
        ],
    },
    ToolMeta {
        name: "local",
        category: "local",
        keywords: &[
            "files",
            "disk",
            "bm25",
            "fuzzy",
            "sessions",
            "workspace",
            "props",
            "drives",
            "scan",
        ],
    },
    ToolMeta {
        name: "prospects",
        category: "research",
        keywords: &[
            "prospect",
            "prospects",
            "leads",
            "b2b",
            "b2c",
            "hn",
            "ats",
            "gleif",
            "edgar",
            "reviews",
        ],
    },
    ToolMeta {
        name: "safety",
        category: "research",
        keywords: &[
            "safety", "recall", "recalls", "fda", "openfda", "cpsc", "nhtsa", "cfpb", "drug",
            "food", "barcode",
        ],
    },
    ToolMeta {
        name: "vuln",
        category: "osint",
        keywords: &[
            "vuln", "cve", "nvd", "kev", "cisa", "epss", "osv", "ghsa", "advisory", "security",
        ],
    },
    ToolMeta {
        name: "site_check",
        category: "osint",
        keywords: &[
            "site",
            "headers",
            "hsts",
            "csp",
            "tls",
            "dns",
            "doh",
            "spf",
            "dmarc",
            "urlhaus",
            "reputation",
            "security",
        ],
    },
    ToolMeta {
        name: "patents",
        category: "research",
        keywords: &[
            "patent",
            "patents",
            "google-patents",
            "assignee",
            "inventor",
            "ip",
            "filing",
        ],
    },
    ToolMeta {
        name: "legal",
        category: "research",
        keywords: &[
            "legal",
            "law",
            "legislation",
            "regulation",
            "case-law",
            "federal-register",
            "ecfr",
            "eur-lex",
            "hudoc",
            "statute",
        ],
    },
];

fn tool_meta(name: &str) -> ToolMeta {
    TOOL_CATALOG
        .iter()
        .copied()
        .find(|m| m.name == name)
        .unwrap_or(ToolMeta {
            name: "",
            category: "other",
            keywords: &[],
        })
}

/// Executes `search_tools` against the full (root-gated) tool catalog.
pub fn run_search_tools(
    args: &Map<String, Value>,
    allow_local_roots: &[PathBuf],
    compact_schemas: bool,
) -> Result<String, String> {
    let raw_query = args
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let norm_query = raw_query.to_ascii_lowercase().replace('-', "_");
    let query_tokens: Vec<String> = norm_query
        .split_whitespace()
        .filter(|t| *t != "*" && !t.is_empty())
        .map(str::to_string)
        .collect();
    let category_filter = args
        .get("category")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let explicit_include_schema = args.get("include_schema").and_then(Value::as_bool);
    let limit = crate::tools::parse_number(args.get("limit"), DEFAULT_DISCOVER_LIMIT)
        .clamp(1, MAX_DISCOVER_LIMIT);

    #[allow(deprecated)]
    let full_tools = tool_definitions_for_config(McpMode::Full, true, &[], allow_local_roots);
    let mut scored: Vec<(i32, usize, Value)> = Vec::new();

    for (idx, tool_def) in full_tools.into_iter().enumerate() {
        let Some(name) = tool_def.get("name").and_then(Value::as_str) else {
            continue;
        };
        let meta = tool_meta(name);
        if let Some(cat) = &category_filter
            && meta.category != cat.as_str()
        {
            continue;
        }
        let desc = tool_def
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let score = if query_tokens.is_empty() {
            1
        } else {
            score_tool(name, meta, desc, &tool_def, &norm_query, &query_tokens)
        };
        if score > 0 {
            scored.push((score, idx, tool_def));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let total_matches = scored.len();
    let exact_single = total_matches == 1
        && !norm_query.is_empty()
        && scored
            .first()
            .and_then(|(_, _, v)| v.get("name").and_then(Value::as_str))
            .is_some_and(|n| n == crate::coerce::normalize_tool_name(&norm_query));
    let include_schema = explicit_include_schema.unwrap_or(exact_single);

    let mut results = Vec::with_capacity(scored.len().min(limit));
    for (_, _, raw_def) in scored.into_iter().take(limit) {
        let def = if compact_schemas {
            compact_tool_schema(&raw_def)
        } else {
            raw_def
        };
        let name = def.get("name").and_then(Value::as_str).unwrap_or("");
        let meta = tool_meta(name);
        let desc = def.get("description").and_then(Value::as_str).unwrap_or("");
        let mut entry = Map::new();
        entry.insert("name".to_string(), Value::String(name.to_string()));
        entry.insert(
            "category".to_string(),
            Value::String(meta.category.to_string()),
        );
        entry.insert(
            "description".to_string(),
            Value::String(compact_tool_description(desc, 96)),
        );
        if include_schema {
            if let Some(schema) = def.get("inputSchema") {
                entry.insert("inputSchema".to_string(), schema.clone());
            }
        } else if let Some(req) = def
            .get("inputSchema")
            .and_then(|s| s.get("required"))
            .and_then(Value::as_array)
            && !req.is_empty()
        {
            entry.insert("required".to_string(), Value::Array(req.clone()));
        }
        results.push(Value::Object(entry));
    }

    let payload = json!({
        "total": total_matches,
        "returned": results.len(),
        "tools": results,
    });
    serde_json::to_string(&payload).map_err(|e| format!("failed to serialize tool catalog: {e}"))
}

fn score_tool(
    name: &str,
    meta: ToolMeta,
    desc: &str,
    tool_def: &Value,
    full_query: &str,
    tokens: &[String],
) -> i32 {
    let mut score = 0i32;
    let normalized_query = crate::coerce::normalize_tool_name(full_query);
    if name == full_query || name == normalized_query {
        score += 120;
    } else if name.starts_with(full_query) {
        score += 60;
    } else if name.contains(full_query) {
        score += 40;
    }

    let desc_lower = desc.to_ascii_lowercase();
    let prop_names: Vec<String> = tool_def
        .get("inputSchema")
        .and_then(|s| s.get("properties"))
        .and_then(Value::as_object)
        .map(|m| m.keys().map(|k| k.to_ascii_lowercase()).collect())
        .unwrap_or_default();

    for tok in tokens {
        let mut matched = false;
        if name == tok.as_str() {
            score += 50;
            matched = true;
        } else if name.contains(tok.as_str()) {
            score += 20;
            matched = true;
        }
        if meta.category == tok.as_str() {
            score += 25;
            matched = true;
        }
        if meta.keywords.iter().any(|k| k.contains(tok.as_str())) {
            score += 15;
            matched = true;
        }
        if desc_lower.contains(tok.as_str()) {
            score += 10;
            matched = true;
        }
        if prop_names.iter().any(|p| p.contains(tok.as_str())) {
            score += 8;
            matched = true;
        }
        if !matched && tokens.len() > 1 {
            // Allow partial multi-token queries while rewarding full coverage.
            score -= 2;
        }
    }
    score.max(0)
}

/// Executes `call_tool` in [`McpMode::Discover`], dispatching to any permitted leaf tool.
pub async fn run_call_tool(
    args: &Map<String, Value>,
    services: &McpServices,
    cache: &PageCache,
    no_fallbacks: bool,
    allow_local_roots: &[PathBuf],
    compact_schemas: bool,
) -> Result<String, String> {
    let raw_name = args
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "name must be a non-empty string".to_string())?;
    let norm = crate::coerce::normalize_tool_name(raw_name);
    if norm == "call_tool" {
        return Err("call_tool cannot invoke itself recursively".to_string());
    }
    let forwarded_args = match args.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err("arguments must be a JSON object".to_string()),
    };
    if norm == "search_tools" {
        return run_search_tools(&forwarded_args, allow_local_roots, compact_schemas);
    }
    if norm == "batch" {
        let policy = crate::protocol::ActionPolicy::from_env();
        return run_batch_tool(
            &forwarded_args,
            services,
            cache,
            no_fallbacks,
            allow_local_roots,
            &policy,
        )
        .await;
    }

    #[allow(deprecated)]
    execute_leaf_tool(
        &norm,
        &forwarded_args,
        services,
        cache,
        McpMode::Full,
        true,
        no_fallbacks,
        true,
        allow_local_roots,
    )
    .await
}
