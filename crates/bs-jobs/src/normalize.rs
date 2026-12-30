#![forbid(unsafe_code)]
//! Salary, location, remote flag, URL canonicalization, and deduplication helpers.

use std::sync::LazyLock;

use regex::Regex;
use url::Url;

/// Parsed compensation range normalized to annual units when possible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSalary {
    /// Lower bound in annual currency units.
    pub min: Option<u64>,
    /// Upper bound in annual currency units.
    pub max: Option<u64>,
    /// ISO 4217 currency code.
    pub currency: String,
}

static RE_RANGE_K: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(USD|EUR|GBP|CAD|AUD|SGD|CHF|INR|JPY|\$|€|£|₹|¥)?\s*(\d{1,3}(?:[.,]\d{1,2})?)\s*k\s*(?:-|–|—|to)\s*(?:USD|EUR|GBP|CAD|AUD|SGD|CHF|INR|JPY|\$|€|£|₹|¥)?\s*(\d{1,3}(?:[.,]\d{1,2})?)\s*k")
        .expect("range k regex compiles")
});

static RE_RANGE_FULL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(USD|EUR|GBP|CAD|AUD|SGD|CHF|INR|JPY|\$|€|£|₹|¥)\s*(\d{2,3}(?:,\d{3})+|\d{5,7})\s*(?:-|–|—|to)\s*(?:USD|EUR|GBP|CAD|AUD|SGD|CHF|INR|JPY|\$|€|£|₹|¥)?\s*(\d{2,3}(?:,\d{3})+|\d{5,7})")
        .expect("range full regex compiles")
});

static RE_RANGE_LPA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:₹|INR|Rs\.?)?\s*(\d{1,3}(?:\.\d{1,2})?)\s*(?:-|–|—|to)\s*(\d{1,3}(?:\.\d{1,2})?)\s*(?:LPA|lakhs?\s*(?:per\s*annum|p\.?a\.?)?)")
        .expect("range lpa regex compiles")
});

static RE_HOURLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\$|€|£|USD|EUR|GBP)\s*(\d{2,3}(?:\.\d{1,2})?)(?:\s*(?:-|–|—|to)\s*(?:\$|€|£|USD|EUR|GBP)?\s*(\d{2,3}(?:\.\d{1,2})?))?\s*(?:/\s*|\s+per\s+)(?:hr|hour)\b")
        .expect("hourly regex compiles")
});

static RE_SINGLE_FULL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\$|€|£|₹|USD|EUR|GBP|INR|CAD|AUD|SGD|CHF)\s*(\d{2,3}(?:,\d{3})+|\d{5,7})\b")
        .expect("single full regex compiles")
});

static RE_NON_ALNUM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("non-alnum regex compiles"));

static RE_HTML_TAGS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<[^>]+>").expect("html tag regex compiles"));

static RE_WHITESPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("whitespace regex compiles"));

static RE_SCRIPT_STYLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<(?:script|style)\b[^>]*>.*?</(?:script|style)>")
        .expect("script/style regex compiles")
});

static RE_BLOCK_BREAKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)</?(?:p|div|li|ul|ol|br|hr|tr|h[1-6])\b[^>]*>")
        .expect("block break regex compiles")
});

/// Compact, token-bounded normalized job description extracted from raw HTML/text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedJobDescription {
    /// Cleaned plain-text description bounded to `max_chars`.
    pub text: String,
    /// Detected section heading/content pairs (e.g. `("requirements", "...")`).
    pub sections: Vec<(String, String)>,
    /// Extracted annual-equivalent salary range when present.
    pub salary: Option<ParsedSalary>,
    /// Whether the description signals remote eligibility.
    pub remote: bool,
    /// Whether `text` was truncated to fit `max_chars`.
    pub truncated: bool,
}

