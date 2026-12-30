#![forbid(unsafe_code)]
//! Comprehensive deterministic self-healing matrix tests for `bs-cli` and `bs-mcp`.
//!
//! Zero live network, zero ignored tests. Covers:
//! 1. `clean_input`, `strip_trailing_punctuation`, `strip_invisible_and_controls`,
//!    `strip_surrounding_quotes`, `decode_double_encoded_url`, `normalize_path`
//! 2. `detect_input`, `extract_multi_token_hints`, `normalize_query`, `parse_window_at`
//! 3. `damerau_levenshtein`, `default_max_distance`, `suggest_subcommand`,
//!    `suggest_flag`, `subcommand_extra_flags`, `normalize::suggest_flag`
//! 4. `suggest_value_with_dynamic`, `format_invalid_value_hint`,
//!    `invalid_value_envelope_with_dynamic`
//! 5. `bs_mcp::McpServer` self-healing error envelopes (unknown actions, unknown arg
//!    keys, invalid enum values, invalid `source`/`sources` values)
//! 6. Real `bs_cli::Cli::try_parse_from` clap error recovery envelopes

use std::sync::Arc;

use async_trait::async_trait;
use bs_cli::Cli;
use bs_cli::input_heal::{
    DetectedInput, KNOWN_GLOBAL_FLAGS, KNOWN_SUBCOMMANDS, clean_input, damerau_levenshtein,
    decode_double_encoded_url, default_max_distance, detect_input, error_envelope_from_beast_error,
    error_envelope_from_clap_error, error_envelope_from_clap_error_for_args,
    extract_multi_token_hints, format_did_you_mean_flag, format_did_you_mean_subcommand,
    format_envelope, format_envelope_human, format_envelope_json, format_invalid_value_hint,
    invalid_value_envelope_with_dynamic, normalize_path, parse_window_at,
    strip_invisible_and_controls, strip_surrounding_quotes, strip_trailing_punctuation,
    subcommand_extra_flags, suggest_closest, suggest_flag, suggest_from_clap_error_with_flags,
    suggest_subcommand, suggest_value_with_dynamic, to_ioc_window, to_reddit_time,
};
use bs_cli::normalize::{
    format_cli_error_json, normalize_query, suggest_flag as norm_suggest_flag,
};
use bs_core::error::{BeastError, Result as BsResult};
use bs_core::error_envelope::ErrorEnvelope;
use bs_core::traits::{
    ExtractOptions, ExtractedPage, Extractor, FetchRequest, FetchResponse, Fetcher, SearchProvider,
    SearchResult,
};
use bs_mcp::{ActionPolicy, McpConfig, McpServer, McpServices};
use clap::Parser;
use clap::error::ErrorKind;
use serde_json::{Value, json};

// ---------------------------------------------------------------------------
// Offline mock MCP server helper
// ---------------------------------------------------------------------------

struct OfflineFetcher;

#[async_trait]
impl Fetcher for OfflineFetcher {
    async fn fetch(&self, req: FetchRequest) -> BsResult<FetchResponse> {
        Err(BeastError::Config(format!(
            "offline test fetcher refused live request: {}",
            req.url
        )))
    }
}

struct OfflineSearch;

#[async_trait]
impl SearchProvider for OfflineSearch {
    fn name(&self) -> &'static str {
        "offline-mock"
    }

    async fn search(&self, _query: &str, _limit: usize) -> BsResult<SearchResult> {
        Ok(SearchResult::default())
    }
}

struct OfflineExtractor;

impl Extractor for OfflineExtractor {
    fn extract_into(
        &self,
        _html: &[u8],
        opts: &ExtractOptions,
        _buf: &mut String,
    ) -> BsResult<ExtractedPage> {
        Ok(ExtractedPage {
            url: opts.base_url.clone(),
            title: String::new(),
            text: String::new(),
            link_count: 0,
        })
    }
}

fn make_offline_mcp_server() -> McpServer {
    let services = McpServices {
        fetcher: Arc::new(OfflineFetcher),
        search: Arc::new(OfflineSearch),
        extractor: Arc::new(OfflineExtractor),
        challenge_solver: None,
        cdp_bridge: None,
    };
    McpServer::with_policy(services, McpConfig::default(), ActionPolicy::default())
}

fn call_mcp_tool(name: &str, arguments: Value) -> Value {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    let server = make_offline_mcp_server();
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments
        }
    });
    let out = rt.block_on(server.handle_value(req)).expect("mcp response");
    out.payload
}

// ===========================================================================
// 1. clean_input & hygiene matrix (~100 tests)
// ===========================================================================

macro_rules! clean_input_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(clean_input($input), $expected);
            }
        )*
    };
}

clean_input_cases! {
    clean_empty => "" => "",
    clean_spaces_only => "     " => "",
    clean_tabs_newlines_only => "\t\n\r  \t" => "",
    clean_plain_keyword => "rust async runtime" => "rust async runtime",
    clean_plain_question_preserved => "what is rust?" => "what is rust?",
    clean_plain_exclamation_preserved => "hello world!" => "hello world!",
    clean_dot_path_preserved => "." => ".",
    clean_double_dot_path_preserved => ".." => "..",
    clean_url_trailing_period => "https://example.com/page." => "https://example.com/page",
    clean_url_trailing_comma => "https://example.com/page," => "https://example.com/page",
    clean_url_trailing_semicolon => "https://example.com/page;" => "https://example.com/page",
    clean_url_trailing_bang => "https://example.com/page!" => "https://example.com/page",
    clean_url_trailing_question => "https://example.com/page?" => "https://example.com/page",
    clean_url_trailing_close_paren => "https://example.com/page)" => "https://example.com/page",
    clean_url_trailing_close_bracket => "https://example.com/page]" => "https://example.com/page",
    clean_url_trailing_close_brace => "https://example.com/page}" => "https://example.com/page",
    clean_url_trailing_angle_bracket => "https://example.com/page>" => "https://example.com/page",
    clean_url_trailing_cjk_period => "https://example.com/page\u{3002}" => "https://example.com/page",
    clean_url_trailing_cjk_comma => "https://example.com/page\u{FF0C}" => "https://example.com/page",
    clean_url_trailing_multi_punct => "https://example.com/page),;!?" => "https://example.com/page",
    clean_url_trailing_ellipsis_double_dot => "https://example.com/page.." => "https://example.com/page..",
    clean_url_balanced_parens_preserved => "https://en.wikipedia.org/wiki/Rust_(programming_language)" => "https://en.wikipedia.org/wiki/Rust_(programming_language)",
    clean_url_balanced_parens_plus_period => "https://en.wikipedia.org/wiki/Rust_(programming_language)." => "https://en.wikipedia.org/wiki/Rust_(programming_language)",
    clean_url_balanced_parens_plus_extra_close => "https://en.wikipedia.org/wiki/Rust_(programming_language)))" => "https://en.wikipedia.org/wiki/Rust_(programming_language)",
    clean_url_balanced_parens_nested => "https://example.com/a_(b_(c))." => "https://example.com/a_(b_(c))",
    clean_url_ws_before_period => "https://example.com/a ." => "https://example.com/a",
    clean_url_ws_before_comma => "https://example.com/a ," => "https://example.com/a",
    clean_url_ws_before_paren => "https://example.com/a )" => "https://example.com/a",
    clean_url_ws_before_bracket => "https://example.com/a ]" => "https://example.com/a",
    clean_url_straight_double_quotes => "\"https://example.com/a\"" => "https://example.com/a",
    clean_url_straight_single_quotes => "'https://example.com/a'" => "https://example.com/a",
    clean_url_backtick_quotes => "`https://example.com/a`" => "https://example.com/a",
    clean_url_curly_double_quotes => "\u{201C}https://example.com/a\u{201D}" => "https://example.com/a",
    clean_url_curly_single_quotes => "\u{2018}https://example.com/a\u{2019}" => "https://example.com/a",
    clean_url_guillemet_quotes => "\u{00AB}https://example.com/a\u{00BB}" => "https://example.com/a",
    clean_url_nested_quotes_and_punct => "'\"https://example.com/a),\"'" => "https://example.com/a",
    clean_url_double_encoded_https => "https%253A%252F%252Fexample.com%252Ffoo" => "https://example.com/foo",
    clean_url_single_encoded_https => "https%3A%2F%2Fdocs.rs%2Fserde" => "https://docs.rs/serde",
    clean_url_double_encoded_http => "http%253A%252F%252Fexample.org%252Fbar" => "http://example.org/bar",
    clean_url_single_encoded_http => "http%3A%2F%2Fexample.org%2Fbar" => "http://example.org/bar",
    clean_url_double_encoded_query_space => "https://example.com/search?q=a%2520b" => "https://example.com/search?q=a%20b",
    clean_url_with_zwsp => "\u{200B}https://example.com/a\u{200B}" => "https://example.com/a",
    clean_url_with_bom => "\u{FEFF}https://example.com/a" => "https://example.com/a",
    clean_url_with_bidi_override => "\u{202E}https://example.com/a\u{202C}" => "https://example.com/a",
    clean_domain_trailing_period => "docs.rs." => "docs.rs",
    clean_domain_trailing_comma => "docs.rs/tokio," => "docs.rs/tokio",
    clean_domain_trailing_semicolon => "example.com;" => "example.com",
    clean_domain_trailing_bang => "example.com!" => "example.com",
    clean_domain_trailing_question => "example.com?" => "example.com",
    clean_handle_trailing_comma => "@rustlang," => "@rustlang",
    clean_handle_trailing_period => "@rustlang." => "@rustlang",
    clean_handle_trailing_paren => "@rustlang)" => "@rustlang",
    clean_handle_quoted => "\"@rustlang\"" => "@rustlang",
    clean_repo_trailing_punct => "rust-lang/rust!," => "rust-lang/rust",
    clean_repo_quoted => "`tokio-rs/tokio`" => "tokio-rs/tokio",
    clean_cjk_query => "\u{65E5}\u{672C}\u{8A9E} \u{691C}\u{7D22}" => "\u{65E5}\u{672C}\u{8A9E} \u{691C}\u{7D22}",
    clean_rtl_arabic_query => "\u{0627}\u{0644}\u{0628}\u{062D}\u{062B} \u{0639}\u{0646} rust" => "\u{0627}\u{0644}\u{0628}\u{062D}\u{062B} \u{0639}\u{0646} rust",
    clean_rtl_hebrew_query => "\u{05D7}\u{05D9}\u{05E4}\u{05D5}\u{05E9} \u{05D1}\u{05E8}\u{05E1}\u{05D8}" => "\u{05D7}\u{05D9}\u{05E4}\u{05D5}\u{05E9} \u{05D1}\u{05E8}\u{05E1}\u{05D8}",
    clean_emoji_query => "rust \u{1F980} web \u{1F50D}" => "rust \u{1F980} web \u{1F50D}",
    clean_invisible_soft_hyphen => "re\u{00AD}search" => "research",
    clean_invisible_zwnj_zwj => "a\u{200C}b\u{200D}c" => "abc",
    clean_invisible_word_joiner => "foo\u{2060}bar" => "foobar",
    clean_invisible_arabic_letter_mark => "a\u{061C}b" => "ab",
    clean_invisible_mongolian_vowel => "a\u{180E}b" => "ab",
    clean_invisible_interlinear => "a\u{FFF9}b\u{FFFB}c" => "abc",
    clean_control_bell_nul => "rust\u{0007}\u{0000}cli" => "rustcli",
    clean_nbsp_collapsing => "rust\u{00A0}\u{00A0}async\u{2003}io" => "rust async io",
    clean_sentence_with_domain_and_comma => "check docs.rs/tokio, please!" => "check docs.rs/tokio, please",
    clean_sentence_with_handle_and_period => "follow @rustlang today." => "follow @rustlang today",
    clean_sentence_with_repo_and_cjk_period => "see rust-lang/rust\u{3002}" => "see rust-lang/rust",
    clean_detached_punct_on_prose => "rust async ." => "rust async",
    clean_detached_punct_multi => "rust async !!" => "rust async",
    clean_detached_punct_paren => "rust async )" => "rust async",
    clean_detached_punct_bracket => "rust async ]" => "rust async",
}

