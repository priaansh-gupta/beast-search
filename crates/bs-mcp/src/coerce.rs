#![forbid(unsafe_code)]
//! Lenient pre-validation argument coercion, conflict guards, and self-healing
//! `isError: true` formatting for MCP tool calls.

use serde_json::{Map, Number, Value};

/// Standard ISO-3166 alpha-2 country codes plus common `"UK"` alias accepted by `jobs`.
const ISO_ALPHA2_CODES: &[&str] = &[
    "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AQ", "AR", "AS", "AT", "AU", "AW", "AX", "AZ",
    "BA", "BB", "BD", "BE", "BF", "BG", "BH", "BI", "BJ", "BL", "BM", "BN", "BO", "BQ", "BR", "BS",
    "BT", "BV", "BW", "BY", "BZ", "CA", "CC", "CD", "CF", "CG", "CH", "CI", "CK", "CL", "CM", "CN",
    "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE", "DJ", "DK", "DM", "DO", "DZ", "EC", "EE",
    "EG", "EH", "ER", "ES", "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA", "GB", "GD", "GE", "GF",
    "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GS", "GT", "GU", "GW", "GY", "HK", "HM",
    "HN", "HR", "HT", "HU", "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE", "JM",
    "JO", "JP", "KE", "KG", "KH", "KI", "KM", "KN", "KP", "KR", "KW", "KY", "KZ", "LA", "LB", "LC",
    "LI", "LK", "LR", "LS", "LT", "LU", "LV", "LY", "MA", "MC", "MD", "ME", "MF", "MG", "MH", "MK",
    "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS", "MT", "MU", "MV", "MW", "MX", "MY", "MZ", "NA",
    "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ", "OM", "PA", "PE", "PF", "PG",
    "PH", "PK", "PL", "PM", "PN", "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS", "RU", "RW",
    "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI", "SJ", "SK", "SL", "SM", "SN", "SO", "SR", "SS",
    "ST", "SV", "SX", "SY", "SZ", "TC", "TD", "TF", "TG", "TH", "TJ", "TK", "TL", "TM", "TN", "TO",
    "TR", "TT", "TV", "TW", "TZ", "UA", "UG", "UK", "UM", "US", "UY", "UZ", "VA", "VC", "VE", "VG",
    "VI", "VN", "VU", "WF", "WS", "YE", "YT", "ZA", "ZM", "ZW",
];

/// Global unambiguous alias mappings `(alias, canonical)`.
/// Applied only when `canonical` is absent or `null`.
const GLOBAL_ALIASES: &[(&str, &str)] = &[
    ("q", "query"),
    ("search_query", "query"),
    ("uri", "url"),
    ("href", "url"),
    ("link", "url"),
    ("max_results", "limit"),
    ("num", "limit"),
    ("n", "limit"),
    ("count", "limit"),
    ("top_k", "limit"),
    ("selector", "css_selector"),
    ("css", "css_selector"),
    ("country_code", "country"),
    ("cc", "country"),
    ("maxTokens", "max_tokens"),
    ("budgetTokens", "budget_tokens"),
    ("cacheOnly", "cache_only"),
    ("dedupSeen", "dedup_seen"),
    ("textOnly", "text_only"),
    ("noLinks", "no_links"),
    ("noAuth", "no_auth"),
    ("perDomain", "per_domain"),
    ("iocWindow", "ioc_window"),
    ("iocType", "ioc_type"),
];

/// Keys whose stringified integers (e.g. `"10"`) are coerced to JSON numbers.
const INT_KEYS: &[&str] = &[
    "limit",
    "offset",
    "depth",
    "budget_tokens",
    "per_domain",
    "max_tokens",
    "max_chars",
    "timeout_ms",
    "concurrency",
    "page",
];

/// Keys whose stringified floats (e.g. `"0.5"`) are coerced to JSON numbers.
const FLOAT_KEYS: &[&str] = &["ratio"];

