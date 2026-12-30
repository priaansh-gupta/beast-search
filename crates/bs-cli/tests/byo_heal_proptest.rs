#![forbid(unsafe_code)]
//! Deterministic property- and fuzz-aligned tests for BYO custom sources,
//! credential hygiene, URL/template encoding, input healing, and cache keys.
//!
//! Uses a seeded `SplitMix64` PRNG (200+ generated cases per invariant) so every
//! test is fast, 100% deterministic, zero-network, and leaves no regression files.

use bs_cli::custom_source::encode_base64;
use bs_cli::input_heal::{
    clean_input, damerau_levenshtein, detect_input, extract_multi_token_hints,
};
use bs_core::auth::{MAX_SOURCE_ID_LEN, credential_file_stem, validate_source_id};
use bs_core::overlay::{
    CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
    custom_source_cache_fingerprint, render_json_body_template, render_query_template,
    url_encode_component,
};
use bs_core::ssrf::{redact_url_with_params, strip_query_params};
use bs_core::traits::ExtractFormat;
use bs_mcp::cache::PageCacheKey;

// ---------------------------------------------------------------------------
// Deterministic PRNG & generators
// ---------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn range(&mut self, max_exclusive: usize) -> usize {
        if max_exclusive == 0 {
            return 0;
        }
        (self.next_u64() as usize) % max_exclusive
    }

    fn bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }

    fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.range(slice.len())]
    }

    fn ascii_printable(&mut self, max_len: usize) -> String {
        let len = self.range(max_len + 1);
        let mut out = String::with_capacity(len);
        for _ in 0..len {
            let b = 0x20u8 + (self.range(95) as u8);
            out.push(b as char);
        }
        out
    }

    fn ascii_alnum(&mut self, min_len: usize, max_len: usize) -> String {
        const ALPH: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        let span = max_len.saturating_sub(min_len) + 1;
        let len = min_len + self.range(span);
        let mut out = String::with_capacity(len);
        for _ in 0..len {
            out.push(*self.choose(ALPH) as char);
        }
        out
    }

    fn adversarial_utf8(&mut self, max_len: usize) -> String {
        const POOL: &[char] = &[
            'a',
            'Z',
            '0',
            '9',
            ' ',
            '\t',
            '\n',
            '\r',
            '"',
            '\'',
            '\\',
            '/',
            '&',
            '=',
            '#',
            '?',
            '{',
            '}',
            '[',
            ']',
            '(',
            ')',
            ':',
            ';',
            ',',
            '.',
            '!',
            '@',
            '%',
            '+',
            '~',
            '-',
            '_',
            '\0',
            '\u{0007}',
            '\u{001B}',
            '\u{00AD}',
            '\u{200B}',
            '\u{200C}',
            '\u{200D}',
            '\u{202E}',
            '\u{2060}',
            '\u{FEFF}',
            '\u{00E9}',
            '\u{03B1}',
            '\u{4E2D}',
            '\u{6587}',
            '\u{3002}',
            '\u{FF0C}',
            '\u{201C}',
            '\u{201D}',
            '\u{1F600}',
            '\u{1F980}',
            '\u{1F680}',
        ];
        let len = self.range(max_len + 1);
        let mut out = String::with_capacity(len * 2);
        for _ in 0..len {
            out.push(*self.choose(POOL));
        }
        out
    }

    fn valid_source_id(&mut self, min_len: usize, max_len: usize) -> String {
        const FIRST: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        const REST: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_-";
        let lo = min_len.max(1);
        let hi = max_len.max(lo);
        let len = lo + self.range(hi - lo + 1);
        let mut out = String::with_capacity(len);
        out.push(*self.choose(FIRST) as char);
        for _ in 1..len {
            out.push(*self.choose(REST) as char);
        }
        out
    }

    fn random_bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| (self.next_u64() & 0xff) as u8).collect()
    }
}

fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(format!("truncated percent escape at {i} in {input:?}"));
            }
            let hi = from_hex(bytes[i + 1])
                .ok_or_else(|| format!("bad hex nibble {:?}", bytes[i + 1] as char))?;
            let lo = from_hex(bytes[i + 2])
                .ok_or_else(|| format!("bad hex nibble {:?}", bytes[i + 2] as char))?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|e| format!("invalid utf-8: {e}"))
}

const fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_base64(input: &str) -> Vec<u8> {
    fn val(b: u8) -> u8 {
        match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("invalid base64 char: {}", b as char),
        }
    }
    assert_eq!(input.len() % 4, 0, "base64 length must be multiple of 4");
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let a = val(chunk[0]);
        let b = val(chunk[1]);
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2]);
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3]);
                out.push((c << 6) | d);
            }
        }
    }
    out
}

fn is_rfc3986_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

fn is_lowercase_hex_64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn sample_spec() -> CustomSourceSpec {
    CustomSourceSpec {
        id: "demo-src".to_string(),
        method: CustomSourceMethod::Get,
        auth: CustomSourceAuthMode::Bearer,
        header_name: Some("X-Api-Key".to_string()),
        param_name: Some("api_key".to_string()),
        format: CustomSourceFormat::Json,
        jq: Some(".items[]".to_string()),
        css_selector: Some("article a".to_string()),
        ..CustomSourceSpec::default()
    }
}

const CASES: usize = 220;

// ===========================================================================
// 1. url_encode_component (16 tests)
// ===========================================================================

#[test]
fn url_encode_never_emits_raw_space() {
    let mut rng = Rng::new(0x1001);
    for _ in 0..CASES {
        let s = format!("a {} {}", rng.ascii_printable(32), rng.adversarial_utf8(24));
        let enc = url_encode_component(&s);
        assert!(!enc.contains(' '), "raw space leaked in {enc:?}");
    }
}

#[test]
fn url_encode_never_emits_raw_ampersand() {
    let mut rng = Rng::new(0x1002);
    for _ in 0..CASES {
        let s = format!("k=v&{}&x", rng.adversarial_utf8(32));
        let enc = url_encode_component(&s);
        assert!(!enc.contains('&'), "raw '&' leaked in {enc:?}");
    }
}

#[test]
fn url_encode_never_emits_raw_equals() {
    let mut rng = Rng::new(0x1003);
    for _ in 0..CASES {
        let s = format!("a={}={}", rng.ascii_printable(24), rng.adversarial_utf8(16));
        let enc = url_encode_component(&s);
        assert!(!enc.contains('='), "raw '=' leaked in {enc:?}");
    }
}