macro_rules! strip_punct_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(strip_trailing_punctuation($input), $expected);
            }
        )*
    };
}

strip_punct_cases! {
    sp_empty => "" => "",
    sp_dot => "." => ".",
    sp_double_dot => ".." => "..",
    sp_trailing_dot => "foo." => "foo",
    sp_trailing_comma => "foo," => "foo",
    sp_trailing_semi => "foo;" => "foo",
    sp_trailing_bang => "foo!" => "foo",
    sp_trailing_question => "foo?" => "foo",
    sp_trailing_gt => "foo>" => "foo",
    sp_trailing_brace => "foo}" => "foo",
    sp_trailing_bracket => "foo]" => "foo",
    sp_trailing_cjk_dot => "foo\u{3002}" => "foo",
    sp_trailing_cjk_comma => "foo\u{FF0C}" => "foo",
    sp_unmatched_paren => "foo)" => "foo",
    sp_matched_paren => "foo(bar)" => "foo(bar)",
    sp_colon_preserved => "https://example.com:" => "https://example.com:",
}

macro_rules! strip_quotes_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(strip_surrounding_quotes($input), $expected);
            }
        )*
    };
}

strip_quotes_cases! {
    sq_none => "hello" => "hello",
    sq_double => "\"hello\"" => "hello",
    sq_single => "'hello'" => "hello",
    sq_backtick => "`hello`" => "hello",
    sq_curly_double => "\u{201C}hello\u{201D}" => "hello",
    sq_curly_single => "\u{2018}hello\u{2019}" => "hello",
    sq_guillemet => "\u{00AB}hello\u{00BB}" => "hello",
    sq_mismatched => "\"hello'" => "\"hello'",
    sq_nested_three_layers => "`'\"inner\"'`" => "inner",
    sq_inner_spaces => "\"  spaced  \"" => "spaced",
}

#[test]
fn strip_invisible_and_controls_handles_mixed_script() {
    assert_eq!(
        strip_invisible_and_controls("  \u{200B}rust\u{202E}\u{00A0}\u{00A0}async\u{0007}  "),
        "rust async"
    );
    assert_eq!(strip_invisible_and_controls("\u{FEFF}\u{2060}\u{00AD}"), "");
    assert_eq!(
        strip_invisible_and_controls("alpha\t\tbeta\n\ngamma"),
        "alpha beta gamma"
    );
}

#[test]
fn decode_double_encoded_url_edge_cases() {
    assert_eq!(
        decode_double_encoded_url("https%253A%252F%252Fa.b%252Fc"),
        "https://a.b/c"
    );
    assert_eq!(
        decode_double_encoded_url("file%3A%2F%2F%2Ftmp%2Fa.txt"),
        "file:///tmp/a.txt"
    );
    assert_eq!(
        decode_double_encoded_url("plain text %25 not url"),
        "plain text %25 not url"
    );
    assert_eq!(
        decode_double_encoded_url("https://example.com/ok?x=1"),
        "https://example.com/ok?x=1"
    );
}

macro_rules! normalize_path_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_path($input), $expected);
            }
        )*
    };
}

normalize_path_cases! {
    np_windows_nested => r"C:\Users\dev\\project\.\src\" => "C:/Users/dev/project/src",
    np_windows_root => r"C:\" => "C:/",
    np_posix_redundant => "/var//log/./app/" => "/var/log/app",
    np_posix_root => "///" => "/",
    np_file_uri_windows => "file:///C:/Users/dev/readme.md" => "C:/Users/dev/readme.md",
    np_file_uri_posix_space => "file:///tmp/test%20file.txt" => "/tmp/test file.txt",
    np_unc_path => r"\\server\share\dir" => "//server/share/dir",
    np_empty => "" => "",
    np_dot => "." => ".",
    np_relative => "./src/./lib.rs" => "./src/lib.rs",
    np_quoted_windows => "\"C:\\repo\\src\\main.rs\"" => "C:/repo/src/main.rs",
}

// ===========================================================================
// 2. detect_input, extract_multi_token_hints, normalize_query, parse_window (~105 tests)
// ===========================================================================

macro_rules! detect_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(detect_input($input), $expected);
            }
        )*
    };
}

