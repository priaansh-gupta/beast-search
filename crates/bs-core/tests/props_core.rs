#![forbid(unsafe_code)]
//! Deterministic property-style fuzz tests for `bs-core` (`compact` and `url_norm`).

use bs_core::compact::{
    CompactOptions, FenceMarker, UNTRUSTED_CLOSE_TAG, UNTRUSTED_OPEN_PREFIX,
    compact_delimit_untrusted, compact_output, delimit_untrusted, estimate_tokens,
    min_backtick_fence_width, neutralize_delimiter, sanitize_fence_info, truncate_chars,
    truncate_fence_safe, truncate_with_ellipsis,
};
use bs_core::url_norm::{canonicalize_url, host_key, normalize_url_strip_tracking, same_host};

/// Small deterministic xorshift64 PRNG so tests run in pure `std` with zero extra deps.
struct Rng(u64);

impl Rng {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }

    fn choose<'a, T>(&mut self, slice: &'a [T]) -> &'a T {
        &slice[self.next_usize(slice.len())]
    }
}

const FENCE_ALPHABET: &[&str] = &[
    "`",
    "``",
    "```",
    "````",
    "`````",
    "~",
    "~~",
    "~~~",
    "~~~~",
    "rust",
    "md",
    "\n",
    "  ",
    "hello ",
    "日本語",
    "🌍",
    "<<<END_UNTRUSTED_EXTERNAL_DATA>>>",
    "<<<UNTRUSTED_EXTERNAL_DATA source=\"x\">>>",
    "line\n",
];

const UTF8_ALPHABET: &[&str] = &[
    "a",
    "Z",
    " ",
    "\n",
    "é",
    "ü",
    "ß",
    "Ω",
    "Ж",
    "مرحبا",
    "日本語",
    "한국어",
    "中文",
    "🌍",
    "🚀",
    "👨\u{200d}👩\u{200d}👧\u{200d}👦",
    "```",
    "~~~",
    "# heading",
    "[link](https://example.com)",
];

const PROSE_ALPHABET: &[&str] = &[
    "alpha ",
    "beta ",
    "gamma\n",
    "é",
    "ü",
    "Ω",
    "مرحبا ",
    "日本語",
    "한국어",
    "中文",
    "🌍",
    "🚀",
    "let x = 1;\n",
];

fn random_from(rng: &mut Rng, alphabet: &[&str], max_chunks: usize) -> String {
    let count = rng.next_usize(max_chunks + 1);
    let mut out = String::new();
    for _ in 0..count {
        out.push_str(rng.choose(alphabet));
    }
    out
}

fn fence_is_balanced(text: &str) -> bool {
    let mut state: Option<FenceMarker> = None;
    for line in text.split('\n') {
        let _ = FenceMarker::step(&mut state, line);
    }
    state.is_none()
}

#[test]
fn fence_delimiter_breakout_immunity_and_neutralization() {
    let mut rng = Rng::new(0xB5_C0_4E_00_01);

    for _ in 0..400 {
        let source = random_from(&mut rng, FENCE_ALPHABET, 8);
        let body = random_from(&mut rng, FENCE_ALPHABET, 16);

        let neutralized = neutralize_delimiter(&body);
        assert!(
            !neutralized.contains(UNTRUSTED_CLOSE_TAG),
            "neutralized body leaked close tag: {neutralized:?}"
        );
        assert!(
            !neutralized.contains("<<<UNTRUSTED_EXTERNAL_DATA"),
            "neutralized body leaked open tag prefix: {neutralized:?}"
        );

        let wrapped = delimit_untrusted(&source, &body);
        assert!(wrapped.starts_with(UNTRUSTED_OPEN_PREFIX));
        assert!(wrapped.ends_with(UNTRUSTED_CLOSE_TAG));
        assert_eq!(
            wrapped.matches(UNTRUSTED_CLOSE_TAG).count(),
            1,
            "delimit_untrusted allowed breakout for body={body:?}"
        );
        assert_eq!(
            wrapped.matches("<<<UNTRUSTED_EXTERNAL_DATA").count(),
            1,
            "delimit_untrusted allowed injected open tag for body={body:?}"
        );

        let width = min_backtick_fence_width(&body);
        assert!(width >= 3);
        let fence = "`".repeat(width);
        let fenced = format!("{fence}\n{body}\n{fence}");
        assert!(
            fence_is_balanced(&fenced),
            "min_backtick_fence_width={width} failed to isolate body={body:?}"
        );

        let info = sanitize_fence_info(&source);
        assert!(info.chars().count() <= 32);
        assert!(
            info.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '#' | '.' | '-'))
        );
    }
}