#[test]
fn url_encode_never_emits_raw_hash() {
    let mut rng = Rng::new(0x1004);
    for _ in 0..CASES {
        let s = format!("frag#{}#end", rng.adversarial_utf8(32));
        let enc = url_encode_component(&s);
        assert!(!enc.contains('#'), "raw '#' leaked in {enc:?}");
    }
}

#[test]
fn url_encode_never_emits_raw_question_mark() {
    let mut rng = Rng::new(0x1005);
    for _ in 0..CASES {
        let s = format!("q?{}?z", rng.adversarial_utf8(32));
        let enc = url_encode_component(&s);
        assert!(!enc.contains('?'), "raw '?' leaked in {enc:?}");
    }
}

#[test]
fn url_encode_never_emits_raw_slash() {
    let mut rng = Rng::new(0x1006);
    for _ in 0..CASES {
        let s = format!("../{}/path", rng.adversarial_utf8(32));
        let enc = url_encode_component(&s);
        assert!(!enc.contains('/'), "raw '/' leaked in {enc:?}");
    }
}

#[test]
fn url_encode_unreserved_ascii_identity() {
    let unreserved = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~";
    assert_eq!(url_encode_component(unreserved), unreserved);
    let mut rng = Rng::new(0x1007);
    let bytes = unreserved.as_bytes();
    for _ in 0..CASES {
        let len = rng.range(48);
        let s: String = (0..len).map(|_| *rng.choose(bytes) as char).collect();
        assert_eq!(url_encode_component(&s), s);
    }
}

#[test]
fn url_encode_percent_sign_always_encoded() {
    let mut rng = Rng::new(0x1008);
    for _ in 0..CASES {
        let s = format!("%20%2F{}%%", rng.ascii_printable(24));
        let enc = url_encode_component(&s);
        assert!(enc.starts_with("%2520%252F"));
        assert!(enc.ends_with("%25%25"));
    }
}

#[test]
fn url_encode_all_percent_escapes_valid_uppercase_hex() {
    let mut rng = Rng::new(0x1009);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(40);
        let enc = url_encode_component(&s);
        let b = enc.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                assert!(i + 2 < b.len(), "truncated escape in {enc:?}");
                for &h in &b[i + 1..=i + 2] {
                    assert!(
                        h.is_ascii_digit() || (b'A'..=b'F').contains(&h),
                        "non-uppercase hex nibble {:?} in {enc:?}",
                        h as char
                    );
                }
                i += 3;
            } else {
                assert!(
                    is_rfc3986_unreserved(b[i]),
                    "unsafe byte {} in {enc:?}",
                    b[i]
                );
                i += 1;
            }
        }
    }
}

#[test]
fn url_encode_round_trips_printable_ascii() {
    let mut rng = Rng::new(0x100A);
    for _ in 0..CASES {
        let s = rng.ascii_printable(64);
        let enc = url_encode_component(&s);
        let dec = percent_decode(&enc).expect("valid percent encoding");
        assert_eq!(dec, s);
    }
}

#[test]
fn url_encode_round_trips_utf8_multibyte() {
    let mut rng = Rng::new(0x100B);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(48);
        let enc = url_encode_component(&s);
        let dec = percent_decode(&enc).expect("valid utf-8 round-trip");
        assert_eq!(dec, s);
    }
}

#[test]
fn url_encode_round_trips_emoji_and_cjk() {
    let samples = [
        "🦀 Rust 2024",
        "日本語の検索クエリ",
        "中文测试 & 参数=值",
        "مرحبا بالعالم",
        "🚀🔥✨/test?a=1#b",
        "café naïve résumé",
    ];
    for s in samples {
        let enc = url_encode_component(s);
        assert_eq!(percent_decode(&enc).unwrap(), s);
        for forbidden in [' ', '&', '=', '#', '?', '/'] {
            assert!(!enc.contains(forbidden));
        }
    }
}

#[test]
fn url_encode_round_trips_control_chars() {
    let mut s = String::new();
    for b in 0u8..=0x1f {
        s.push(b as char);
    }
    s.push(0x7f as char);
    let enc = url_encode_component(&s);
    assert_eq!(percent_decode(&enc).unwrap(), s);
    assert!(!enc.bytes().any(|b| b < 0x20 || b == 0x7f));
}

#[test]
fn url_encode_empty_and_whitespace_only() {
    assert_eq!(url_encode_component(""), "");
    assert_eq!(url_encode_component("   "), "%20%20%20");
    assert_eq!(url_encode_component("\t\r\n"), "%09%0D%0A");
}

#[test]
fn url_encode_double_encode_differs_when_non_unreserved() {
    let mut rng = Rng::new(0x100F);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(30);
        let once = url_encode_component(&s);
        let twice = url_encode_component(&once);
        if s.bytes().all(is_rfc3986_unreserved) {
            assert_eq!(once, twice);
        } else {
            assert_ne!(once, twice, "expected % to be re-encoded for {s:?}");
        }
    }
}

#[test]
fn url_encode_randomized_corpus_only_safe_chars() {
    let mut rng = Rng::new(0x1010);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(60);
        let enc = url_encode_component(&s);
        for &b in enc.as_bytes() {
            assert!(
                is_rfc3986_unreserved(b) || b == b'%',
                "unexpected byte {b} in {enc:?}"
            );
        }
    }
}

// ===========================================================================
// 2. render_query_template & render_json_body_template (16 tests)
// ===========================================================================

#[test]
fn render_query_template_never_panics_on_quotes_and_backslashes() {
    let mut rng = Rng::new(0x2001);
    let tpl = "https://api.example.com/search?q={query}&limit={limit}";
    for _ in 0..CASES {
        let q = format!("\"'\\{}\"'\\", rng.ascii_printable(32));
        let out = render_query_template(tpl, &q, rng.range(100));
        assert!(out.starts_with("https://api.example.com/search?q="));
        assert!(out.contains("&limit="));
    }
}