detect_cases! {
    det_empty => "" => DetectedInput::Keyword(String::new()),
    det_whitespace => "   \t  " => DetectedInput::Keyword(String::new()),
    det_https_url => "https://example.com/a" => DetectedInput::Url("https://example.com/a".into()),
    det_http_url => "http://example.org/b" => DetectedInput::Url("http://example.org/b".into()),
    det_quoted_url_punct => "\"https://example.com/a).\"" => DetectedInput::Url("https://example.com/a".into()),
    det_double_encoded_url => "https%253A%252F%252Fexample.com/x" => DetectedInput::Url("https://example.com/x".into()),
    det_uppercase_scheme => "HTTPS://example.com/x" => DetectedInput::Url("HTTPS://example.com/x".into()),
    det_bare_domain_root => "docs.rs" => DetectedInput::BareDomain("docs.rs".into()),
    det_bare_domain_path => "docs.rs/tokio" => DetectedInput::BareDomain("docs.rs/tokio".into()),
    det_bare_domain_port => "example.com:8080/api" => DetectedInput::BareDomain("example.com:8080/api".into()),
    det_repo_slug => "rust-lang/rust" => DetectedInput::RepoSlug("rust-lang/rust".into()),
    det_repo_slug_punct => "tokio-rs/tokio." => DetectedInput::RepoSlug("tokio-rs/tokio".into()),
    det_handle => "@rustlang" => DetectedInput::Handle("@rustlang".into()),
    det_handle_trailing_comma => "@serde_rs," => DetectedInput::Handle("@serde_rs".into()),
    det_pkg_unscoped => "serde@1.0.210" => DetectedInput::PackageVersion { name: "serde".into(), version: "1.0.210".into() },
    det_pkg_scoped => "@scope/pkg@2.0.0" => DetectedInput::PackageVersion { name: "@scope/pkg".into(), version: "2.0.0".into() },
    det_pkg_v_prefix => "tokio@v1.40.0" => DetectedInput::PackageVersion { name: "tokio".into(), version: "v1.40.0".into() },
    det_pkg_latest => "react@latest" => DetectedInput::PackageVersion { name: "react".into(), version: "latest".into() },
    det_pkg_canary => "next@canary" => DetectedInput::PackageVersion { name: "next".into(), version: "canary".into() },
    det_pkg_rc => "vite@rc" => DetectedInput::PackageVersion { name: "vite".into(), version: "rc".into() },
    det_doi_prefixed => "doi:10.1145/1234567.89" => DetectedInput::Doi("10.1145/1234567.89".into()),
    det_doi_upper_prefix => "DOI:10.1038/s41586-020-2649-2" => DetectedInput::Doi("10.1038/s41586-020-2649-2".into()),
    det_doi_bare => "10.1109/5.771073" => DetectedInput::Doi("10.1109/5.771073".into()),
    det_local_win => r"C:\repo\src\main.rs" => DetectedInput::LocalPath("C:/repo/src/main.rs".into()),
    det_local_posix => "/etc/hosts" => DetectedInput::LocalPath("/etc/hosts".into()),
    det_local_rel_dot => "./src/lib.rs" => DetectedInput::LocalPath("./src/lib.rs".into()),
    det_local_rel_parent => "../README.md" => DetectedInput::LocalPath("../README.md".into()),
    det_local_home => "~/notes/todo.md" => DetectedInput::LocalPath("~/notes/todo.md".into()),
    det_local_file_uri => "file:///tmp/page.html" => DetectedInput::LocalPath("/tmp/page.html".into()),
    det_local_unc => r"\\server\share\doc.txt" => DetectedInput::LocalPath("//server/share/doc.txt".into()),
    det_keyword_plain => "rust async runtime" => DetectedInput::Keyword("rust async runtime".into()),
    det_keyword_cjk => "\u{65E5}\u{672C}\u{8A9E} rust" => DetectedInput::Keyword("\u{65E5}\u{672C}\u{8A9E} rust".into()),
    det_keyword_rtl => "\u{0628}\u{062D}\u{062B} \u{0641}\u{064A} rust" => DetectedInput::Keyword("\u{0628}\u{062D}\u{062B} \u{0641}\u{064A} rust".into()),
    det_subreddit_prefix_classified_as_repo_slug => "/r/rust" => DetectedInput::RepoSlug("r/rust".into()),
}

macro_rules! hint_source_cases {
    ($($name:ident => $input:expr => $expected_src:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let h = extract_multi_token_hints($input);
                assert_eq!(h.source_hints, vec![$expected_src.to_string()]);
            }
        )*
    };
}

hint_source_cases! {
    hs_from_hn => "rust from hn" => "hn",
    hs_from_hackernews => "rust from hackernews" => "hn",
    hs_from_hacker_news => "rust from hacker news" => "hn",
    hs_on_reddit => "tokio on reddit" => "reddit",
    hs_via_github => "clap via github" => "github",
    hs_from_gh => "serde from gh" => "github",
    hs_on_lobsters => "zig on lobsters" => "lobsters",
    hs_from_arxiv => "transformers from arxiv" => "arxiv",
    hs_on_openalex => "citation graph on openalex" => "openalex",
    hs_via_s2 => "llms via s2" => "semanticscholar",
    hs_from_europepmc => "crispr from europepmc" => "europepmc",
    hs_on_so => "borrow checker on so" => "stackoverflow",
    hs_from_stackoverflow => "lifetimes from stackoverflow" => "stackoverflow",
    hs_on_mdn => "fetch api on mdn" => "mdn",
    hs_from_docs_rs => "tokio from docs.rs" => "docsrs",
    hs_on_crates_io => "clap on crates.io" => "crates",
    hs_from_npm => "vite from npm" => "npm",
    hs_from_pypi => "httpx from pypi" => "pypi",
    hs_on_devto => "wasm on dev.to" => "devto",
    hs_from_producthunt => "ai tools from producthunt" => "producthunt",
    hs_on_youtube => "rustconf on youtube" => "youtube",
    hs_from_gnews => "earnings from gnews" => "googlenews",
    hs_on_hashnode => "nextjs on hashnode" => "hashnode",
}

macro_rules! hint_window_cases {
    ($($name:ident => $input:expr => $expected_win:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let h = extract_multi_token_hints($input);
                assert_eq!(h.window.as_ref().map(|w| w.window.as_str()), Some($expected_win));
            }
        )*
    };
}

hint_window_cases! {
    hw_last_week => "rust news last week" => "week",
    hw_past_month => "ai papers past month" => "month",
    hw_this_year => "wasm updates this year" => "year",
    hw_last_hour => "outage last hour" => "hour",
    hw_past_30_days => "cves past 30 days" => "30d",
    hw_last_24_hours => "releases last 24 hours" => "24h",
    hw_last_2_weeks => "blogs last 2 weeks" => "2w",
    hw_in_2024 => "benchmarks in 2024" => "2024",
    hw_past_3_months => "funding past 3 months" => "3mo",
}

#[test]
fn extract_multi_token_hints_combined_sentence() {
    let h = extract_multi_token_hints(
        "async runtime docs.rs/tokio rust-lang/rust @rustlang https://example.com/a from hn on reddit last week",
    );
    assert_eq!(h.urls, vec!["https://example.com/a".to_string()]);
    assert_eq!(h.domains, vec!["docs.rs/tokio".to_string()]);
    assert_eq!(h.handles, vec!["@rustlang".to_string()]);
    assert_eq!(h.repos, vec!["rust-lang/rust".to_string()]);
    assert_eq!(h.source_hints, vec!["hn".to_string(), "reddit".to_string()]);
    assert_eq!(h.window.as_ref().map(|w| w.window.as_str()), Some("week"));
    assert!(!h.residual_query.contains("from hn"));
    assert!(!h.residual_query.contains("on reddit"));
    assert!(!h.residual_query.contains("last week"));
}

#[test]
fn extract_multi_token_hints_deduplicates_tokens() {
    let h =
        extract_multi_token_hints("from hn from hackernews @rustlang @rustlang docs.rs docs.rs");
    assert_eq!(h.source_hints, vec!["hn".to_string()]);
    assert_eq!(h.handles, vec!["@rustlang".to_string()]);
    assert_eq!(h.domains, vec!["docs.rs".to_string()]);
}

macro_rules! norm_query_cases {
    ($($name:ident => $input:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_query($input).normalized, $expected);
            }
        )*
    };
}

norm_query_cases! {
    nq_please_search_for => "please search for rust async?" => "rust async",
    nq_can_you_search_for => "Can you search for tokio runtime?" => "tokio runtime",
    nq_could_you_search_for => "Could you search for serde?" => "serde",
    nq_please_look_up => "please look up clap derive" => "clap derive",
    nq_can_you_look_up => "can you look up error handling?" => "error handling",
    nq_could_you_find => "could you find rust books?" => "rust books",
    nq_tell_me_about => "tell me about webassembly?" => "webassembly",
    nq_search_colon => "search: hyper http2" => "hyper http2",
    nq_find_me => "find me cargo tips" => "cargo tips",
    nq_look_up => "look up trait objects" => "trait objects",
    nq_site_https_space => "site: https://docs.rs/tokio" => "site:docs.rs/tokio",
    nq_site_http_inline => "rust site:http://example.com/guide" => "rust site:example.com/guide",
    nq_site_bare_space => "site: github.com/rust-lang" => "site:github.com/rust-lang",
    nq_unmatched_quote => "\"rust async" => "rust async",
    nq_matched_quotes_preserved => "\"rust async\" guide" => "\"rust async\" guide",
    nq_zero_width_bom => "\u{FEFF}rust\u{200B}  \u{2060}cargo" => "rust cargo",
    nq_cjk_preserved => "\u{65E5}\u{672C}\u{8A9E}   \u{691C}\u{7D22}" => "\u{65E5}\u{672C}\u{8A9E} \u{691C}\u{7D22}",
    nq_rtl_preserved => "\u{0628}\u{062D}\u{062B}   \u{0639}\u{0646} rust" => "\u{0628}\u{062D}\u{062B} \u{0639}\u{0646} rust",
}

#[test]
fn normalize_query_populates_detected_kind_and_hints() {
    let url = normalize_query("https://example.com/page");
    assert_eq!(url.detected_kind.as_deref(), Some("url"));
    assert!(url.hints.is_some());

    let repo = normalize_query("rust-lang/rust");
    assert_eq!(repo.detected_kind.as_deref(), Some("repo_slug"));

    let handle = normalize_query("@rustlang");
    assert_eq!(handle.detected_kind.as_deref(), Some("handle"));

    let pkg = normalize_query("serde@1.0.210");
    assert_eq!(pkg.detected_kind.as_deref(), Some("package_version"));

    let doi = normalize_query("doi:10.1145/1234567");
    assert_eq!(doi.detected_kind.as_deref(), Some("doi"));

    let plain = normalize_query("rust async runtime");
    assert_eq!(plain.detected_kind, None);
    assert!(plain.hints.is_none());
}