fn recognize_section_header(line: &str) -> Option<&'static str> {
    let cleaned = line
        .trim()
        .trim_end_matches(':')
        .trim_start_matches(['#', '*', '-', '•'])
        .trim()
        .to_ascii_lowercase();
    if cleaned.is_empty() || cleaned.len() > 40 {
        return None;
    }
    match cleaned.as_str() {
        "about" | "about us" | "about the role" | "overview" => Some("about"),
        "responsibilities" | "what you will do" | "what you'll do" | "your role" => {
            Some("responsibilities")
        }
        "requirements" | "qualifications" | "what we are looking for" | "must have" => {
            Some("requirements")
        }
        "nice to have" | "bonus" | "preferred qualifications" | "plus" => Some("nice_to_have"),
        "benefits" | "perks" | "what we offer" | "compensation" | "salary" => Some("benefits"),
        _ => None,
    }
}

/// Deterministically strips HTML, extracts sections/salary/remote flag, and bounds output size.
#[must_use]
pub fn normalize_job_description(raw: &str, max_chars: usize) -> NormalizedJobDescription {
    if raw.trim().is_empty() {
        return NormalizedJobDescription {
            text: String::new(),
            sections: Vec::new(),
            salary: None,
            remote: false,
            truncated: false,
        };
    }

    let unescaped = decode_html_entities_fixed_point(raw);
    let without_scripts = RE_SCRIPT_STYLE.replace_all(&unescaped, "\n");
    let with_breaks = RE_BLOCK_BREAKS.replace_all(&without_scripts, "\n");
    let stripped = RE_HTML_TAGS.replace_all(&with_breaks, " ");

    let mut lines = Vec::new();
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut current_heading: Option<&'static str> = None;
    let mut current_buf: Vec<String> = Vec::new();

    for raw_line in stripped.lines() {
        let collapsed = RE_WHITESPACE.replace_all(raw_line, " ");
        let trimmed = collapsed.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(heading) = recognize_section_header(trimmed) {
            if let Some(prev) = current_heading.take()
                && !current_buf.is_empty()
            {
                sections.push((prev.to_string(), current_buf.join(" ")));
                current_buf.clear();
            }
            current_heading = Some(heading);
            lines.push(trimmed.to_string());
            continue;
        }
        if current_heading.is_some() {
            current_buf.push(trimmed.to_string());
        }
        lines.push(trimmed.to_string());
    }
    if let Some(prev) = current_heading
        && !current_buf.is_empty()
    {
        sections.push((prev.to_string(), current_buf.join(" ")));
    }

    let full_text = lines.join("\n");
    let salary = parse_salary(&full_text);
    let remote = detect_remote("", "", Some(&full_text));

    let (text, truncated) = if max_chars == 0 {
        (String::new(), !full_text.is_empty())
    } else if full_text.chars().count() <= max_chars {
        (full_text, false)
    } else {
        let mut out: String = full_text
            .chars()
            .take(max_chars.saturating_sub(3))
            .collect();
        out.push_str("...");
        (out, true)
    };

    NormalizedJobDescription {
        text,
        sections,
        salary,
        remote,
        truncated,
    }
}

fn detect_currency(token: Option<&str>, haystack: &str) -> String {
    let candidate = token.unwrap_or("").trim().to_ascii_uppercase();
    match candidate.as_str() {
        "$" | "USD" => "USD".to_string(),
        "€" | "EUR" => "EUR".to_string(),
        "£" | "GBP" => "GBP".to_string(),
        "₹" | "INR" => "INR".to_string(),
        "¥" | "JPY" => "JPY".to_string(),
        "CAD" => "CAD".to_string(),
        "AUD" => "AUD".to_string(),
        "SGD" => "SGD".to_string(),
        "CHF" => "CHF".to_string(),
        _ => {
            let lower = haystack.to_ascii_lowercase();
            if lower.contains("€") || lower.contains(" eur") {
                "EUR".to_string()
            } else if lower.contains('£') || lower.contains(" gbp") {
                "GBP".to_string()
            } else if lower.contains('₹') || lower.contains(" inr") || lower.contains("lpa") {
                "INR".to_string()
            } else if lower.contains("cad") {
                "CAD".to_string()
            } else if lower.contains("aud") {
                "AUD".to_string()
            } else if lower.contains("sgd") {
                "SGD".to_string()
            } else if lower.contains("chf") {
                "CHF".to_string()
            } else {
                "USD".to_string()
            }
        }
    }
}