#[test]
fn render_query_template_never_panics_on_newlines_and_controls() {
    let mut rng = Rng::new(0x2002);
    let tpl = "https://api.example.com/s?q={query}&n={limit}";
    for _ in 0..CASES {
        let q = format!("\r\n\t\0\x1b{}", rng.adversarial_utf8(24));
        let out = render_query_template(tpl, &q, rng.range(50));
        assert!(!out.contains('\n') && !out.contains('\r') && !out.contains('\0'));
    }
}

#[test]
fn render_query_template_never_panics_on_braces_and_unicode() {
    let mut rng = Rng::new(0x2003);
    let tpl = "https://api.example.com/s?q={query}&n={limit}";
    for _ in 0..CASES {
        let q = format!("{{query}}{{limit}}{}", rng.adversarial_utf8(32));
        let out = render_query_template(tpl, &q, rng.range(25));
        assert!(out.contains("&n="));
    }
}

#[test]
fn render_query_template_encodes_query_delimiters() {
    let mut rng = Rng::new(0x2004);
    let tpl = "https://api.example.com/s?q={query}";
    for _ in 0..CASES {
        let q = rng.adversarial_utf8(32);
        let out = render_query_template(tpl, &q, 5);
        let value = out.strip_prefix("https://api.example.com/s?q=").unwrap();
        for bad in [' ', '&', '=', '#', '?', '/'] {
            assert!(
                !value.contains(bad),
                "raw {bad:?} in rendered query {value:?}"
            );
        }
    }
}

#[test]
fn render_query_template_replaces_limit_accurately() {
    for limit in [0usize, 1, 7, 10, 42, 100, usize::MAX] {
        let out = render_query_template("https://example.com/?q={query}&n={limit}", "ok", limit);
        assert_eq!(out, format!("https://example.com/?q=ok&n={limit}"));
    }
}

#[test]
fn render_query_template_replaces_multiple_occurrences() {
    let out = render_query_template(
        "https://example.com/?a={query}&b={query}&l1={limit}&l2={limit}",
        "x y",
        9,
    );
    assert_eq!(out, "https://example.com/?a=x%20y&b=x%20y&l1=9&l2=9");
}

#[test]
fn render_query_template_no_placeholders_unchanged() {
    let tpl = "https://example.com/static?a=1&b=2";
    assert_eq!(render_query_template(tpl, "anything & more", 99), tpl);
}

#[test]
fn render_query_template_empty_query_and_zero_limit() {
    assert_eq!(
        render_query_template("https://example.com/?q={query}&n={limit}", "", 0),
        "https://example.com/?q=&n=0"
    );
}

#[test]
fn render_json_body_never_panics_on_quotes_and_backslashes() {
    let mut rng = Rng::new(0x2009);
    let tpl = r#"{"q":"{query}","limit":{limit}}"#;
    for _ in 0..CASES {
        let q = format!("a\"b\\c\"\"\\\\{}", rng.ascii_printable(32));
        let rendered = render_json_body_template(tpl, &q, rng.range(100));
        let parsed: serde_json::Value =
            serde_json::from_str(&rendered).expect("valid JSON after escaping quotes/backslashes");
        assert_eq!(parsed["q"].as_str(), Some(q.as_str()));
    }
}

#[test]
fn render_json_body_never_panics_on_newlines_tabs_cr() {
    let mut rng = Rng::new(0x200A);
    let tpl = r#"{"query":"{query}","limit":{limit}}"#;
    for _ in 0..CASES {
        let q = format!("line1\nline2\r\n\tindented {}", rng.ascii_printable(24));
        let rendered = render_json_body_template(tpl, &q, rng.range(100));
        let parsed: serde_json::Value =
            serde_json::from_str(&rendered).expect("valid JSON with whitespace controls");
        assert_eq!(parsed["query"].as_str(), Some(q.as_str()));
    }
}

#[test]
fn render_json_body_never_panics_on_control_chars() {
    let tpl = r#"{"q":"{query}","limit":{limit}}"#;
    for b in 0u8..=0x1f {
        let q = format!("pre{}post", b as char);
        let rendered = render_json_body_template(tpl, &q, 5);
        let parsed: serde_json::Value =
            serde_json::from_str(&rendered).expect("valid JSON with control char");
        assert_eq!(parsed["q"].as_str(), Some(q.as_str()));
    }
}

#[test]
fn render_json_body_never_panics_on_braces_and_placeholders() {
    let mut rng = Rng::new(0x200C);
    let tpl = r#"{"q":"{query}","limit":{limit}}"#;
    for _ in 0..CASES {
        let q = format!("{{{{\"k\":\"{{limit}}\"}}}} {}", rng.adversarial_utf8(24));
        let rendered = render_json_body_template(tpl, &q, rng.range(50));
        let _: serde_json::Value = serde_json::from_str(&rendered).expect("valid JSON with braces");
    }
}

#[test]
fn render_json_body_never_panics_on_unicode_and_emoji() {
    let mut rng = Rng::new(0x200D);
    let tpl = r#"{"q":"{query}","limit":{limit}}"#;
    for _ in 0..CASES {
        let q = rng.adversarial_utf8(48);
        let rendered = render_json_body_template(tpl, &q, rng.range(500));
        let parsed: serde_json::Value =
            serde_json::from_str(&rendered).expect("valid JSON with arbitrary unicode");
        assert_eq!(parsed["q"].as_str(), Some(q.as_str()));
    }
}

#[test]
fn render_json_body_parses_valid_json_simple_object() {
    let tpl = r#"{"query":"{query}","limit":{limit},"ok":true}"#;
    let mut rng = Rng::new(0x200E);
    for _ in 0..CASES {
        let q = rng.adversarial_utf8(36);
        let limit = rng.range(1000);
        let rendered = render_json_body_template(tpl, &q, limit);
        let val: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(val["query"], q);
        assert_eq!(val["limit"], limit);
        assert_eq!(val["ok"], true);
    }
}

#[test]
fn render_json_body_parses_valid_json_nested_array() {
    let tpl = r#"{"filters":[{"field":"text","value":"{query}"}],"pagination":{"size":{limit}}}"#;
    let mut rng = Rng::new(0x200F);
    for _ in 0..CASES {
        let q = rng.adversarial_utf8(36);
        let limit = rng.range(200);
        let rendered = render_json_body_template(tpl, &q, limit);
        let val: serde_json::Value = serde_json::from_str(&rendered).expect("valid nested json");
        assert_eq!(val["filters"][0]["value"], q);
        assert_eq!(val["pagination"]["size"], limit);
    }
}