macro_rules! window_ok_cases {
    ($($name:ident => $input:expr => ($win:expr, $days:expr)),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let pw = parse_window_at($input, (2025, 3, 15)).expect("valid window");
                assert_eq!(pw.window, $win);
                assert_eq!(pw.days, $days);
            }
        )*
    };
}

window_ok_cases! {
    win_today => "today" => ("day", Some(1)),
    win_day => "day" => ("day", Some(1)),
    win_yesterday => "yesterday" => ("yesterday", Some(1)),
    win_hour => "hour" => ("hour", Some(1)),
    win_last_hour => "last hour" => ("hour", Some(1)),
    win_week => "week" => ("week", Some(7)),
    win_last_week => "last week" => ("week", Some(7)),
    win_past_week => "past week" => ("week", Some(7)),
    win_this_week => "this week" => ("week", Some(7)),
    win_month => "month" => ("month", Some(30)),
    win_last_month => "last month" => ("month", Some(30)),
    win_year => "year" => ("year", Some(365)),
    win_last_year => "last year" => ("year", Some(365)),
    win_all => "all" => ("all", None),
    win_all_time => "all time" => ("all", None),
    win_anytime => "anytime" => ("all", None),
    win_24h => "24h" => ("24h", Some(1)),
    win_48hrs => "48hrs" => ("48h", Some(2)),
    win_30m => "30m" => ("30min", Some(1)),
    win_7d => "7d" => ("7d", Some(7)),
    win_14_days => "14 days" => ("14d", Some(14)),
    win_2w => "2w" => ("2w", Some(14)),
    win_3_mo => "3 mo" => ("3mo", Some(90)),
    win_1y => "1y" => ("1y", Some(365)),
    win_leap_year_2024 => "2024" => ("2024", Some(366)),
    win_non_leap_2025 => "2025" => ("2025", Some(365)),
    win_single_iso_date => "2025-01-10" => ("2025-01-10", Some(1)),
    win_iso_range_dots => "2025-01-01..2025-01-10" => ("2025-01-01..2025-01-10", Some(10)),
    win_iso_range_to => "2025-01-01 to 2025-01-05" => ("2025-01-01..2025-01-05", Some(5)),
}

macro_rules! window_err_cases {
    ($($name:ident => $input:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert!(parse_window_at($input, (2025, 3, 15)).is_err());
            }
        )*
    };
}

window_err_cases! {
    win_err_empty => "",
    win_err_spaces => "   ",
    win_err_invalid_date => "2024-02-30",
    win_err_reversed_range => "2024-05-01..2024-04-01",
    win_err_garbage => "banana",
    win_err_zero_days => "0d",
    win_err_unknown_unit => "5fortnights",
}

#[test]
fn window_bucket_mappers_cover_all_ranges() {
    let today = (2025, 3, 15);
    assert_eq!(
        to_reddit_time(&parse_window_at("all", today).unwrap()),
        "all"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("hour", today).unwrap()),
        "hour"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("24h", today).unwrap()),
        "day"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("7d", today).unwrap()),
        "week"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("30d", today).unwrap()),
        "month"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("1y", today).unwrap()),
        "year"
    );
    assert_eq!(
        to_reddit_time(&parse_window_at("2y", today).unwrap()),
        "all"
    );

    assert_eq!(
        to_ioc_window(&parse_window_at("today", today).unwrap()),
        "today"
    );
    assert_eq!(
        to_ioc_window(&parse_window_at("week", today).unwrap()),
        "week"
    );
    assert_eq!(
        to_ioc_window(&parse_window_at("month", today).unwrap()),
        "month"
    );
    assert_eq!(
        to_ioc_window(&parse_window_at("year", today).unwrap()),
        "year"
    );
}

// ===========================================================================
// 3. damerau_levenshtein, suggest_subcommand, suggest_flag, extra flags (~115 tests)
// ===========================================================================

macro_rules! dl_cases {
    ($($name:ident => ($a:expr, $b:expr) => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(damerau_levenshtein($a, $b), $expected);
                assert_eq!(damerau_levenshtein($b, $a), $expected);
            }
        )*
    };
}

dl_cases! {
    dl_exact_empty => ("", "") => 0,
    dl_empty_left => ("", "abc") => 3,
    dl_empty_right => ("rust", "") => 4,
    dl_exact_word => ("search", "search") => 0,
    dl_insertion => ("seach", "search") => 1,
    dl_deletion => ("searrch", "search") => 1,
    dl_substitution => ("seorch", "search") => 1,
    dl_transposition_1 => ("serach", "search") => 1,
    dl_transposition_2 => ("saerch", "search") => 1,
    dl_transposition_fetch => ("fethc", "fetch") => 1,
    dl_transposition_reddit => ("rdedit", "reddit") => 1,
    dl_two_edits => ("sraech", "search") => 2,
    dl_unrelated => ("abc", "xyz") => 3,
    dl_case_sensitive => ("Search", "search") => 1,
    dl_unicode_cjk => ("\u{65E5}\u{672C}", "\u{65E5}\u{672D}") => 1,
    dl_unicode_transposition => ("\u{65E5}\u{672C}", "\u{672C}\u{65E5}") => 1,
}

#[test]
fn default_max_distance_boundaries() {
    assert_eq!(default_max_distance(0), 0);
    assert_eq!(default_max_distance(1), 0);
    assert_eq!(default_max_distance(2), 0);
    assert_eq!(default_max_distance(3), 2);
    assert_eq!(default_max_distance(5), 2);
    assert_eq!(default_max_distance(6), 3);
    assert_eq!(default_max_distance(20), 3);
}

#[test]
fn suggest_closest_basic_rules() {
    let cands = ["alpha", "beta", "gamma"];
    assert_eq!(suggest_closest("", &cands, 2), None);
    assert_eq!(suggest_closest("alpa", &cands, 0), None);
    assert_eq!(suggest_closest("alpha", &cands, 2), None); // exact match excluded
    assert_eq!(suggest_closest("alpa", &cands, 2), Some("alpha"));
    assert_eq!(suggest_closest("ALPHA ", &cands, 2), None);
    assert_eq!(suggest_closest("GAMM", &cands, 2), Some("gamma"));
    assert_eq!(suggest_closest("zzzzzzz", &cands, 2), None);
}

macro_rules! suggest_sub_cases {
    ($($name:ident => $typo:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(suggest_subcommand($typo), $expected);
            }
        )*
    };
}

suggest_sub_cases! {
    sub_serach => "serach" => Some("search"),
    sub_saerch => "saerch" => Some("search"),
    sub_upper_serach => "SERACH" => Some("search"),
    sub_fethc => "fethc" => Some("fetch"),
    sub_extrct => "extrct" => Some("extract"),
    sub_crwal => "crwal" => Some("crawl"),
    sub_reddt => "reddt" => Some("reddit"),
    sub_youtub => "youtub" => Some("youtube"),
    sub_papaers => "papaers" => Some("papers"),
    sub_patnts => "patnts" => Some("patents"),
    sub_startps => "startps" => Some("startups"),
    sub_confg => "confg" => Some("config"),
    sub_updt => "updt" => Some("update"),
    sub_sourcs => "sourcs" => Some("sources"),
    sub_markts => "markts" => Some("markets"),
    sub_analytcs => "analytcs" => Some("analytics"),
    sub_acdemia => "acdemia" => Some("academia"),
    sub_comunities => "comunities" => Some("communities"),
    sub_sponsrs => "sponsrs" => Some("sponsors"),
    sub_investrs => "investrs" => Some("investors"),
    sub_prospcts => "prospcts" => Some("prospects"),
    sub_instagrm => "instagrm" => Some("instagram"),
    sub_doomscrol => "doomscrol" => Some("doomscroll"),
    sub_resarch => "resarch" => Some("research"),
    sub_datast => "datast" => Some("dataset"),
    sub_osnt => "osnt" => Some("osint"),
    sub_vln => "vln" => Some("vuln"),
    sub_skil => "skil" => Some("skill"),
    sub_short_none => "zz" => None,
    sub_unrelated_none => "zzzzzzzzzzzz" => None,
    sub_exact_skips_self => "search" => Some("research"),
}

#[test]
fn format_did_you_mean_helpers_output_expected_strings() {
    assert_eq!(
        format_did_you_mean_subcommand("serach").as_deref(),
        Some("did you mean 'bs search'?")
    );
    assert_eq!(format_did_you_mean_subcommand("zzzzzzzz"), None);
    assert_eq!(
        format_did_you_mean_flag("--formt", &[]).as_deref(),
        Some("did you mean '--format'?")
    );
    assert_eq!(format_did_you_mean_flag("--zzzzzzzzzz", &[]), None);
}

macro_rules! suggest_global_flag_cases {
    ($($name:ident => $typo:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(suggest_flag($typo, &[]).as_deref(), $expected);
            }
        )*
    };
}