fn parse_number_u64(raw: &str) -> Option<u64> {
    let cleaned = raw.replace(',', "").trim().to_string();
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u64)
}

fn parse_k_u64(raw: &str) -> Option<u64> {
    let cleaned = raw.replace(',', ".").trim().to_string();
    cleaned
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| (v * 1_000.0).round() as u64)
}

/// Extracts a normalized annual salary range from free-form text.
#[must_use]
pub fn parse_salary(text: &str) -> Option<ParsedSalary> {
    if text.trim().is_empty() {
        return None;
    }

    if let Some(cap) = RE_RANGE_LPA.captures(text) {
        let lo = cap.get(1)?.as_str().parse::<f64>().ok()?;
        let hi = cap.get(2)?.as_str().parse::<f64>().ok()?;
        if !lo.is_finite() || !hi.is_finite() || lo < 0.0 || hi < 0.0 {
            return None;
        }
        return Some(ParsedSalary {
            min: Some((lo * 100_000.0).round() as u64),
            max: Some((hi * 100_000.0).round() as u64),
            currency: "INR".to_string(),
        });
    }

    if let Some(cap) = RE_HOURLY.captures(text) {
        let currency = detect_currency(cap.get(1).map(|m| m.as_str()), text);
        let lo = cap.get(2)?.as_str().parse::<f64>().ok()?;
        let hi = cap
            .get(3)
            .and_then(|m| m.as_str().parse::<f64>().ok())
            .unwrap_or(lo);
        return Some(ParsedSalary {
            min: Some((lo * 2_080.0).round() as u64),
            max: Some((hi * 2_080.0).round() as u64),
            currency,
        });
    }

    if let Some(cap) = RE_RANGE_FULL.captures(text) {
        let currency = detect_currency(cap.get(1).map(|m| m.as_str()), text);
        let lo = parse_number_u64(cap.get(2)?.as_str())?;
        let hi = parse_number_u64(cap.get(3)?.as_str())?;
        let (min, max) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        if max >= 15_000 {
            return Some(ParsedSalary {
                min: Some(min),
                max: Some(max),
                currency,
            });
        }
    }

    if let Some(cap) = RE_RANGE_K.captures(text) {
        let currency = detect_currency(cap.get(1).map(|m| m.as_str()), text);
        let lo = parse_k_u64(cap.get(2)?.as_str())?;
        let hi = parse_k_u64(cap.get(3)?.as_str())?;
        let (min, max) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        if max >= 15_000 {
            return Some(ParsedSalary {
                min: Some(min),
                max: Some(max),
                currency,
            });
        }
    }

    if let Some(cap) = RE_SINGLE_FULL.captures(text) {
        let currency = detect_currency(cap.get(1).map(|m| m.as_str()), text);
        let val = parse_number_u64(cap.get(2)?.as_str())?;
        if val >= 20_000 {
            return Some(ParsedSalary {
                min: Some(val),
                max: Some(val),
                currency,
            });
        }
    }

    None
}

/// Detects whether a location/title/description indicates remote eligibility.
#[must_use]
pub fn detect_remote(location: &str, title: &str, snippet: Option<&str>) -> bool {
    let mut combined = String::with_capacity(location.len() + title.len() + 32);
    combined.push_str(location);
    combined.push(' ');
    combined.push_str(title);
    if let Some(s) = snippet {
        combined.push(' ');
        combined.push_str(s);
    }
    let lower = combined.to_ascii_lowercase();
    if lower.contains("on-site only")
        || lower.contains("onsite only")
        || lower.contains("no remote")
    {
        return false;
    }
    lower.contains("remote")
        || lower.contains("anywhere")
        || lower.contains("distributed")
        || lower.contains("work from home")
        || lower.contains("wfh")
        || lower.contains("telecommute")
}