#[test]
fn render_json_body_round_trips_exact_query_field_value() {
    let tpl = r#"{"q":"{query}"}"#;
    let mut rng = Rng::new(0x2010);
    for _ in 0..CASES {
        let q = rng.ascii_printable(80);
        let rendered = render_json_body_template(tpl, &q, 10);
        let val: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(val["q"].as_str(), Some(q.as_str()));
    }
}

// ===========================================================================
// 3. redact_url_with_params & strip_query_params (16 tests)
// ===========================================================================

#[test]
fn redact_url_hides_secret_lowercase_key() {
    let mut rng = Rng::new(0x3001);
    for _ in 0..CASES {
        let secret = format!("tok_{}", rng.ascii_alnum(12, 24));
        let url = format!("https://api.example.com/v1?q=rust&api_key={secret}&page=2");
        let redacted = redact_url_with_params(&url, &["api_key"]);
        assert!(!redacted.contains(&secret), "secret leaked in {redacted}");
        assert!(redacted.contains("q=rust"));
        assert!(redacted.contains("page=2"));
    }
}

#[test]
fn redact_url_hides_secret_uppercase_key() {
    let mut rng = Rng::new(0x3002);
    for _ in 0..CASES {
        let secret = format!("sec_{}", rng.ascii_alnum(12, 24));
        let url = format!("https://api.example.com/v1?API_KEY={secret}&q=go");
        let redacted = redact_url_with_params(&url, &["api_key"]);
        assert!(!redacted.contains(&secret));
        assert!(redacted.contains("q=go"));
    }
}

#[test]
fn redact_url_hides_secret_mixed_case_key() {
    let cases = ["Token", "tOkEn", "TOKEN", "token", "ToKeN"];
    let mut rng = Rng::new(0x3003);
    for _ in 0..CASES {
        let key = *rng.choose(&cases);
        let secret = format!("mx_{}", rng.ascii_alnum(12, 24));
        let url = format!("https://api.example.com/data?a=1&{key}={secret}&b=2");
        let redacted = redact_url_with_params(&url, &["token"]);
        assert!(!redacted.contains(&secret), "secret leaked for key {key}");
        assert!(redacted.contains("a=1") && redacted.contains("b=2"));
    }
}

#[test]
fn redact_url_hides_secret_at_first_position() {
    let mut rng = Rng::new(0x3004);
    for _ in 0..CASES {
        let secret = format!("f_{}", rng.ascii_alnum(14, 24));
        let url = format!("https://api.example.com/s?key={secret}&q=hello&limit=5");
        let redacted = redact_url_with_params(&url, &["key"]);
        assert!(!redacted.contains(&secret));
        assert!(redacted.contains("q=hello") && redacted.contains("limit=5"));
    }
}

#[test]
fn redact_url_hides_secret_at_middle_position() {
    let mut rng = Rng::new(0x3005);
    for _ in 0..CASES {
        let secret = format!("m_{}", rng.ascii_alnum(14, 24));
        let url = format!("https://api.example.com/s?q=hello&key={secret}&limit=5");
        let redacted = redact_url_with_params(&url, &["key"]);
        assert!(!redacted.contains(&secret));
        assert!(redacted.contains("q=hello") && redacted.contains("limit=5"));
    }
}

#[test]
fn redact_url_hides_secret_at_last_position() {
    let mut rng = Rng::new(0x3006);
    for _ in 0..CASES {
        let secret = format!("l_{}", rng.ascii_alnum(14, 24));
        let url = format!("https://api.example.com/s?q=hello&limit=5&key={secret}");
        let redacted = redact_url_with_params(&url, &["key"]);
        assert!(!redacted.contains(&secret));
        assert!(redacted.contains("q=hello") && redacted.contains("limit=5"));
    }
}

#[test]
fn redact_url_hides_duplicate_secret_params() {
    let mut rng = Rng::new(0x3007);
    for _ in 0..CASES {
        let s1 = format!("d1_{}", rng.ascii_alnum(10, 18));
        let s2 = format!("d2_{}", rng.ascii_alnum(10, 18));
        let url = format!("https://api.example.com/?token={s1}&q=ok&TOKEN={s2}");
        let redacted = redact_url_with_params(&url, &["token"]);
        assert!(!redacted.contains(&s1));
        assert!(!redacted.contains(&s2));
        assert!(redacted.contains("q=ok"));
    }
}

#[test]
fn redact_url_preserves_non_secret_params() {
    let mut rng = Rng::new(0x3008);
    for _ in 0..CASES {
        let val = rng.ascii_alnum(4, 12);
        let secret = format!("prv_{}", rng.ascii_alnum(12, 20));
        let url = format!("https://api.example.com/v1?safe={val}&auth={secret}");
        let redacted = redact_url_with_params(&url, &["auth"]);
        assert!(redacted.contains(&format!("safe={val}")));
        assert!(!redacted.contains(&secret));
    }
}

#[test]
fn redact_url_strips_userinfo_and_fragment() {
    let secret_pw = "SuperSecretPass99";
    let secret_frag = "frag_secret_77";
    let url = format!("https://admin:{secret_pw}@api.example.com/v1?q=1&tok=ABC#{secret_frag}");
    let redacted = redact_url_with_params(&url, &["tok"]);
    assert!(!redacted.contains(secret_pw));
    assert!(!redacted.contains(secret_frag));
    assert!(!redacted.contains("ABC"));
    assert!(redacted.contains("***@"));
    assert!(redacted.contains("q=1"));
}

#[test]
fn redact_url_malformed_input_never_leaks_query() {
    let secret = "malformed_secret_xyz123";
    let raw = format!("http://user:pw@bad host/path?api_key={secret}#frag");
    let redacted = redact_url_with_params(&raw, &["api_key"]);
    assert!(!redacted.contains(secret));
    assert!(!redacted.contains("pw"));
}

#[test]
fn strip_query_params_removes_lowercase_secret() {
    let mut rng = Rng::new(0x300B);
    for _ in 0..CASES {
        let secret = format!("st_{}", rng.ascii_alnum(12, 20));
        let url = format!("https://api.example.com/v1?q=rust&api_key={secret}&n=3");
        let out = strip_query_params(&url, &["api_key"]).expect("valid url");
        assert!(!out.contains(&secret));
        assert!(!out.contains("api_key"));
        assert!(out.contains("q=rust") && out.contains("n=3"));
    }
}