/// Keys whose stringified booleans (`"true"`/`"false"`) are coerced to JSON booleans.
const BOOL_KEYS: &[&str] = &[
    "dedup_seen",
    "refresh",
    "cache_only",
    "remote",
    "academic",
    "raw",
    "outline",
    "no_links",
    "advisories",
    "cro",
    "no_auth",
    "https",
    "text_only",
    "include_links",
    "ignore_robots",
    "compact",
    "verbose",
    "exact",
];

/// Keys whose CSV strings (e.g. `"hn,reddit"`) are coerced to JSON string arrays.
const ARRAY_KEYS: &[&str] = &[
    "sources", "urls", "queries", "steps", "tags", "tools", "domains", "filters", "fields",
    "engines",
];

/// Applies lenient pre-validation coercion for LLM-generated tool arguments:
/// - Unambiguous key aliases (only when the canonical key is absent or `null`)
/// - Numeric strings (`"10"` -> `10`, `"0.5"` -> `0.5`)
/// - Boolean strings (`"true"` / `"false"` -> `bool`)
/// - CSV strings (`"hn,reddit"` -> `["hn", "reddit"]`) for array parameters
pub(crate) fn coerce_arguments(
    tool_name: &str,
    raw_args: &Map<String, Value>,
) -> Map<String, Value> {
    let mut out = raw_args.clone();
    let norm_tool = tool_name.trim().to_ascii_lowercase().replace('-', "_");

    // 1. Apply unambiguous global aliases only when canonical key is absent/null.
    for &(alias, canonical) in GLOBAL_ALIASES {
        apply_alias(&mut out, alias, canonical);
    }

    // 2. Apply scoped tool-specific aliases only when canonical key is absent/null.
    match norm_tool.as_str() {
        "docs" | "pkg" => {
            apply_alias(&mut out, "lang", "ecosystem");
            apply_alias(&mut out, "eco", "ecosystem");
        }
        "research" => {
            apply_alias(&mut out, "since", "from");
            apply_alias(&mut out, "until", "to");
        }
        _ => {}
    }

    // 3. Coerce scalar/array values in place.
    for (key, value) in out.iter_mut() {
        if let Value::String(s) = value {
            let trimmed = s.trim();
            if INT_KEYS.contains(&key.as_str()) {
                if let Ok(n) = trimmed.parse::<i64>() {
                    *value = Value::Number(Number::from(n));
                }
            } else if FLOAT_KEYS.contains(&key.as_str()) {
                if let Ok(f) = trimmed.parse::<f64>()
                    && f.is_finite()
                    && let Some(num) = Number::from_f64(f)
                {
                    *value = Value::Number(num);
                }
            } else if BOOL_KEYS.contains(&key.as_str()) {
                if trimmed.eq_ignore_ascii_case("true") {
                    *value = Value::Bool(true);
                } else if trimmed.eq_ignore_ascii_case("false") {
                    *value = Value::Bool(false);
                }
            } else if ARRAY_KEYS.contains(&key.as_str()) {
                if trimmed.starts_with('[')
                    && trimmed.ends_with(']')
                    && let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(trimmed)
                {
                    *value = Value::Array(arr);
                    continue;
                }
                let items: Vec<Value> = trimmed
                    .split(',')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .map(|part| Value::String(part.to_string()))
                    .collect();
                *value = Value::Array(items);
            }
        }
    }

    out
}

fn apply_alias(map: &mut Map<String, Value>, alias: &str, canonical: &str) {
    let canonical_missing = match map.get(canonical) {
        None | Some(Value::Null) => true,
        Some(_) => false,
    };
    if canonical_missing && let Some(val) = map.remove(alias) {
        map.insert(canonical.to_string(), val);
    }
}

/// Validates whether `code` is a known ISO-3166 alpha-2 country code (or `"UK"` alias).
pub(crate) fn is_valid_country_code(code: &str) -> bool {
    let upper = code.trim().to_ascii_uppercase();
    upper.len() == 2 && ISO_ALPHA2_CODES.binary_search(&upper.as_str()).is_ok()
}