/// Infers a coarse ISO country code from a free-form location string.
#[must_use]
pub fn infer_country(location: &str, default_country: &str) -> String {
    let lower = location.to_ascii_lowercase();
    if lower.contains("india")
        || lower.contains("bengaluru")
        || lower.contains("bangalore")
        || lower.contains("hyderabad")
        || lower.contains("mumbai")
        || lower.contains("pune")
        || lower.contains("chennai")
        || lower.contains("gurgaon")
        || lower.contains("noida")
        || lower.contains("delhi")
    {
        return "IN".to_string();
    }
    if lower.contains("united kingdom")
        || lower.contains("london")
        || lower.contains("manchester")
        || lower.contains("edinburgh")
        || lower.contains(", uk")
    {
        return "UK".to_string();
    }
    if lower.contains("germany")
        || lower.contains("berlin")
        || lower.contains("munich")
        || lower.contains("hamburg")
    {
        return "DE".to_string();
    }
    if lower.contains("france") || lower.contains("paris") {
        return "FR".to_string();
    }
    if lower.contains("netherlands") || lower.contains("amsterdam") {
        return "NL".to_string();
    }
    if lower.contains("canada")
        || lower.contains("toronto")
        || lower.contains("vancouver")
        || lower.contains("montreal")
    {
        return "CA".to_string();
    }
    if lower.contains("australia") || lower.contains("sydney") || lower.contains("melbourne") {
        return "AU".to_string();
    }
    if lower.contains("singapore") {
        return "SG".to_string();
    }
    if lower.contains("japan") || lower.contains("tokyo") {
        return "JP".to_string();
    }
    if lower.contains("united states")
        || lower.contains("san francisco")
        || lower.contains("new york")
        || lower.contains("seattle")
        || lower.contains("austin")
        || lower.contains(", us")
        || lower.contains("usa")
    {
        return "US".to_string();
    }
    if lower.contains("dubai") || lower.contains("uae") {
        return "AE".to_string();
    }
    if lower.contains("anywhere") || lower.contains("worldwide") || lower.contains("global") {
        return "GLOBAL".to_string();
    }
    if default_country.trim().is_empty() {
        "GLOBAL".to_string()
    } else {
        default_country.trim().to_ascii_uppercase()
    }
}

/// Strips tracking parameters and normalizes a job URL for deduplication.
#[must_use]
pub fn canonicalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(mut parsed) = Url::parse(trimmed) else {
        return trimmed.to_ascii_lowercase();
    };
    parsed.set_fragment(None);
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            let kl = k.to_ascii_lowercase();
            !kl.starts_with("utm_")
                && kl != "ref"
                && kl != "source"
                && kl != "gh_src"
                && kl != "lever-source"
                && kl != "trk"
                && kl != "trackingid"
                && kl != "fbclid"
                && kl != "gclid"
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut qp = parsed.query_pairs_mut();
        qp.clear();
        for (k, v) in kept {
            qp.append_pair(&k, &v);
        }
    }
    let mut out = parsed.to_string();
    while out.ends_with('/') && out.len() > 8 {
        out.pop();
    }
    out
}

/// Produces a normalized deduplication key from company and title.
#[must_use]
pub fn dedup_key(company: &str, title: &str) -> String {
    let c = RE_NON_ALNUM
        .replace_all(&company.to_ascii_lowercase(), " ")
        .trim()
        .to_string();
    let t = RE_NON_ALNUM
        .replace_all(&title.to_ascii_lowercase(), " ")
        .trim()
        .to_string();
    format!("{c}|{t}")
}