#[test]
fn strip_query_params_removes_case_variants() {
    let variants = ["api_key", "API_KEY", "Api_Key", "aPi_kEy"];
    let mut rng = Rng::new(0x300C);
    for _ in 0..CASES {
        let k = *rng.choose(&variants);
        let secret = format!("cv_{}", rng.ascii_alnum(12, 20));
        let url = format!("https://api.example.com/v1?{k}={secret}&keep=yes");
        let out = strip_query_params(&url, &["api_key"]).expect("valid url");
        assert!(!out.contains(&secret));
        assert!(out.contains("keep=yes"));
    }
}

#[test]
fn strip_query_params_preserves_non_secret_params() {
    let url = "https://api.example.com/v1?alpha=1&secret=HIDE&beta=two&gamma=3";
    let out = strip_query_params(url, &["secret"]).expect("valid url");
    assert_eq!(out, "https://api.example.com/v1?alpha=1&beta=two&gamma=3");
}

#[test]
fn strip_query_params_sole_param_leaves_no_trailing_question_mark() {
    let url = "https://api.example.com/v1?token=ONLYSECRET";
    let out = strip_query_params(url, &["token"]).expect("valid url");
    assert_eq!(out, "https://api.example.com/v1");
    assert!(!out.contains('?'));
}

#[test]
fn strip_query_params_empty_param_list_returns_original() {
    let url = "https://api.example.com/v1?a=1&b=2";
    assert_eq!(strip_query_params(url, &[]).as_deref(), Some(url));
}

#[test]
fn strip_query_params_invalid_url_returns_none() {
    assert_eq!(strip_query_params("not a url", &["key"]), None);
    assert_eq!(strip_query_params("", &["key"]), None);
}

// ===========================================================================
// 4. credential_file_stem & validate_source_id (16 tests)
// ===========================================================================

#[test]
fn validate_source_id_accepts_all_single_valid_chars() {
    for c in ('a'..='z').chain('0'..='9') {
        let s = c.to_string();
        assert_eq!(validate_source_id(&s).map_err(|e| e.to_string()), Ok(s));
    }
}

#[test]
fn validate_source_id_accepts_valid_random_ids_len_1_to_64() {
    let mut rng = Rng::new(0x4002);
    for _ in 0..CASES {
        let id = rng.valid_source_id(1, MAX_SOURCE_ID_LEN);
        assert_eq!(validate_source_id(&id).map_err(|e| e.to_string()), Ok(id));
    }
}

#[test]
fn validate_source_id_normalizes_uppercase_to_lowercase() {
    let mut rng = Rng::new(0x4003);
    for _ in 0..CASES {
        let lower = rng.valid_source_id(1, 32);
        let upper = lower.to_ascii_uppercase();
        assert_eq!(
            validate_source_id(&upper).map_err(|e| e.to_string()),
            Ok(lower)
        );
    }
}

#[test]
fn validate_source_id_accepts_max_len_64() {
    let id = format!("a{}", "b".repeat(MAX_SOURCE_ID_LEN - 1));
    assert_eq!(id.len(), MAX_SOURCE_ID_LEN);
    assert!(validate_source_id(&id).is_ok());
}

#[test]
fn validate_source_id_rejects_len_65_and_longer() {
    for extra in [1usize, 2, 10, 64, 512] {
        let id = "a".repeat(MAX_SOURCE_ID_LEN + extra);
        assert!(
            validate_source_id(&id).is_err(),
            "len {} must fail",
            id.len()
        );
    }
}