suggest_global_flag_cases! {
    gf_lmit => "--lmit" => Some("--limit"),
    gf_jsno => "--jsno" => Some("--json"),
    gf_formt => "--formt" => Some("--format"),
    gf_timeot => "--timeot" => Some("--timeout"),
    gf_outlin => "--outlin" => Some("--outline"),
    gf_no_link => "--no-link" => Some("--no-links"),
    gf_text_oly => "--text-oly" => Some("--text-only"),
    gf_max_char => "--max-char" => Some("--max-chars"),
    gf_budget_tokn => "--budget-tokn" => Some("--budget-tokens"),
    gf_quie => "--quie" => Some("--quiet"),
    gf_no_colr => "--no-colr" => Some("--no-color"),
    gf_wrap_untrsted => "--wrap-untrsted" => Some("--wrap-untrusted"),
    gf_dry_rn => "--dry-rn" => Some("--dry-run"),
    gf_versin => "--versin" => Some("--version"),
    gf_no_prefix => "lmit" => Some("--limit"),
    gf_upper => "--FORMT" => Some("--format"),
    gf_unrelated => "--zzzzzzzzzzzz" => None,
}

macro_rules! suggest_sub_flag_cases {
    ($($name:ident => ($sub:expr, $typo:expr) => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let extra = subcommand_extra_flags($sub);
                assert_eq!(suggest_flag($typo, extra).as_deref(), Some($expected));
            }
        )*
    };
}

suggest_sub_flag_cases! {
    sf_reddit_subreddit => ("reddit", "--subreddt") => "--subreddit",
    sf_reddit_oauth => ("reddit", "--oauth-tokn") => "--oauth-token",
    sf_reddit_cookie => ("reddit", "--cookie-fil") => "--cookie-file",
    sf_reddit_thread => ("reddit", "--thred") => "--thread",
    sf_jobs_country => ("jobs", "--countri") => "--country",
    sf_jobs_company => ("jobs", "--compny") => "--company",
    sf_jobs_region => ("jobs", "--regin") => "--region",
    sf_jobs_remote => ("jobs", "--remot") => "--remote",
    sf_jobs_ats_only => ("jobs", "--ats-onl") => "--ats-only",
    sf_jobs_feeds_only => ("jobs", "--feeds-onl") => "--feeds-only",
    sf_jobs_analyze => ("jobs", "--analyz") => "--analyze",
    sf_docs_ecosystem => ("docs", "--ecosystm") => "--ecosystem",
    sf_docs_llms => ("docs", "--llm") => "--llms",
    sf_docs_so => ("docs", "--stackoverflw") => "--stackoverflow",
    sf_docs_refresh => ("docs", "--refrsh") => "--refresh",
    sf_docs_cache_only => ("docs", "--cache-onl") => "--cache-only",
    sf_pkg_ecosystem => ("pkg", "--ecosystm") => "--ecosystem",
    sf_pkg_registry => ("pkg", "--regstry") => "--registry",
    sf_pkg_advisories => ("pkg", "--advisores") => "--advisories",
    sf_research_per_domain => ("research", "--per-doman") => "--per-domain",
    sf_research_no_academic => ("research", "--no-academc") => "--no-academic",
    sf_research_category => ("research", "--categry") => "--category",
    sf_research_window => ("research", "--windw") => "--window",
    sf_news_feed => ("news", "--fed") => "--feed",
    sf_news_topic => ("news", "--topc") => "--topic",
    sf_news_lang => ("news", "--lng") => "--lang",
    sf_news_since => ("news", "--sinc") => "--since",
    sf_news_until => ("news", "--untl") => "--until",
    sf_auth_from_env => ("auth", "--from-evn") => "--from-env",
    sf_auth_provider => ("auth", "--provdr") => "--provider",
    sf_auth_token => ("auth", "--tokn") => "--token",
    sf_auth_header => ("auth", "--headr") => "--header",
    sf_sources_manifest => ("sources", "--manifst") => "--manifest",
    sf_sources_cache_dir => ("sources", "--cache-dr") => "--cache-dir",
    sf_sources_offline => ("sources", "--offlin") => "--offline",
    sf_papers_extract => ("papers", "--extrct") => "--extract",
    sf_papers_download => ("papers", "--downlod") => "--download",
    sf_books_open_access => ("books", "--open-acces") => "--open-access",
    sf_dataset_preview => ("dataset", "--prevew") => "--preview",
    sf_git_author => ("git", "--authr") => "--author",
    sf_fonts_pairing => ("fonts", "--paring") => "--pairing",
    sf_fonts_fontsource => ("fonts", "--fontsorce") => "--fontsource",
    sf_colors_scheme => ("colors", "--schem") => "--scheme",
    sf_ui_framework => ("ui", "--framewrk") => "--framework",
    sf_maps_overpass => ("maps", "--overpass-q") => "--overpass-ql",
    sf_startups_open_only => ("startups", "--open-onl") => "--open-only",
    sf_audit_max_graph => ("audit", "--max-graph-pag") => "--max-graph-pages",
    sf_osint_ioc_window => ("osint", "--ioc-windw") => "--ioc-window",
    sf_doomscroll_platform => ("doomscroll", "--platfrm") => "--platform",
}

#[test]
fn subcommand_extra_flags_unknown_returns_empty() {
    assert!(subcommand_extra_flags("nonexistent_cmd").is_empty());
    assert!(subcommand_extra_flags("").is_empty());
}

#[test]
fn known_global_flags_and_subcommands_include_core_entries() {
    for f in [
        "--json",
        "--limit",
        "--quiet",
        "--no-color",
        "--wrap-untrusted",
        "--text-only",
    ] {
        assert!(KNOWN_GLOBAL_FLAGS.contains(&f), "missing {f}");
    }
    for c in [
        "search", "fetch", "reddit", "jobs", "docs", "papers", "auth", "sources", "markets",
    ] {
        assert!(KNOWN_SUBCOMMANDS.contains(&c), "missing {c}");
    }
}

#[test]
fn normalize_suggest_flag_returns_multiple_matches() {
    let known = ["--limit", "--lang", "--format", "--json", "--no-cache"];
    assert_eq!(
        norm_suggest_flag("--limt", &known),
        vec!["--limit".to_string()]
    );
    assert_eq!(
        norm_suggest_flag("--fromat", &known),
        vec!["--format".to_string()]
    );
    assert!(norm_suggest_flag("", &known).is_empty());
    assert!(norm_suggest_flag("--limt", &[]).is_empty());
    assert!(norm_suggest_flag("--zzzzzzzz", &known).is_empty());
}

#[test]
fn format_cli_error_json_emits_canonical_envelope() {
    let env = ErrorEnvelope::invalid_flag(
        "--limt",
        vec!["--limit".to_string()],
        Some("bs search rust --limit 5".to_string()),
    );
    let json_str = format_cli_error_json(&env);
    let parsed: Value = serde_json::from_str(&json_str).expect("valid json");
    assert_eq!(parsed["error"]["code"], "INVALID_FLAG");
    assert_eq!(parsed["error"]["did_you_mean"][0], "--limit");
}

// ===========================================================================
// 4. Dynamic value suggestions & invalid_value_envelope_with_dynamic (~60 tests)
// ===========================================================================

macro_rules! dyn_val_cases {
    ($($name:ident => ($invalid:expr, $allowed:expr, $dyn_ids:expr, $max:expr) => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let dyn_slice: &[&str] = &$dyn_ids;
                let exp_slice: &[&str] = &$expected;
                let dyn_vec: Vec<String> = dyn_slice.iter().copied().map(String::from).collect();
                let exp_vec: Vec<String> = exp_slice.iter().copied().map(String::from).collect();
                assert_eq!(
                    suggest_value_with_dynamic($invalid, $allowed, &dyn_vec, $max),
                    exp_vec
                );
            }
        )*
    };
}