/// Decodes named XML/HTML entities (including typography/punctuation) and decimal/hex
/// numeric character references (`&#NNNN;`, `&#xXXXX;`) in a single pass.
#[must_use]
pub fn decode_html_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';').filter(|&i| i > 0 && i <= 16) else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "hellip" => Some('\u{2026}'),
            "ndash" => Some('\u{2013}'),
            "mdash" => Some('\u{2014}'),
            "lsquo" => Some('\u{2018}'),
            "rsquo" => Some('\u{2019}'),
            "ldquo" => Some('\u{201C}'),
            "rdquo" => Some('\u{201D}'),
            "copy" => Some('\u{00A9}'),
            "reg" => Some('\u{00AE}'),
            "trade" => Some('\u{2122}'),
            num if num.starts_with("#x") || num.starts_with("#X") => {
                u32::from_str_radix(&num[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            num if num.starts_with('#') => num[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

/// Repeatedly decodes HTML/XML entities (up to 3 passes) until reaching a fixed point,
/// handling double-encoded feed payloads such as `&amp;nbsp;`.
#[must_use]
pub fn decode_html_entities_fixed_point(raw: &str) -> String {
    let mut cur = raw.to_string();
    for _ in 0..3 {
        let next = decode_html_entities(&cur);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

/// Strips basic HTML tags and collapses whitespace for clean snippets.
#[must_use]
pub fn strip_html_snippet(raw: &str, max_chars: usize) -> Option<String> {
    if raw.trim().is_empty() {
        return None;
    }
    let unescaped = decode_html_entities_fixed_point(raw);
    let no_tags = RE_HTML_TAGS.replace_all(&unescaped, " ");
    let collapsed = RE_WHITESPACE.replace_all(&no_tags, " ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().count() <= max_chars {
        Some(trimmed.to_string())
    } else {
        let truncated: String = trimmed.chars().take(max_chars.saturating_sub(3)).collect();
        Some(format!("{truncated}..."))
    }
}

/// Returns `true` if `token` appears in `haystack` on word boundaries for alphanumeric edges.
///
/// Prevents substring traps such as `"rust"` matching `"trust"` or `"go"` matching `"governance"`/`"algos"`.
/// Both `haystack` and `token` should already be lowercased.
#[must_use]
pub fn contains_token_word_boundary(haystack: &str, token: &str) -> bool {
    if token.is_empty() {
        return true;
    }
    let starts_alnum = token.chars().next().is_some_and(char::is_alphanumeric);
    let ends_alnum = token.chars().last().is_some_and(char::is_alphanumeric);
    let token_has_hyphen = token.contains('-');
    let is_word_char = |c: char| c.is_alphanumeric() || (!token_has_hyphen && c == '-');
    let mut offset = 0;
    while let Some(rel) = haystack[offset..].find(token) {
        let start = offset + rel;
        let end = start + token.len();
        let left_ok = !starts_alnum
            || haystack[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !is_word_char(c));
        let right_ok = !ends_alnum
            || haystack[end..]
                .chars()
                .next()
                .is_none_or(|c| !is_word_char(c));
        if left_ok && right_ok {
            return true;
        }
        let step = haystack[start..].chars().next().map_or(1, char::len_utf8);
        offset = start + step;
    }
    false
}

/// Case-insensitive word-boundary check matching query tokens.
#[must_use]
pub fn matches_query_tokens(
    query: &str,
    title: &str,
    company: &str,
    snippet: Option<&str>,
) -> bool {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(str::to_lowercase)
        .filter(|t| t.chars().count() >= 2)
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {}",
        title.to_lowercase(),
        company.to_lowercase(),
        snippet.unwrap_or("").to_lowercase()
    );
    let filter_go_phrases =
        tokens.iter().any(|t| t == "go") && !tokens.iter().any(|t| t == "market" || t == "live");
    let go_haystack = if filter_go_phrases {
        haystack
            .replace("go-to-market", " ")
            .replace("go to market", " ")
            .replace("go live", " ")
    } else {
        String::new()
    };
    let matched = tokens
        .iter()
        .filter(|t| {
            let target = if filter_go_phrases && t.as_str() == "go" {
                go_haystack.as_str()
            } else {
                haystack.as_str()
            };
            contains_token_word_boundary(target, t.as_str())
        })
        .count();
    // Require all tokens for 1-2 word queries; at least half for longer queries.
    if tokens.len() <= 2 {
        matched == tokens.len()
    } else {
        matched * 2 >= tokens.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_html_entities, matches_query_tokens, strip_html_snippet};

    #[test]
    fn strip_html_snippet_decodes_entities_before_stripping_tags() {
        let raw = "&lt;div class=&quot;content-intro&quot;&gt;&lt;h3&gt;About Us&lt;/h3&gt;Hello world&lt;/div&gt;";
        let out = strip_html_snippet(raw, 200).expect("expected non-empty snippet");
        assert!(out.contains("About Us"), "missing 'About Us': {out}");
        assert!(out.contains("Hello world"), "missing 'Hello world': {out}");
        assert!(!out.contains('<'), "leaked '<': {out}");
        assert!(!out.contains('>'), "leaked '>': {out}");
    }

    #[test]
    fn decode_html_entities_handles_named_and_hex_entities() {
        let raw = "Remote&nbsp;EU &#x2F; US &amp; &quot;Rust&quot; &#39;dev&#39;";
        assert_eq!(decode_html_entities(raw), "Remote EU / US & \"Rust\" 'dev'");
    }

    #[test]
    fn matches_query_tokens_enforces_word_boundaries() {
        assert!(!matches_query_tokens(
            "rust",
            "Trust & Safety Engineer",
            "Acme",
            Some("Keep users safe")
        ));
        assert!(matches_query_tokens(
            "rust",
            "Senior Rust/Go Engineer",
            "Acme",
            None
        ));
        assert!(!matches_query_tokens(
            "go",
            "Governance & Algos Lead",
            "Acme",
            Some("Policy governance")
        ));
        assert!(matches_query_tokens(
            "go",
            "Backend Go Developer",
            "Acme",
            None
        ));
        assert!(!matches_query_tokens(
            "zzzzqqqq9999",
            "Staff Engineer",
            "Acme",
            Some("Distributed systems")
        ));
    }

    #[test]
    fn strip_html_snippet_decodes_double_encoded_entities() {
        let raw = "&amp;lt;p&amp;gt;Senior&amp;nbsp;Engineer &amp;amp; Lead&amp;lt;/p&amp;gt;";
        let out = strip_html_snippet(raw, 200).expect("snippet");
        assert!(!out.contains("&amp;"), "leaked &amp;: {out}");
        assert!(!out.contains("&nbsp;"), "leaked &nbsp;: {out}");
        assert!(out.contains("Senior Engineer & Lead"), "got: {out}");
    }

    #[test]
    fn matches_query_tokens_rejects_hyphenated_and_non_tech_go_phrases() {
        assert!(!matches_query_tokens(
            "go",
            "Go-to-Market Lead",
            "Acme",
            Some("Own go to market strategy and go live launches")
        ));
        assert!(!matches_query_tokens(
            "go",
            "Product Manager",
            "Acme",
            Some("Prepare go-live checklist")
        ));
        assert!(matches_query_tokens(
            "go",
            "Backend Go Developer",
            "Acme",
            Some("Microservices in Go and PostgreSQL")
        ));
        assert!(matches_query_tokens(
            "go to market",
            "Go to Market Manager",
            "Acme",
            None
        ));
        assert!(matches_query_tokens(
            "go-to-market",
            "Go-to-Market Manager",
            "Acme",
            None
        ));
    }

    #[test]
    fn normalize_job_description_strips_html_extracts_sections_salary_remote_and_bounds() {
        let raw = r#"
            <style>.x{color:red}</style>
            <script>alert(1)</script>
            <h3>About Us</h3>
            <p>We are a fully remote distributed team.</p>
            <h3>Requirements</h3>
            <ul><li>5+ years Rust</li><li>Postgres &amp; Tokio</li></ul>
            <h3>Compensation</h3>
            <p>$150,000 - $190,000 per year</p>
        "#;
        let jd = super::normalize_job_description(raw, 500);
        assert!(!jd.text.contains("alert(1)"));
        assert!(!jd.text.contains("color:red"));
        assert!(!jd.text.contains('<'));
        assert!(jd.remote);
        assert_eq!(jd.salary.as_ref().and_then(|s| s.min), Some(150_000));
        assert_eq!(jd.salary.as_ref().and_then(|s| s.max), Some(190_000));
        assert!(!jd.truncated);
        assert!(
            jd.sections
                .iter()
                .any(|(k, v)| k == "requirements" && v.contains("Rust"))
        );
        assert!(jd.sections.iter().any(|(k, _)| k == "benefits"));

        let bounded = super::normalize_job_description(raw, 40);
        assert!(bounded.truncated);
        assert!(bounded.text.chars().count() <= 40);
        assert!(bounded.text.ends_with("..."));
    }
}