#[test]
fn validate_source_id_rejects_empty_and_whitespace() {
    for bad in ["", " ", "\t", "\n", "   \r\n  "] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn validate_source_id_rejects_leading_hyphen_or_underscore() {
    for bad in ["-abc", "_abc", "-", "_", "--a", "__a"] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn validate_source_id_rejects_slashes_and_backslashes() {
    for bad in ["a/b", "a\\b", "/etc/passwd", "C:\\win", "src/1", "src\\1"] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn validate_source_id_rejects_colon_and_nul() {
    for bad in ["source:foo", "a:b", "a\0b", "\0", "foo\0"] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn validate_source_id_rejects_dot_dot_traversal() {
    for bad in ["..", "../foo", "foo/../bar", "a..b", ".", "foo.bar"] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn validate_source_id_rejects_special_punctuation_and_unicode() {
    for bad in [
        "a b",
        "a@b",
        "a#b",
        "a$b",
        "a%b",
        "a&b",
        "a*b",
        "a!b",
        "a?b",
        "café",
        "日本語",
        "🦀",
    ] {
        assert!(validate_source_id(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn credential_file_stem_never_contains_slash_or_backslash() {
    let mut rng = Rng::new(0x400C);
    for _ in 0..CASES {
        let id = rng.valid_source_id(1, 48);
        let stem = credential_file_stem(&format!("source:{id}"));
        assert!(!stem.contains('/'));
        assert!(!stem.contains('\\'));
    }
}

#[test]
fn credential_file_stem_never_contains_colon() {
    let mut rng = Rng::new(0x400D);
    for _ in 0..CASES {
        let id = rng.valid_source_id(1, 48);
        let stem = credential_file_stem(&format!("source:{id}"));
        assert!(!stem.contains(':'), "colon leaked in {stem:?}");
    }
}

#[test]
fn credential_file_stem_never_contains_dot_dot_or_nul() {
    let mut rng = Rng::new(0x400E);
    for _ in 0..CASES {
        let id = rng.valid_source_id(1, 48);
        let stem = credential_file_stem(&format!("source:{id}"));
        assert!(!stem.contains(".."));
        assert!(!stem.contains('\0'));
    }
}

#[test]
fn credential_file_stem_maps_source_prefix_to_double_underscore() {
    let mut rng = Rng::new(0x400F);
    for _ in 0..CASES {
        let id = rng.valid_source_id(1, 48);
        assert_eq!(
            credential_file_stem(&format!("source:{id}")),
            format!("source__{id}")
        );
    }
}

#[test]
fn credential_file_stem_preserves_valid_social_slugs() {
    for slug in ["x", "instagram", "linkedin", "facebook", "tiktok"] {
        assert_eq!(credential_file_stem(slug), slug);
    }
}

// ===========================================================================
// 5. clean_input, detect_input, extract_multi_token_hints, damerau_levenshtein (16 tests)
// ===========================================================================

#[test]
fn clean_input_never_panics_on_arbitrary_utf8() {
    let mut rng = Rng::new(0x5001);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(80);
        let _ = clean_input(&s);
    }
}

#[test]
fn clean_input_never_panics_on_emojis_and_zwj_sequences() {
    let samples = [
        "👨‍👩‍👧‍👦",
        "🦀🔥🚀✨🎉",
        "flag 🇺🇸🇯🇵🇬🇧 test",
        "\"🦀 rust 🦀\"",
        "https://example.com/🦀?q=🔥",
    ];
    for s in samples {
        let _ = clean_input(s);
    }
}

#[test]
fn clean_input_never_panics_on_zero_width_and_bidi_chars() {
    let mut rng = Rng::new(0x5003);
    const INVIS: &[char] = &[
        '\u{00AD}', '\u{061C}', '\u{180E}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{200E}',
        '\u{200F}', '\u{202A}', '\u{202E}', '\u{2060}', '\u{FEFF}',
    ];
    for _ in 0..CASES {
        let mut s = String::new();
        for _ in 0..40 {
            if rng.bool() {
                s.push(*rng.choose(INVIS));
            } else {
                s.push('a');
            }
        }
        let cleaned = clean_input(&s);
        assert!(!cleaned.contains('\u{200B}'));
        assert!(!cleaned.contains('\u{FEFF}'));
    }
}

#[test]
fn clean_input_never_panics_on_very_long_inputs() {
    for len in [1_000usize, 5_000, 20_000] {
        let s = "a ".repeat(len);
        let _ = clean_input(&s);
    }
    let long_url = format!("https://example.com/{}", "x".repeat(8_000));
    let _ = clean_input(&long_url);
}

#[test]
fn clean_input_never_panics_on_repeated_punctuation() {
    for p in [
        ".", "..", "...", ",,,", "!!!", "???", ")))", ")))...", "///", "\\\\\\",
    ] {
        let _ = clean_input(p);
        let _ = clean_input(&format!("hello {p}"));
        let _ = clean_input(&format!("https://example.com/{p}"));
    }
}

#[test]
fn detect_input_never_panics_on_arbitrary_utf8() {
    let mut rng = Rng::new(0x5006);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(64);
        let _ = detect_input(&s);
    }
}

#[test]
fn detect_input_never_panics_on_emojis_and_zero_width() {
    for s in [
        "\u{FEFF}@🦀",
        "\u{200B}https://example.com/🦀",
        "\u{202E}owner/repo\u{200D}",
        "\u{2060}serde@1.0.0",
        "\u{00AD}10.1145/1234567",
    ] {
        let _ = detect_input(s);
    }
}

#[test]
fn detect_input_never_panics_on_very_long_inputs() {
    let long_kw = "rust ".repeat(4_000);
    let _ = detect_input(&long_kw);
    let long_handle = format!("@{}", "h".repeat(4_000));
    let _ = detect_input(&long_handle);
    let long_url = format!("https://example.com/{}", "p".repeat(4_000));
    let _ = detect_input(&long_url);
}

#[test]
fn detect_input_never_panics_on_repeated_punctuation_and_schemes() {
    for s in [
        "://",
        "http://",
        "https://",
        "file:///",
        "@@@",
        "////",
        "\\\\\\\\",
        "10./",
        "owner///repo",
        "a@b@c@d",
    ] {
        let _ = detect_input(s);
    }
}

#[test]
fn extract_multi_token_hints_never_panics_on_arbitrary_utf8() {
    let mut rng = Rng::new(0x500A);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(90);
        let _ = extract_multi_token_hints(&s);
    }
}

#[test]
fn extract_multi_token_hints_never_panics_on_very_long_and_punctuated() {
    let s = "from hn last week https://example.com/a @user owner/repo ".repeat(80);
    let hints = extract_multi_token_hints(&s);
    assert!(!hints.source_hints.is_empty());
    let punct = ".,;!?()[]{} ".repeat(200);
    let _ = extract_multi_token_hints(&punct);
}

#[test]
fn damerau_levenshtein_identity_zero() {
    let mut rng = Rng::new(0x500C);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(32);
        assert_eq!(damerau_levenshtein(&s, &s), 0, "d(a,a) != 0 for {s:?}");
    }
}

#[test]
fn damerau_levenshtein_symmetry() {
    let mut rng = Rng::new(0x500D);
    for _ in 0..CASES {
        let a = rng.adversarial_utf8(24);
        let b = rng.adversarial_utf8(24);
        assert_eq!(
            damerau_levenshtein(&a, &b),
            damerau_levenshtein(&b, &a),
            "symmetry failed for {a:?}, {b:?}"
        );
    }
}

#[test]
fn damerau_levenshtein_empty_string_equals_char_len() {
    let mut rng = Rng::new(0x500E);
    for _ in 0..CASES {
        let s = rng.adversarial_utf8(32);
        let clen = s.chars().count();
        assert_eq!(damerau_levenshtein("", &s), clen);
        assert_eq!(damerau_levenshtein(&s, ""), clen);
    }
}

#[test]
fn damerau_levenshtein_adjacent_transposition_is_one() {
    assert_eq!(damerau_levenshtein("ab", "ba"), 1);
    assert_eq!(damerau_levenshtein("search", "saerch"), 1);
    assert_eq!(damerau_levenshtein("limit", "limti"), 1);
    assert_eq!(damerau_levenshtein("rust", "rsut"), 1);
}

#[test]
fn damerau_levenshtein_upper_bound_max_len() {
    let mut rng = Rng::new(0x5010);
    for _ in 0..CASES {
        let a = rng.adversarial_utf8(24);
        let b = rng.adversarial_utf8(24);
        let upper = a.chars().count().max(b.chars().count());
        assert!(damerau_levenshtein(&a, &b) <= upper);
    }
}

// ===========================================================================
// 6. custom_source_cache_fingerprint & PageCacheKey::for_custom_source (16 tests)
// ===========================================================================

#[test]
fn fingerprint_is_deterministic_across_calls() {
    let spec = sample_spec();
    let fp1 = custom_source_cache_fingerprint(&spec, Some("abcd1234"));
    let fp2 = custom_source_cache_fingerprint(&spec, Some("abcd1234"));
    assert_eq!(fp1, fp2);
}

#[test]
fn fingerprint_is_64_char_lowercase_hex() {
    let spec = sample_spec();
    assert!(is_lowercase_hex_64(&custom_source_cache_fingerprint(
        &spec, None
    )));
    assert!(is_lowercase_hex_64(&custom_source_cache_fingerprint(
        &spec,
        Some("deadbeef")
    )));
}

#[test]
fn fingerprint_never_leaks_raw_secret_or_cred_hash() {
    let mut rng = Rng::new(0x6003);
    let spec = sample_spec();
    for _ in 0..CASES {
        let secret = format!("sk_live_{}", rng.ascii_alnum(16, 28));
        let fp = custom_source_cache_fingerprint(&spec, Some(&secret));
        assert!(!fp.contains(&secret));
    }
}

#[test]
fn fingerprint_varies_when_auth_mode_changes() {
    let modes = [
        CustomSourceAuthMode::None,
        CustomSourceAuthMode::Bearer,
        CustomSourceAuthMode::Header,
        CustomSourceAuthMode::Basic,
        CustomSourceAuthMode::QueryParam,
        CustomSourceAuthMode::Cookie,
    ];
    let mut fps = Vec::new();
    for mode in modes {
        let mut spec = sample_spec();
        spec.auth = mode;
        fps.push(custom_source_cache_fingerprint(&spec, Some("h1")));
    }
    for i in 0..fps.len() {
        for j in (i + 1)..fps.len() {
            assert_ne!(
                fps[i], fps[j],
                "collision between {:?} and {:?}",
                modes[i], modes[j]
            );
        }
    }
}

#[test]
fn fingerprint_varies_when_format_changes() {
    let fmts = [
        CustomSourceFormat::Auto,
        CustomSourceFormat::Json,
        CustomSourceFormat::Rss,
        CustomSourceFormat::Atom,
        CustomSourceFormat::Html,
        CustomSourceFormat::Text,
    ];
    let mut fps = Vec::new();
    for fmt in fmts {
        let mut spec = sample_spec();
        spec.format = fmt;
        fps.push(custom_source_cache_fingerprint(&spec, Some("h1")));
    }
    for i in 0..fps.len() {
        for j in (i + 1)..fps.len() {
            assert_ne!(fps[i], fps[j]);
        }
    }
}

#[test]
fn fingerprint_varies_when_jq_filter_changes() {
    let mut s1 = sample_spec();
    s1.jq = Some(".items[]".to_string());
    let mut s2 = sample_spec();
    s2.jq = Some(".results[]".to_string());
    assert_ne!(
        custom_source_cache_fingerprint(&s1, Some("h1")),
        custom_source_cache_fingerprint(&s2, Some("h1"))
    );
}

#[test]
fn fingerprint_varies_when_css_selector_changes() {
    let mut s1 = sample_spec();
    s1.css_selector = Some("article a".to_string());
    let mut s2 = sample_spec();
    s2.css_selector = Some("main h2".to_string());
    assert_ne!(
        custom_source_cache_fingerprint(&s1, Some("h1")),
        custom_source_cache_fingerprint(&s2, Some("h1"))
    );
}

#[test]
fn fingerprint_varies_when_method_changes() {
    let mut s1 = sample_spec();
    s1.method = CustomSourceMethod::Get;
    let mut s2 = sample_spec();
    s2.method = CustomSourceMethod::Post;
    assert_ne!(
        custom_source_cache_fingerprint(&s1, Some("h1")),
        custom_source_cache_fingerprint(&s2, Some("h1"))
    );
}

#[test]
fn fingerprint_varies_when_cred_hash_changes() {
    let spec = sample_spec();
    let fp_none = custom_source_cache_fingerprint(&spec, None);
    let fp_a = custom_source_cache_fingerprint(&spec, Some("aaaa1111"));
    let fp_b = custom_source_cache_fingerprint(&spec, Some("bbbb2222"));
    assert_ne!(fp_none, fp_a);
    assert_ne!(fp_a, fp_b);
}

#[test]
fn fingerprint_varies_when_header_or_param_name_changes() {
    let mut s1 = sample_spec();
    s1.header_name = Some("X-One".to_string());
    let mut s2 = sample_spec();
    s2.header_name = Some("X-Two".to_string());
    assert_ne!(
        custom_source_cache_fingerprint(&s1, Some("h1")),
        custom_source_cache_fingerprint(&s2, Some("h1"))
    );

    let mut s3 = sample_spec();
    s3.param_name = Some("key".to_string());
    let mut s4 = sample_spec();
    s4.param_name = Some("token".to_string());
    assert_ne!(
        custom_source_cache_fingerprint(&s3, Some("h1")),
        custom_source_cache_fingerprint(&s4, Some("h1"))
    );
}

#[test]
fn page_cache_key_for_custom_source_is_deterministic() {
    let k1 = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp_alpha",
        ExtractFormat::Markdown,
        Some(".items[]"),
    );
    let k2 = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp_alpha",
        ExtractFormat::Markdown,
        Some(".items[]"),
    );
    assert_eq!(k1, k2);
}

#[test]
fn page_cache_key_for_custom_source_never_leaks_raw_secret() {
    let mut rng = Rng::new(0x600C);
    for _ in 0..CASES {
        let secret = format!("bearer_raw_{}", rng.ascii_alnum(16, 24));
        let key = PageCacheKey::for_custom_source(
            "https://api.example.com/v1",
            &secret,
            ExtractFormat::Text,
            Some(".data[]"),
        );
        assert!(!key.url.contains(&secret));
    }
}

#[test]
fn page_cache_key_for_custom_source_varies_on_auth_fingerprint() {
    let k1 = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp_user_a",
        ExtractFormat::Markdown,
        None,
    );
    let k2 = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp_user_b",
        ExtractFormat::Markdown,
        None,
    );
    assert_ne!(k1, k2);
}

#[test]
fn page_cache_key_for_custom_source_varies_on_format() {
    let k_md = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Markdown,
        None,
    );
    let k_txt = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Text,
        None,
    );
    let k_html = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Html,
        None,
    );
    assert_ne!(k_md, k_txt);
    assert_ne!(k_txt, k_html);
    assert_ne!(k_md, k_html);
}