dyn_val_cases! {
    dv_empty_invalid => ("", &["hn", "lobsters"], ["my-feed"], 3) => [],
    dv_zero_max_results => ("arxv", &["arxiv", "openalex"], [], 0) => [],
    dv_short_invalid_len_2 => ("hx", &["hn", "hf"], [], 3) => [],
    dv_exact_match_excluded => ("arxiv", &["arxiv", "openalex"], [], 3) => [],
    dv_exact_dyn_match_excluded => ("my-feed", &["hn"], ["my-feed"], 3) => [],
    dv_static_arxiv_typo => ("arxv", &["arxiv", "openalex", "europepmc"], [], 3) => ["arxiv"],
    dv_static_openalex_typo => ("openalx", &["arxiv", "openalex", "europepmc"], [], 3) => ["openalex"],
    dv_static_s2_typo => ("semantcscholar", &["arxiv", "semanticscholar"], [], 3) => ["semanticscholar"],
    dv_static_lobsters_typo => ("lobstr", &["hn", "lobsters", "devto"], [], 3) => ["lobsters"],
    dv_static_producthunt_typo => ("producthnt", &["hn", "producthunt"], [], 3) => ["producthunt"],
    dv_static_devto_typo => ("devt", &["hn", "devto", "hashnode"], [], 3) => ["devto"],
    dv_static_hashnode_typo => ("hashnod", &["devto", "hashnode"], [], 3) => ["hashnode"],
    dv_static_gnews_typo => ("gnew", &["gnews", "googlenews"], [], 3) => ["gnews"],
    dv_static_openlibrary_typo => ("openlibrry", &["openlibrary", "gutendex"], [], 3) => ["openlibrary"],
    dv_static_gutendex_typo => ("gutendx", &["openlibrary", "gutendex"], [], 3) => ["gutendex"],
    dv_static_openverse_typo => ("openvrse", &["openverse", "wikimedia"], [], 3) => ["openverse"],
    dv_static_wikimedia_typo => ("wikimeda", &["openverse", "wikimedia"], [], 3) => ["wikimedia"],
    dv_static_huggingface_typo => ("huggingfac", &["huggingface", "zenodo"], [], 3) => ["huggingface"],
    dv_static_zenodo_typo => ("zenod", &["huggingface", "zenodo"], [], 3) => ["zenodo"],
    dv_static_fontshare_typo => ("fontshar", &["google", "fontshare"], [], 3) => ["fontshare"],
    dv_static_fontsource_typo => ("fontsorce", &["google", "fontsource"], [], 3) => ["fontsource"],
    dv_dynamic_byo_typo => ("my-custm-feed", &["hn", "lobsters"], ["my-custom-feed"], 3) => ["my-custom-feed"],
    dv_dynamic_byo_uppercase => ("MY-CUSTM-FEED", &["hn"], ["my-custom-feed"], 3) => ["my-custom-feed"],
    dv_dynamic_byo_prefix_typo => ("corp-doc", &["hn"], ["corp-docs"], 3) => ["corp-docs"],
    dv_dynamic_empty_list => ("corp-doc", &["hn", "lobsters"], [], 3) => [],
    dv_dynamic_whitespace_trimmed => ("corp-doc", &["hn"], ["  corp-docs  ", "   "], 3) => ["corp-docs"],
    dv_dynamic_dedup_static_vs_dyn => ("arxv", &["arxiv"], ["ARXIV", "arxiv"], 3) => ["arxiv"],
    dv_unrelated_returns_empty => ("zzzzzzzzzz", &["hn", "arxiv"], ["my-custom-feed"], 3) => [],
    dv_cap_at_one => ("feed1", &["feed2", "feed3", "feed4"], ["feed5"], 1) => ["feed2"],
    dv_cap_at_two => ("feed1", &["feed2", "feed3", "feed4"], ["feed5"], 2) => ["feed2", "feed3"],
    dv_cap_at_three => ("feed1", &["feed2", "feed3", "feed4"], ["feed5"], 3) => ["feed2", "feed3", "feed4"],
    dv_static_docs_typo => ("docss", &["web", "docs", "arxiv"], [], 3) => ["docs"],
    dv_static_reddit_typo => ("reddt", &["web", "reddit", "github"], [], 3) => ["reddit"],
    dv_static_github_typo => ("githb", &["web", "reddit", "github"], [], 3) => ["github"],
    dv_static_worldbank_typo => ("worldbnk", &["worldbank", "owid"], [], 3) => ["worldbank"],
    dv_static_openml_typo => ("openm", &["openml", "zenodo"], [], 3) => ["openml"],
    dv_static_datagov_typo => ("datagv", &["datagov", "owid"], [], 3) => ["datagov"],
    dv_static_archive_typo => ("archiv", &["archive", "openstax"], [], 3) => ["archive"],
    dv_static_openstax_typo => ("openstx", &["archive", "openstax"], [], 3) => ["openstax"],
    dv_static_iconify_typo => ("iconfy", &["iconify", "nasa"], [], 3) => ["iconify"],
    dv_static_polyhaven_typo => ("polyhavn", &["polyhaven", "met"], [], 3) => ["polyhaven"],
    dv_static_artinstitute_typo => ("artinstitut", &["artinstitute", "met"], [], 3) => ["artinstitute"],
}

#[test]
fn format_invalid_value_hint_includes_did_you_mean_and_retry() {
    let dynamic = vec!["my-custom-feed".to_string()];
    let msg = format_invalid_value_hint(
        "--source",
        "my-custm-feed",
        &["hn", "lobsters"],
        &dynamic,
        "news search",
        "bs news --source my-custom-feed",
    );
    assert!(msg.contains("invalid --source 'my-custm-feed'"));
    assert!(msg.contains("hn, lobsters, my-custom-feed"));
    assert!(msg.contains("did you mean 'my-custom-feed'?"));
    assert!(msg.contains("try: bs news --source my-custom-feed"));
}

#[test]
fn format_invalid_value_hint_omits_dym_and_retry_when_absent() {
    let msg = format_invalid_value_hint(
        "--source",
        "zzzzzzzzzz",
        &["hn", "lobsters"],
        &[],
        "news search",
        "",
    );
    assert!(!msg.contains("did you mean"));
    assert!(!msg.contains("(try:"));
}

#[test]
fn format_invalid_value_hint_skips_blank_dynamic_ids() {
    let dynamic = vec!["   ".to_string(), "internal-wiki".to_string()];
    let msg = format_invalid_value_hint(
        "--source",
        "internl-wiki",
        &["hn"],
        &dynamic,
        "news",
        "bs news --source internal-wiki",
    );
    assert!(msg.contains("internal-wiki"));
    assert!(!msg.contains("hn,    ,"));
}

#[test]
fn invalid_value_envelope_with_dynamic_sets_all_fields() {
    let dynamic = vec!["acme-blog".to_string()];
    let env = invalid_value_envelope_with_dynamic(
        "--source",
        "acme-blg",
        &["hn", "lobsters"],
        &dynamic,
        Some("bs news --source acme-blog".to_string()),
        Some("Unknown source."),
    );
    assert_eq!(env.error.code, "INVALID_VALUE");
    assert_eq!(env.error.field.as_deref(), Some("--source"));
    assert!(!env.error.retryable);
    assert_eq!(env.exit_code, Some(2));
    assert_eq!(
        env.error.did_you_mean.as_deref(),
        Some(&["acme-blog".to_string()][..])
    );
    assert_eq!(
        env.error.retry_example.as_deref(),
        Some("bs news --source acme-blog")
    );
    assert!(env.error.hint.starts_with("Unknown source."));
    assert!(env.error.hint.contains("acme-blog"));

    let parsed: Value = serde_json::from_str(&env.to_json_string()).expect("valid json");
    assert_eq!(parsed["error"]["code"], "INVALID_VALUE");
    assert_eq!(parsed["error"]["did_you_mean"][0], "acme-blog");
}

#[test]
fn invalid_value_envelope_without_prefix_or_matches() {
    let env = invalid_value_envelope_with_dynamic(
        "--format",
        "zzzzzzzz",
        &["json", "text"],
        &[],
        None,
        None,
    );
    assert_eq!(env.error.code, "INVALID_VALUE");
    assert!(env.error.did_you_mean.is_none());
    assert!(env.error.retry_example.is_none());
    assert!(
        env.error
            .hint
            .contains("Allowed values for --format: json, text")
    );
}

#[test]
fn error_envelope_from_beast_error_variants() {
    let empty = error_envelope_from_beast_error(&BeastError::SearchEmptyQuery);
    assert_eq!(empty.error.code, "EMPTY_QUERY");
    assert_eq!(empty.exit_code, Some(2));

    let url = error_envelope_from_beast_error(&BeastError::InvalidUrl("bad".into()));
    assert_eq!(url.error.code, "INVALID_URL");
    assert_eq!(url.exit_code, Some(2));

    let timeout = error_envelope_from_beast_error(&BeastError::Timeout);
    assert_eq!(timeout.error.code, "UPSTREAM_TIMEOUT");
    assert_eq!(timeout.exit_code, Some(1));

    let cfg_win = error_envelope_from_beast_error(&BeastError::Config(
        "unrecognized time window 'foo'".into(),
    ));
    assert_eq!(cfg_win.error.code, "INVALID_VALUE");
    assert_eq!(cfg_win.error.field.as_deref(), Some("--time"));

    let cfg_key =
        error_envelope_from_beast_error(&BeastError::Config("unknown config key 'foo'".into()));
    assert_eq!(cfg_key.error.code, "INVALID_FLAG");

    let cfg_action =
        error_envelope_from_beast_error(&BeastError::Config("unknown config action 'foo'".into()));
    assert_eq!(cfg_action.error.code, "INVALID_VALUE");

    let cfg_client =
        error_envelope_from_beast_error(&BeastError::Config("unknown client 'foo'".into()));
    assert_eq!(cfg_client.error.code, "INVALID_VALUE");

    let not_found =
        error_envelope_from_beast_error(&BeastError::Config("0 search hits for query".into()));
    assert_eq!(not_found.error.code, "NOT_FOUND");

    let reddit_auth =
        error_envelope_from_beast_error(&BeastError::Config("reddit returned 403 blocked".into()));
    assert_eq!(reddit_auth.error.code, "BLOCKED_AUTH");

    let human = format_envelope_human(&empty);
    assert!(human.contains("error: EMPTY_QUERY"));
    let json_str = format_envelope_json(&empty);
    assert!(json_str.contains("\"EMPTY_QUERY\""));
    assert_eq!(format_envelope(&empty, true), json_str);
    assert_eq!(format_envelope(&empty, false), human);
}

// ===========================================================================
// 5. bs_mcp::McpServer self-healing error envelope matrix (~45 tests)
// ===========================================================================