/// Validates strict `YYYY-MM-DD` calendar date formatting (month `01..=12`, day `01..=31`).
pub(crate) fn is_valid_iso_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let year_ok = bytes[0..4].iter().all(u8::is_ascii_digit);
    let month_ok = bytes[5..7].iter().all(u8::is_ascii_digit);
    let day_ok = bytes[8..10].iter().all(u8::is_ascii_digit);
    if !(year_ok && month_ok && day_ok) {
        return false;
    }
    let month: u32 = date[5..7].parse().unwrap_or(0);
    let day: u32 = date[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// Pre-execution conflict guard returning concise conflict descriptions suitable for
/// [`format_self_healing_error`].
pub(crate) fn check_arg_conflicts(
    tool_name: &str,
    args: &Map<String, Value>,
) -> Result<(), String> {
    let norm = tool_name.trim().to_ascii_lowercase().replace('-', "_");
    match norm.as_str() {
        "docs" => {
            let refresh = args
                .get("refresh")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let cache_only = args
                .get("cache_only")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if refresh && cache_only {
                return Err("refresh and cache_only cannot both be true".to_string());
            }
        }
        "jobs" => {
            if let Some(country) = args.get("country").and_then(Value::as_str) {
                let trimmed = country.trim();
                if !trimmed.is_empty() && !is_valid_country_code(trimmed) {
                    return Err(format!(
                        "invalid country code '{trimmed}': expected ISO-3166 alpha-2 code (e.g. US, IN, GB, UK, DE)"
                    ));
                }
            }
        }
        "research" => {
            let from = args
                .get("from")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let to = args
                .get("to")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(f) = from
                && !is_valid_iso_date(f)
            {
                return Err(format!("invalid 'from' date '{f}': expected YYYY-MM-DD"));
            }
            if let Some(t) = to
                && !is_valid_iso_date(t)
            {
                return Err(format!("invalid 'to' date '{t}': expected YYYY-MM-DD"));
            }
            if let (Some(f), Some(t)) = (from, to)
                && f > t
            {
                return Err(format!(
                    "inverted date range: 'from' ({f}) is after 'to' ({t})"
                ));
            }
        }
        "colors" => {
            if let Some(ratio_val) = args.get("ratio")
                && !ratio_val.is_null()
            {
                let Some(ratio) = ratio_val.as_f64() else {
                    return Err("ratio must be a number between 0.0 and 1.0".to_string());
                };
                if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
                    return Err(format!(
                        "invalid ratio {ratio}: must be between 0.0 and 1.0"
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Removes ANSI escape sequences, stack traces, and internal filesystem paths from
/// error text before returning it to an MCP client.
pub(crate) fn sanitize_error_detail(raw: &str) -> String {
    let stripped_ansi = strip_ansi(raw);
    let mut cleaned_lines = Vec::new();
    for line in stripped_ansi.lines() {
        let trim = line.trim();
        let lower = trim.to_ascii_lowercase();
        if lower.starts_with("stack backtrace:")
            || lower.starts_with("note: run with `rust_backtrace")
            || lower.starts_with("backtrace:")
            || lower.contains("0x7ff")
            || (trim.starts_with("at ") && (trim.contains(".rs:") || trim.contains(".rs\\")))
        {
            break;
        }
        if !trim.is_empty() {
            cleaned_lines.push(redact_paths(trim));
        }
    }
    let joined = cleaned_lines.join(" | ");
    let compact = if joined.is_empty() {
        "execution failed".to_string()
    } else {
        joined
    };
    const MAX_LEN: usize = 360;
    if compact.chars().count() > MAX_LEN {
        let mut out: String = compact.chars().take(MAX_LEN).collect();
        out.push_str("...");
        out
    } else {
        compact
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                let _ = chars.next();
                for seq in chars.by_ref() {
                    if ('@'..='~').contains(&seq) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn redact_paths(line: &str) -> String {
    let mut tokens = Vec::new();
    for tok in line.split_whitespace() {
        let stripped = tok.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ',' | ';'));
        if is_internal_fs_path(stripped) {
            tokens.push("<path>".to_string());
        } else {
            tokens.push(tok.to_string());
        }
    }
    tokens.join(" ")
}

fn is_internal_fs_path(token: &str) -> bool {
    if token.starts_with("http://") || token.starts_with("https://") {
        return false;
    }
    let bytes = token.as_bytes();
    // Windows drive-letter path (e.g. C:\Users\... or C:/Users/...)
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return true;
    }
    // Windows UNC path
    if token.starts_with("\\\\") {
        return true;
    }
    // Unix internal filesystem prefixes
    for prefix in [
        "/home/",
        "/Users/",
        "/tmp/",
        "/var/",
        "/etc/",
        "/root/",
        "/opt/",
        "/usr/",
        "/private/",
        "/proc/",
    ] {
        if token.starts_with(prefix) {
            return true;
        }
    }
    false
}

/// Formats a tool execution error as a sanitized, ANSI-free, self-healing message
/// answering: (1) what failed, (2) why, and (3) exact accepted format + working retry example.
pub(crate) fn format_self_healing_error(tool_name: &str, raw_error: &str) -> String {
    let safe_tool = tool_name.trim();
    let norm = safe_tool.to_ascii_lowercase().replace('-', "_");
    let detail = sanitize_error_detail(raw_error);
    let lower = detail.to_ascii_lowercase();

    let (why, fix) = if lower.contains("refresh") && lower.contains("cache_only") {
        (
            "Both 'refresh: true' (force network) and 'cache_only: true' (forbid network) were set.",
            "Set at most one of 'refresh' or 'cache_only' to true. Example: {\"target\":\"tokio\",\"cache_only\":true} or {\"target\":\"tokio\",\"refresh\":true}",
        )
    } else if lower.contains("invalid country code") || lower.contains("iso-3166") {
        (
            "The 'country' parameter is not a valid 2-letter ISO-3166 alpha-2 code.",
            "Use a 2-letter uppercase code such as US, IN, GB, UK, DE, CA, AU, or omit 'country'. Example: {\"query\":\"rust engineer\",\"country\":\"US\"}",
        )
    } else if lower.contains("inverted date range") {
        (
            "The 'from' start date is later than the 'to' end date.",
            "Pass ISO dates (YYYY-MM-DD) with from <= to. Example: {\"query\":\"rust async\",\"from\":\"2025-01-01\",\"to\":\"2025-12-31\"}",
        )
    } else if lower.contains("invalid 'from' date") || lower.contains("invalid 'to' date") {
        (
            "Date bounds must use strict ISO-8601 calendar format YYYY-MM-DD.",
            "Format dates as YYYY-MM-DD (month 01-12, day 01-31). Example: {\"query\":\"rust async\",\"from\":\"2025-01-01\",\"to\":\"2025-06-30\"}",
        )
    } else if lower.contains("ratio") {
        (
            "The 'ratio' parameter must be a finite number in the inclusive range 0.0..=1.0.",
            "Pass a float between 0.0 and 1.0. Example: {\"action\":\"mix\",\"a\":\"#ff0000\",\"b\":\"#0000ff\",\"ratio\":0.5}",
        )
    } else if lower.contains("max_tokens") {
        (
            "The 'max_tokens' parameter must be a positive integer.",
            "Pass a positive number such as 1000 or 4000. Example: {\"target\":\"serde\",\"max_tokens\":2000}",
        )
    } else if lower.contains("unsupported osint action") {
        (
            "The provided 'action' is not supported by 'osint'.",
            "Use one of: handle, rdap, subdomains, tech, pivot, ioc, check_url, check_ip, check_hash. Example: {\"action\":\"pivot\",\"target\":\"example.com\"}",
        )
    } else if lower.contains("unsupported colors action") {
        (
            "The provided 'action' is not supported by 'colors'.",
            "Use one of: convert, contrast, diff, harmony, mix, lightness, palette. Example: {\"action\":\"contrast\",\"a\":\"#111827\",\"b\":\"#ffffff\"}",
        )
    } else if lower.contains("unsupported dataset source") {
        (
            "The provided 'source' is not supported by 'dataset'.",
            "Use one of: huggingface, zenodo, openml, worldbank, owid, datagov. Example: {\"query\":\"climate\",\"source\":\"zenodo\",\"limit\":5}",
        )
    } else if lower.contains("unsupported package ecosystem") {
        (
            "The provided 'ecosystem' is not supported by 'pkg'.",
            "Use one of: crates, npm, pypi, go, maven, nuget, rubygems, packagist, hex, pub, cocoapods, homebrew. Example: {\"name\":\"serde\",\"ecosystem\":\"crates\"}",
        )
    } else if lower.contains("sources must be an array") {
        (
            "The 'sources' parameter must be an array of strings (or a comma-separated string).",
            "Pass strings such as [\"hn\",\"reddit\"] or \"hn,reddit\". Example: {\"query\":\"rust\",\"sources\":[\"hn\",\"reddit\"]}",
        )
    } else if lower.contains("must be a non-empty string")
        || lower.contains("empty query")
        || lower.contains("query is empty")
    {
        (
            "A required string parameter was missing or blank.",
            default_retry_hint(&norm),
        )
    } else {
        (
            "The tool could not complete with the supplied arguments or upstream state.",
            default_retry_hint(&norm),
        )
    };

    format!("Tool '{safe_tool}' failed: {detail}\nWhy: {why}\nFix: {fix}")
}

fn default_retry_hint(norm_tool: &str) -> &'static str {
    match norm_tool {
        "search" => {
            "Pass non-empty 'query' (optional 'limit' 1..=25). Example: {\"query\":\"rust async\",\"limit\":5}"
        }
        "fetch" => {
            "Pass absolute http/https 'url' (optional 'offset' >= 0). Example: {\"url\":\"https://example.com\"}"
        }
        "jobs" => {
            "Pass 'query' or 'company' (optional ISO-3166 alpha-2 'country'). Example: {\"query\":\"rust\",\"country\":\"US\",\"limit\":10}"
        }
        "research" => {
            "Pass 'query' (optional 'depth' 1..=3, 'from'/'to' YYYY-MM-DD). Example: {\"query\":\"webassembly\",\"depth\":1}"
        }
        "docs" => {
            "Pass 'target' (optional 'ecosystem', 'refresh' OR 'cache_only'). Example: {\"target\":\"tokio\",\"ecosystem\":\"docsrs\"}"
        }
        "dataset" => {
            "Pass 'query' (optional 'source', 'limit' 1..=25). Example: {\"query\":\"climate\",\"source\":\"zenodo\"}"
        }
        "pkg" => {
            "Pass 'name' (optional 'ecosystem') or 'manifest'. Example: {\"name\":\"serde\",\"ecosystem\":\"crates\"}"
        }
        "osint" => {
            "Pass 'action' and 'target'. Example: {\"action\":\"rdap\",\"target\":\"example.com\"}"
        }
        "colors" => {
            "Pass 'action' and color string(s) 'a'/'b'. Example: {\"action\":\"convert\",\"a\":\"#3b82f6\"}"
        }
        "books" => {
            "Pass 'query' (optional 'sources' array, 'limit' 1..=50). Example: {\"query\":\"distributed systems\",\"limit\":5}"
        }
        "news" => {
            "Pass 'query' or 'topic' (optional 'sources' array). Example: {\"query\":\"rust\",\"sources\":[\"hn\"]}"
        }
        "reddit" => {
            "Pass 'query' or 'url' (optional 'limit' 1..=50). Example: {\"query\":\"rust\",\"limit\":5}"
        }
        _ => {
            "Check parameter names and types via tools/list (or search_tools in discover mode) and retry with valid JSON arguments."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn coerces_numeric_boolean_csv_and_aliases() {
        let mut raw = Map::new();
        raw.insert("q".into(), json!("rust news"));
        raw.insert("max_results".into(), json!("10"));
        raw.insert("dedup_seen".into(), json!("true"));
        raw.insert("remote".into(), json!("FALSE"));
        raw.insert("sources".into(), json!("hn, reddit , lobsters"));

        let coerced = coerce_arguments("news", &raw);
        assert_eq!(coerced.get("query"), Some(&json!("rust news")));
        assert!(!coerced.contains_key("q"));
        assert_eq!(coerced.get("limit"), Some(&json!(10)));
        assert!(!coerced.contains_key("max_results"));
        assert_eq!(coerced.get("dedup_seen"), Some(&json!(true)));
        assert_eq!(coerced.get("remote"), Some(&json!(false)));
        assert_eq!(
            coerced.get("sources"),
            Some(&json!(["hn", "reddit", "lobsters"]))
        );
    }

    #[test]
    fn alias_never_overrides_canonical_key() {
        let mut raw = Map::new();
        raw.insert("query".into(), json!("canonical"));
        raw.insert("q".into(), json!("alias"));
        raw.insert("limit".into(), json!(5));
        raw.insert("num".into(), json!("99"));
        raw.insert("url".into(), json!("https://canonical.example"));
        raw.insert("uri".into(), json!("https://alias.example"));

        let coerced = coerce_arguments("search", &raw);
        assert_eq!(coerced.get("query"), Some(&json!("canonical")));
        assert_eq!(coerced.get("limit"), Some(&json!(5)));
        assert_eq!(
            coerced.get("url"),
            Some(&json!("https://canonical.example"))
        );
    }

    #[test]
    fn coerces_ratio_and_json_array_string() {
        let mut raw = Map::new();
        raw.insert("ratio".into(), json!("0.25"));
        raw.insert("sources".into(), json!(r#"["hn","reddit"]"#));

        let coerced = coerce_arguments("colors", &raw);
        assert_eq!(coerced.get("ratio"), Some(&json!(0.25)));
        assert_eq!(coerced.get("sources"), Some(&json!(["hn", "reddit"])));
    }

    #[test]
    fn conflict_guards_catch_refresh_cache_only_country_and_dates() {
        let docs_bad = serde_json::from_value::<Map<String, Value>>(json!({
            "target": "tokio",
            "refresh": true,
            "cache_only": true
        }))
        .unwrap();
        assert!(check_arg_conflicts("docs", &docs_bad).is_err());

        let jobs_bad = serde_json::from_value::<Map<String, Value>>(json!({
            "query": "rust",
            "country": "USA"
        }))
        .unwrap();
        assert!(check_arg_conflicts("jobs", &jobs_bad).is_err());

        let jobs_ok = serde_json::from_value::<Map<String, Value>>(json!({
            "query": "rust",
            "country": "UK"
        }))
        .unwrap();
        assert!(check_arg_conflicts("jobs", &jobs_ok).is_ok());

        let research_inverted = serde_json::from_value::<Map<String, Value>>(json!({
            "query": "ai",
            "from": "2026-05-01",
            "to": "2026-01-01"
        }))
        .unwrap();
        assert!(check_arg_conflicts("research", &research_inverted).is_err());

        let research_bad_fmt = serde_json::from_value::<Map<String, Value>>(json!({
            "query": "ai",
            "from": "2026-13-01"
        }))
        .unwrap();
        assert!(check_arg_conflicts("research", &research_bad_fmt).is_err());

        let research_ok = serde_json::from_value::<Map<String, Value>>(json!({
            "query": "ai",
            "from": "2025-01-01",
            "to": "2025-12-31"
        }))
        .unwrap();
        assert!(check_arg_conflicts("research", &research_ok).is_ok());

        let colors_bad = serde_json::from_value::<Map<String, Value>>(json!({
            "action": "mix",
            "a": "#000000",
            "b": "#ffffff",
            "ratio": 1.5
        }))
        .unwrap();
        assert!(check_arg_conflicts("colors", &colors_bad).is_err());
    }

    #[test]
    fn self_healing_error_sanitizes_paths_stack_traces_and_ansi() {
        let raw = "\x1b[31mfailed reading C:\\Users\\secret\\project\\src\\main.rs and /home/alice/.config/token\nstack backtrace:\n  0: 0x7ff612345678\n  at src/main.rs:42";
        let formatted = format_self_healing_error("docs", raw);
        assert!(formatted.contains("Tool 'docs' failed:"));
        assert!(formatted.contains("Why:"));
        assert!(formatted.contains("Fix:"));
        assert!(formatted.contains("Example:"));
        assert!(!formatted.contains("secret\\project"));
        assert!(!formatted.contains("/home/alice"));
        assert!(!formatted.contains("0x7ff"));
        assert!(!formatted.contains("backtrace"));
        assert!(!formatted.contains('\x1b'));
    }
}