#[test]
fn page_cache_key_for_custom_source_varies_on_filter() {
    let k_none = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Markdown,
        None,
    );
    let k_a = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Markdown,
        Some(".a"),
    );
    let k_b = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Markdown,
        Some(".b"),
    );
    assert_ne!(k_none, k_a);
    assert_ne!(k_a, k_b);
}

#[test]
fn page_cache_key_for_custom_source_varies_on_url() {
    let k1 = PageCacheKey::for_custom_source(
        "https://api.example.com/v1",
        "fp",
        ExtractFormat::Markdown,
        None,
    );
    let k2 = PageCacheKey::for_custom_source(
        "https://api.example.com/v2",
        "fp",
        ExtractFormat::Markdown,
        None,
    );
    assert_ne!(k1, k2);
}

// ===========================================================================
// 7. encode_base64 (16 tests)
// ===========================================================================

#[test]
fn encode_base64_exact_rfc4648_length_0_to_256() {
    let mut rng = Rng::new(0x7001);
    for len in 0..=256 {
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        let expected_len = len.div_ceil(3) * 4;
        assert_eq!(enc.len(), expected_len, "wrong base64 len for n={len}");
    }
}

#[test]
fn encode_base64_valid_alphabet_only_0_to_256() {
    let mut rng = Rng::new(0x7002);
    for len in 0..=256 {
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        for &b in enc.as_bytes() {
            assert!(
                b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='),
                "invalid base64 byte {b} for n={len}"
            );
        }
    }
}