macro_rules! mcp_unknown_action_cases {
    ($($name:ident => $action:expr => $expected_dym:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let resp = call_mcp_tool("bs_run", json!({ "action": $action }));
                assert_eq!(resp["result"]["isError"], true);
                let sc = &resp["result"]["structuredContent"]["error"];
                assert_eq!(sc["code"], "UNKNOWN_ACTION");
                assert_eq!(sc["field"], "action");
                let dym = sc["did_you_mean"].as_array().expect("did_you_mean array");
                assert!(
                    dym.iter().any(|v| v.as_str() == Some($expected_dym)),
                    "expected '{}' in {:?}",
                    $expected_dym,
                    dym
                );
            }
        )*
    };
}

mcp_unknown_action_cases! {
    mcp_act_serach => "serach" => "search",
    mcp_act_fethc => "fethc" => "fetch",
    mcp_act_extrct => "extrct" => "extract",
    mcp_act_reddt => "reddt" => "reddit",
    mcp_act_youtub => "youtub" => "youtube",
    mcp_act_papaers => "papaers" => "papers",
    mcp_act_patnts => "patnts" => "patents",
    mcp_act_startps => "startps" => "startups",
    mcp_act_markts => "markts" => "markets",
    mcp_act_resarch => "resarch" => "research",
    mcp_act_datast => "datast" => "dataset",
    mcp_act_acdemia => "acdemia" => "academia",
    mcp_act_comunities => "comunities" => "communities",
    mcp_act_sponsrs => "sponsrs" => "sponsors",
    mcp_act_investrs => "investrs" => "investors",
    mcp_act_prospcts => "prospcts" => "prospects",
    mcp_act_analytcs => "analytcs" => "analytics",
    mcp_act_osnt => "osnt" => "osint",
}

#[test]
fn mcp_unknown_action_unrelated_has_no_crash() {
    let resp = call_mcp_tool("bs_run", json!({ "action": "zzzzzzzzzzzz" }));
    assert_eq!(resp["result"]["isError"], true);
    let sc = &resp["result"]["structuredContent"]["error"];
    assert_eq!(sc["code"], "UNKNOWN_ACTION");
    assert_eq!(sc["field"], "action");
}

#[test]
fn mcp_help_unknown_action_suggests_closest() {
    let resp = call_mcp_tool("bs_run", json!({ "action": "help", "query": "fethc" }));
    assert_eq!(resp["result"]["isError"], true);
    let sc = &resp["result"]["structuredContent"]["error"];
    assert_eq!(sc["code"], "UNKNOWN_ACTION");
    let dym = sc["did_you_mean"].as_array().expect("did_you_mean");
    assert!(dym.iter().any(|v| v.as_str() == Some("fetch")));
}

macro_rules! mcp_unknown_arg_key_cases {
    ($($name:ident => ($tool:expr, $args:expr, $bad_key:expr, $expected_dym:expr)),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let resp = call_mcp_tool($tool, $args);
                assert_eq!(resp["result"]["isError"], true);
                let sc = &resp["result"]["structuredContent"]["error"];
                assert_eq!(sc["field"], $bad_key);
                let dym = sc["did_you_mean"].as_array().expect("did_you_mean array");
                assert!(
                    dym.iter().any(|v| v.as_str() == Some($expected_dym)),
                    "expected '{}' in {:?} for tool '{}'",
                    $expected_dym,
                    dym,
                    $tool
                );
            }
        )*
    };
}

mcp_unknown_arg_key_cases! {
    mcp_arg_search_qurey => ("search", json!({ "query": "", "limt": 5 }), "limt", "limit"),
    mcp_arg_fetch_urll => ("fetch", json!({ "url": "", "max_char": 500 }), "max_char", "max_chars"),
    mcp_arg_news_qurey => ("news", json!({ "query": "", "limt": 5 }), "limt", "limit"),
    mcp_arg_papers_qurey => ("papers", json!({ "query": "", "limt": 5 }), "limt", "limit"),
    mcp_arg_reddit_sub => ("reddit", json!({ "query": "", "subreddt": "rust" }), "subreddt", "subreddit"),
    mcp_arg_docs_eco => ("docs", json!({ "query": "", "ecosystm": "rust" }), "ecosystm", "ecosystem"),
    mcp_arg_jobs_country => ("jobs", json!({ "query": "", "countri": "US" }), "countri", "country"),
    mcp_arg_fonts_cat => ("fonts", json!({ "query": "", "categry": "sans" }), "categry", "category"),
    mcp_arg_media_knd => ("media", json!({ "query": "", "knd": "image" }), "knd", "kind"),
    mcp_arg_dataset_prev => ("dataset", json!({ "query": "", "prevew": true }), "prevew", "preview"),
}

macro_rules! mcp_bad_source_cases {
    ($($name:ident => ($tool:expr, $args:expr, $expected_field:expr, $expected_dym:expr)),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let resp = call_mcp_tool($tool, $args);
                assert_eq!(resp["result"]["isError"], true);
                let sc = &resp["result"]["structuredContent"]["error"];
                assert_eq!(sc["field"], $expected_field);
                let dym = sc["did_you_mean"].as_array().expect("did_you_mean array");
                assert!(
                    dym.iter().any(|v| v.as_str() == Some($expected_dym)),
                    "expected '{}' in {:?}",
                    $expected_dym,
                    dym
                );
            }
        )*
    };
}

mcp_bad_source_cases! {
    mcp_src_news_lobstr => ("news", json!({ "query": "", "sources": ["lobstr"] }), "sources", "lobsters"),
    mcp_src_news_devt => ("news", json!({ "query": "", "sources": ["devt"] }), "sources", "devto"),
    mcp_src_papers_arxv => ("papers", json!({ "query": "", "sources": ["arxv"] }), "sources", "arxiv"),
    mcp_src_papers_openalx => ("papers", json!({ "query": "", "sources": ["openalx"] }), "sources", "openalex"),
    mcp_src_books_openlib => ("books", json!({ "query": "", "sources": ["openlibrry"] }), "sources", "openlibrary"),
    mcp_src_books_gutendx => ("books", json!({ "query": "", "sources": ["gutendx"] }), "sources", "gutendex"),
    mcp_src_media_openvrse => ("media", json!({ "query": "", "sources": ["openvrse"] }), "sources", "openverse"),
    mcp_src_media_wikimeda => ("media", json!({ "query": "", "sources": ["wikimeda"] }), "sources", "wikimedia"),
    mcp_src_dataset_zenod => ("dataset", json!({ "query": "", "source": "zenod" }), "source", "zenodo"),
    mcp_src_dataset_hf => ("dataset", json!({ "query": "", "source": "huggingfac" }), "source", "huggingface"),
    mcp_src_fonts_fontshar => ("fonts", json!({ "query": "", "source": "fontshar" }), "source", "fontshare"),
    mcp_src_fonts_fontsorce => ("fonts", json!({ "query": "", "source": "fontsorce" }), "source", "fontsource"),
}

#[test]
fn mcp_valid_empty_query_has_no_spurious_did_you_mean() {
    let resp = call_mcp_tool("search", json!({ "query": "" }));
    assert_eq!(resp["result"]["isError"], true);
    let sc = &resp["result"]["structuredContent"]["error"];
    assert!(sc.get("did_you_mean").is_none());
}

#[test]
fn mcp_valid_source_has_no_spurious_source_suggestion() {
    let resp = call_mcp_tool("papers", json!({ "query": "", "sources": ["arxiv"] }));
    assert_eq!(resp["result"]["isError"], true);
    let sc = &resp["result"]["structuredContent"]["error"];
    assert!(sc.get("did_you_mean").is_none());
}

#[test]
fn mcp_bs_run_ping_and_help_succeed_offline() {
    let resp = call_mcp_tool("bs_run", json!({ "action": "help" }));
    assert!(resp["result"].get("isError").is_none());
    let text = resp["result"]["content"][0]["text"]
        .as_str()
        .expect("help text");
    assert!(text.contains("search"));
}

#[test]
fn mcp_bs_run_status_succeeds_offline() {
    let resp = call_mcp_tool("bs_run", json!({ "action": "status" }));
    assert!(resp["result"].get("isError").is_none());
    let text = resp["result"]["content"][0]["text"]
        .as_str()
        .expect("status text");
    let parsed: Value = serde_json::from_str(text).expect("valid status json");
    assert_eq!(parsed["tool"], "bs_run");
}

// ===========================================================================
// 6. Real clap error recovery matrix (~80 tests)
// ===========================================================================

fn parse_clap_err(args: &[&str]) -> (clap::Error, Vec<String>) {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let err = Cli::try_parse_from(&owned).expect_err("expected clap parse error");
    (err, owned)
}

macro_rules! clap_subcmd_typo_cases {
    ($($name:ident => $typo:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (err, owned) = parse_clap_err(&["bs", $typo]);
                let env = error_envelope_from_clap_error_for_args(&err, &owned);
                assert_eq!(env.error.code, "INVALID_SUBCOMMAND");
                assert_eq!(env.exit_code, Some(2));
                assert_eq!(
                    env.error.did_you_mean.as_deref(),
                    Some(&[$expected.to_string()][..]),
                    "typo={} hint={}",
                    $typo,
                    env.error.hint
                );
                assert_eq!(
                    env.error.retry_example.as_deref(),
                    Some(format!("bs {} --help", $expected).as_str())
                );
            }
        )*
    };
}