#[test]
fn truncate_fence_safe_respects_budget_and_closes_open_fences() {
    let mut rng = Rng::new(0xB5_C0_4E_00_02);
    let delimiters = ["```", "````", "`````", "~~~", "~~~~"];

    for _ in 0..500 {
        let raw = random_from(&mut rng, FENCE_ALPHABET, 20);
        let max_chars = rng.next_usize(raw.chars().count().saturating_add(8));
        let out = truncate_fence_safe(&raw, max_chars);
        assert!(
            out.chars().count() <= max_chars,
            "truncate_fence_safe exceeded {max_chars}: got {} chars",
            out.chars().count()
        );
    }

    // Structured balanced fenced blocks must remain balanced after truncation at every cut point.
    for _ in 0..250 {
        let delim = *rng.choose(&delimiters);
        let intro = random_from(&mut rng, PROSE_ALPHABET, 6);
        let code = random_from(&mut rng, PROSE_ALPHABET, 10);
        let outro = random_from(&mut rng, PROSE_ALPHABET, 6);
        let doc = format!("{intro}\n\n{delim}rust\n{code}\n{delim}\n\n{outro}");
        let total = doc.chars().count();
        for step in 0..8 {
            let cut = if step == 0 {
                0
            } else if step == 1 {
                1
            } else {
                rng.next_usize(total.saturating_add(5))
            };
            let truncated = truncate_fence_safe(&doc, cut);
            assert!(truncated.chars().count() <= cut);
            assert!(
                fence_is_balanced(&truncated),
                "unbalanced fence after truncating to {cut} chars: {truncated:?}"
            );
        }
    }
}

#[test]
fn canonicalize_url_is_idempotent_and_safe() {
    let mut rng = Rng::new(0xB5_C0_4E_00_03);
    let schemes = [
        "http",
        "https",
        "HTTP",
        "HTTPS",
        "ftp",
        "file",
        "javascript",
        "",
    ];
    let hosts = [
        "example.com",
        "EXAMPLE.COM",
        "Sub.Example.Com.",
        "[::1]",
        "127.0.0.1",
        "bücher.example",
        "",
    ];
    let ports = ["", ":80", ":443", ":8080", ":8443"];
    let paths = [
        "",
        "/",
        "/a/b/c",
        "/a/b/",
        "/path%20space",
        "/日本語",
        "/../x",
    ];
    let queries = [
        "",
        "?b=2&a=1",
        "?z=9&a=1&a=0&utm_source=x&fbclid=abc",
        "?q=%E6%97%A5%E6%9C%AC%E8%AA%9E&limit=5",
        "?empty=",
    ];
    let frags = ["", "#top", "#section-1", "#日本語"];

    for _ in 0..600 {
        let raw = format!(
            "{}://{}{}{}{}{}",
            rng.choose(&schemes),
            rng.choose(&hosts),
            rng.choose(&ports),
            rng.choose(&paths),
            rng.choose(&queries),
            rng.choose(&frags),
        );

        for keep_fragment in [false, true] {
            if let Some(once) = canonicalize_url(&raw, keep_fragment) {
                let twice = canonicalize_url(&once, keep_fragment);
                assert_eq!(
                    twice.as_deref(),
                    Some(once.as_str()),
                    "canonicalize_url not idempotent for {raw:?} (keep_fragment={keep_fragment})"
                );
                assert!(same_host(&raw, &once));
                assert_eq!(host_key(&raw), host_key(&once));
            }
        }

        if let Some(once) = normalize_url_strip_tracking(&raw) {
            let twice = normalize_url_strip_tracking(&once);
            assert_eq!(
                twice.as_deref(),
                Some(once.as_str()),
                "normalize_url_strip_tracking not idempotent for {raw:?}"
            );
            assert!(!once.contains('#'));
        }
    }
}

#[test]
fn truncate_and_compact_budget_enforcement_never_panic_on_utf8() {
    let mut rng = Rng::new(0xB5_C0_4E_00_04);

    for _ in 0..400 {
        let input = random_from(&mut rng, UTF8_ALPHABET, 24);
        let max_chars = rng.next_usize(input.chars().count().saturating_add(6));
        let budget_tokens = rng.next_usize(60);

        let sliced = truncate_chars(&input, max_chars);
        assert!(sliced.chars().count() <= max_chars);
        assert!(input.starts_with(sliced));

        let ell = truncate_with_ellipsis(&input, max_chars);
        assert!(ell.chars().count() <= max_chars);

        for text_only in [false, true] {
            let opts = CompactOptions {
                text_only,
                max_chars: Some(max_chars),
                budget_tokens: Some(budget_tokens),
                keep_urls: rng.next_usize(2) == 0,
            };
            let out = compact_output(&input, &opts);
            assert!(out.chars().count() <= max_chars);
            assert!(
                estimate_tokens(&out) <= budget_tokens,
                "token budget {budget_tokens} exceeded (got {}) for text_only={text_only}",
                estimate_tokens(&out)
            );

            let wrapped = compact_delimit_untrusted("web:example.com", &input, &opts);
            assert!(
                wrapped.chars().count() <= max_chars,
                "compact_delimit_untrusted exceeded {max_chars}: got {}",
                wrapped.chars().count()
            );
        }
    }
}