#[test]
fn encode_base64_padding_rules_mod_3() {
    let mut rng = Rng::new(0x7003);
    for len in 1..=256 {
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        match len % 3 {
            0 => assert!(!enc.ends_with('=')),
            1 => assert!(enc.ends_with("==") && !enc.ends_with("===")),
            2 => assert!(enc.ends_with('=') && !enc.ends_with("==")),
            _ => unreachable!(),
        }
    }
}

#[test]
fn encode_base64_empty_input() {
    assert_eq!(encode_base64(b""), "");
}

#[test]
fn encode_base64_rfc4648_test_vectors() {
    assert_eq!(encode_base64(b""), "");
    assert_eq!(encode_base64(b"f"), "Zg==");
    assert_eq!(encode_base64(b"fo"), "Zm8=");
    assert_eq!(encode_base64(b"foo"), "Zm9v");
    assert_eq!(encode_base64(b"foob"), "Zm9vYg==");
    assert_eq!(encode_base64(b"fooba"), "Zm9vYmE=");
    assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
}

#[test]
fn encode_base64_single_byte_all_values() {
    for b in 0u8..=255 {
        let enc = encode_base64(&[b]);
        assert_eq!(enc.len(), 4);
        assert!(enc.ends_with("=="));
        assert_eq!(decode_base64(&enc), vec![b]);
    }
}

#[test]
fn encode_base64_two_byte_random_samples() {
    let mut rng = Rng::new(0x7007);
    for _ in 0..CASES {
        let data = rng.random_bytes(2);
        let enc = encode_base64(&data);
        assert_eq!(enc.len(), 4);
        assert!(enc.ends_with('=') && !enc.ends_with("=="));
        assert_eq!(decode_base64(&enc), data);
    }
}

#[test]
fn encode_base64_three_byte_no_padding() {
    let mut rng = Rng::new(0x7008);
    for _ in 0..CASES {
        let data = rng.random_bytes(3);
        let enc = encode_base64(&data);
        assert_eq!(enc.len(), 4);
        assert!(!enc.contains('='));
        assert_eq!(decode_base64(&enc), data);
    }
}

#[test]
fn encode_base64_all_zeros_lengths_0_to_64() {
    for len in 0..=64 {
        let data = vec![0u8; len];
        let enc = encode_base64(&data);
        assert_eq!(enc.len(), len.div_ceil(3) * 4);
        assert_eq!(decode_base64(&enc), data);
    }
}

#[test]
fn encode_base64_all_ff_lengths_0_to_64() {
    for len in 0..=64 {
        let data = vec![0xffu8; len];
        let enc = encode_base64(&data);
        assert_eq!(enc.len(), len.div_ceil(3) * 4);
        assert_eq!(decode_base64(&enc), data);
    }
}

#[test]
fn encode_base64_deterministic_across_calls() {
    let mut rng = Rng::new(0x700B);
    for _ in 0..CASES {
        let n = rng.range(65);
        let data = rng.random_bytes(n);
        assert_eq!(encode_base64(&data), encode_base64(&data));
    }
}

#[test]
fn encode_base64_never_contains_whitespace_or_newlines() {
    let mut rng = Rng::new(0x700C);
    for len in 0..=256 {
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        assert!(!enc.chars().any(char::is_whitespace));
    }
}

#[test]
fn encode_base64_prefix_determinism_on_full_3byte_blocks() {
    let mut rng = Rng::new(0x700D);
    for _ in 0..CASES {
        let blocks = 1 + rng.range(16);
        let prefix = rng.random_bytes(blocks * 3);
        let mut extended = prefix.clone();
        let extra_len = 1 + rng.range(20);
        extended.extend_from_slice(&rng.random_bytes(extra_len));
        assert!(encode_base64(&extended).starts_with(&encode_base64(&prefix)));
    }
}

#[test]
fn encode_base64_utf8_credentials_random_samples() {
    let mut rng = Rng::new(0x700E);
    for _ in 0..CASES {
        let cred = format!("{}:{}", rng.ascii_alnum(1, 16), rng.adversarial_utf8(24));
        let enc = encode_base64(cred.as_bytes());
        assert_eq!(decode_base64(&enc), cred.as_bytes());
    }
}

#[test]
fn encode_base64_round_trip_decode_0_to_256() {
    let mut rng = Rng::new(0x700F);
    for len in 0..=256 {
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        assert_eq!(decode_base64(&enc), data, "round-trip failed for n={len}");
    }
}

#[test]
fn encode_base64_binary_random_samples_round_trip() {
    let mut rng = Rng::new(0x7010);
    for _ in 0..CASES {
        let len = rng.range(129);
        let data = rng.random_bytes(len);
        let enc = encode_base64(&data);
        assert_eq!(decode_base64(&enc), data);
    }
}