clap_subcmd_typo_cases! {
    clap_sub_serach => "serach" => "search",
    clap_sub_saerch => "saerch" => "search",
    clap_sub_fethc => "fethc" => "fetch",
    clap_sub_extrct => "extrct" => "extract",
    clap_sub_crwal => "crwal" => "crawl",
    clap_sub_reddt => "reddt" => "reddit",
    clap_sub_youtub => "youtub" => "youtube",
    clap_sub_papaers => "papaers" => "papers",
    clap_sub_patnts => "patnts" => "patents",
    clap_sub_startps => "startps" => "startups",
    clap_sub_confg => "confg" => "config",
    clap_sub_updt => "updt" => "update",
    clap_sub_sourcs => "sourcs" => "sources",
    clap_sub_markts => "markts" => "markets",
    clap_sub_analytcs => "analytcs" => "analytics",
    clap_sub_acdemia => "acdemia" => "academia",
    clap_sub_comunities => "comunities" => "communities",
    clap_sub_sponsrs => "sponsrs" => "sponsors",
    clap_sub_investrs => "investrs" => "investors",
    clap_sub_prospcts => "prospcts" => "prospects",
    clap_sub_instagrm => "instagrm" => "instagram",
    clap_sub_doomscrol => "doomscrol" => "doomscroll",
    clap_sub_resarch => "resarch" => "research",
    clap_sub_datast => "datast" => "dataset",
    clap_sub_osnt => "osnt" => "osint",
    clap_sub_vln => "vln" => "vuln",
    clap_sub_skil => "skil" => "skill",
    clap_sub_musc => "musc" => "music",
    clap_sub_legl => "legl" => "legal",
    clap_sub_safey => "safey" => "safety",
    clap_sub_wtch => "wtch" => "watch",
    clap_sub_fnts => "fnts" => "fonts",
    clap_sub_colrs => "colrs" => "colors",
    clap_sub_mps => "mps" => "maps",
    clap_sub_jbs => "jbs" => "jobs",
    clap_sub_nws => "nws" => "news",
    clap_sub_dels => "dels" => "deals",
    clap_sub_shp => "shp" => "shop",
}

macro_rules! clap_flag_typo_cases {
    ($($name:ident => $args:expr => $expected:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                let (err, owned) = parse_clap_err($args);
                let env = error_envelope_from_clap_error_for_args(&err, &owned);
                assert_eq!(env.error.code, "INVALID_FLAG");
                assert_eq!(env.exit_code, Some(2));
                assert_eq!(
                    env.error.did_you_mean.as_deref(),
                    Some(&[$expected.to_string()][..]),
                    "args={:?} hint={}",
                    $args,
                    env.error.hint
                );
            }
        )*
    };
}

clap_flag_typo_cases! {
    clap_flg_search_lmit => &["bs", "search", "rust", "--lmit"] => "--limit",
    clap_flg_search_jsno => &["bs", "search", "rust", "--jsno"] => "--json",
    clap_flg_search_formt => &["bs", "search", "rust", "--formt"] => "--format",
    clap_flg_search_text_oly => &["bs", "search", "rust", "--text-oly"] => "--text-only",
    clap_flg_search_max_char => &["bs", "search", "rust", "--max-char"] => "--max-chars",
    clap_flg_search_budget_tokn => &["bs", "search", "rust", "--budget-tokn"] => "--budget-tokens",
    clap_flg_search_quie => &["bs", "search", "rust", "--quie"] => "--quiet",
    clap_flg_search_no_colr => &["bs", "search", "rust", "--no-colr"] => "--no-color",
    clap_flg_fetch_timeot => &["bs", "fetch", "https://example.com", "--timeot"] => "--timeout",
    clap_flg_reddit_subreddt => &["bs", "reddit", "rust", "--subreddt"] => "--subreddit",
    clap_flg_jobs_countri => &["bs", "jobs", "rust", "--countri"] => "--country",
    clap_flg_jobs_ats_onl => &["bs", "jobs", "rust", "--ats-onl"] => "--ats-only",
    clap_flg_docs_ecosystm => &["bs", "docs", "tokio", "--ecosystm"] => "--ecosystem",
    clap_flg_pkg_ecosystm => &["bs", "pkg", "serde", "--ecosystm"] => "--ecosystem",
    clap_flg_news_fed => &["bs", "news", "rust", "--fed"] => "--feed",
    clap_flg_papers_extrct => &["bs", "papers", "llm", "--extrct"] => "--extract",
    clap_flg_books_open_acces => &["bs", "books", "rust", "--open-acces"] => "--open-access",
    clap_flg_fonts_paring => &["bs", "fonts", "inter", "--paring"] => "--pairing",
    clap_flg_colors_schem => &["bs", "colors", "#ff0000", "--schem"] => "--scheme",
    clap_flg_ui_framewrk => &["bs", "ui", "button", "--framewrk"] => "--framework",
    clap_flg_maps_overpass => &["bs", "maps", "cafe", "--overpass-q"] => "--overpass-ql",
    clap_flg_startups_open_onl => &["bs", "startups", "ai", "--open-onl"] => "--open-only",
    clap_flg_audit_max_graph => &["bs", "audit", "https://example.com", "--max-graph-pag"] => "--max-graph-pages",
    clap_flg_research_per_doman => &["bs", "research", "rust", "--per-doman"] => "--per-domain",
    clap_flg_osint_ioc_windw => &["bs", "osint", "example.com", "--ioc-windw"] => "--ioc-window",
}

#[test]
fn clap_missing_value_for_typed_flags() {
    let (err, owned) = parse_clap_err(&["bs", "search", "rust", "--limit"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "MISSING_VALUE");
    assert_eq!(env.error.field.as_deref(), Some("--limit <LIMIT>"));
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_invalid_value_for_limit_non_numeric() {
    let (err, owned) = parse_clap_err(&["bs", "search", "rust", "--limit", "abc"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "INVALID_VALUE");
    assert_eq!(env.error.field.as_deref(), Some("--limit <LIMIT>"));
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_invalid_value_for_fetch_timeout_non_numeric() {
    let (err, owned) = parse_clap_err(&["bs", "fetch", "https://example.com", "--timeout", "xyz"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "INVALID_VALUE");
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_missing_required_arg_search() {
    let (err, owned) = parse_clap_err(&["bs", "search"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "MISSING_REQUIRED_ARG");
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_missing_required_arg_fetch() {
    let (err, owned) = parse_clap_err(&["bs", "fetch"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "MISSING_REQUIRED_ARG");
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_missing_required_arg_extract() {
    let (err, owned) = parse_clap_err(&["bs", "extract"]);
    let env = error_envelope_from_clap_error_for_args(&err, &owned);
    assert_eq!(env.error.code, "MISSING_REQUIRED_ARG");
    assert_eq!(env.exit_code, Some(2));
}

#[test]
fn clap_suggest_from_clap_error_with_extra_flags() {
    let err = clap::Error::raw(
        ErrorKind::UnknownArgument,
        "error: unexpected argument '--my-custm-flag' found\n\nUsage: bs search <QUERY>\n",
    );
    let hint = suggest_from_clap_error_with_flags(&err, &["--my-custom-flag"]);
    assert_eq!(hint.as_deref(), Some("did you mean '--my-custom-flag'?"));
}

#[test]
fn clap_raw_argument_conflict_envelope() {
    let err = clap::Error::raw(
        ErrorKind::ArgumentConflict,
        "error: the argument '--ats-only' cannot be used with '--feeds-only'\n",
    );
    let env = error_envelope_from_clap_error(&err);
    assert_eq!(env.error.code, "FLAG_CONFLICT");
    assert_eq!(env.error.field.as_deref(), Some("--ats-only"));
    assert!(env.error.hint.contains("--ats-only"));
    assert!(env.error.hint.contains("--feeds-only"));
}

#[test]
fn clap_auth_and_sources_subcommand_flag_typos() {
    let auth_err = clap::Error::raw(
        ErrorKind::UnknownArgument,
        "error: unexpected argument '--from-evn' found\n\nUsage: bs auth set\n",
    );
    let auth_env = error_envelope_from_clap_error_for_args(
        &auth_err,
        &[
            "bs".into(),
            "auth".into(),
            "set".into(),
            "--from-evn".into(),
        ],
    );
    assert_eq!(
        auth_env.error.did_you_mean.as_deref(),
        Some(&["--from-env".to_string()][..])
    );

    let src_err = clap::Error::raw(
        ErrorKind::UnknownArgument,
        "error: unexpected argument '--offlin' found\n\nUsage: bs sources list\n",
    );
    let src_env = error_envelope_from_clap_error_for_args(
        &src_err,
        &[
            "bs".into(),
            "sources".into(),
            "list".into(),
            "--offlin".into(),
        ],
    );
    assert_eq!(
        src_env.error.did_you_mean.as_deref(),
        Some(&["--offline".to_string()][..])
    );
}
