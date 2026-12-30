#![forbid(unsafe_code)]
//! Comprehensive deterministic matrix test suite for BYO custom sources and optional auth.
//!
//! Zero ignored tests, zero live network access, zero external test dependencies beyond
//! `bs-cli`'s existing `dev-dependencies` (`tempfile`, `serde_json`, `tokio`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bs_cli::auth_cli::{
    handle_auth_remove, handle_auth_set, handle_auth_status, handle_auth_verify,
};
use bs_cli::custom_source::{
    apply_custom_source_auth, detect_response_format, encode_base64, execute_custom_source,
    parse_custom_source_response, resolve_custom_source_credential, validate_custom_source_full,
};
use bs_cli::sources_cli::{
    SOURCES_SUBCOMMANDS, handle_sources_add, handle_sources_custom_list, handle_sources_remove,
    handle_sources_test, unknown_custom_source_envelope, unknown_sources_subcommand_envelope,
};
use bs_core::auth::{
    ACCOUNT_HASH_HEX_LEN, AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_TAG_LEN, AUTH_ENC_MAGIC,
    AUTH_ENC_VERSION, AuthError, CUSTOM_SOURCE_AUTH_WARNING, ChaCha20Poly1305Cipher, CipherBackend,
    DefaultUnavailableKeyring, KeyringBackend, MAX_SOURCE_ID_LEN, SecretString, SetAuthOptions,
    StorageMode, UnavailableCipher, account_hash, credential_file_stem, credential_fingerprint,
    encrypted_secret_path, generate_master_key, generate_nonce, metadata_path,
    normalize_credential_id, open_auth_enc, plaintext_secret_path, seal_auth_enc, set_auth,
    validate_source_id,
};
use bs_core::error::{BeastError, Result};
use bs_core::fetcher::{
    strip_sensitive_redirect_headers_with, strip_sensitive_redirect_query_params,
};
use bs_core::overlay::{
    CustomSourceAuthMode, CustomSourceFormat, CustomSourceMethod, CustomSourceSpec,
    custom_source_cache_fingerprint, render_json_body_template, render_query_template,
    url_encode_component, validate_custom_source_spec,
};
use bs_core::ssrf::{redact_url_with_params, strip_query_params};
use bs_core::traits::{ExtractFormat, FetchRequest, FetchResponse, Fetcher, HttpMethod};
use bs_mcp::cache::PageCacheKey;
use tempfile::TempDir;

// ============================================================================
// Shared deterministic test doubles
// ============================================================================

#[derive(Default)]
struct MockKeyring {
    available: bool,
    entries: Mutex<HashMap<(String, String), String>>,
}

impl MockKeyring {
    fn available() -> Self {
        Self {
            available: true,
            entries: Mutex::new(HashMap::new()),
        }
    }
}

impl KeyringBackend for MockKeyring {
    fn is_available(&self) -> bool {
        self.available
    }

    fn store_secret(
        &self,
        service: &str,
        account: &str,
        secret: &SecretString,
    ) -> std::result::Result<(), AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        let val = secret
            .expose_secret()
            .map_err(|e| AuthError::InvalidInput(e.to_string()))?
            .to_string();
        self.entries
            .lock()
            .expect("lock mock keyring")
            .insert((service.to_string(), account.to_string()), val);
        Ok(())
    }

    fn load_secret(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<Option<SecretString>, AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        let guard = self.entries.lock().expect("lock mock keyring");
        Ok(guard
            .get(&(service.to_string(), account.to_string()))
            .cloned()
            .map(SecretString::new))
    }

    fn delete_secret(&self, service: &str, account: &str) -> std::result::Result<bool, AuthError> {
        if !self.available {
            return Err(AuthError::KeyringUnavailable("mock offline".to_string()));
        }
        Ok(self
            .entries
            .lock()
            .expect("lock mock keyring")
            .remove(&(service.to_string(), account.to_string()))
            .is_some())
    }
}

#[derive(Clone)]
struct MockFetcher {
    response: std::result::Result<(u16, String, Vec<u8>), String>,
    captured: Arc<Mutex<Vec<FetchRequest>>>,
}

impl MockFetcher {
    fn ok(status: u16, content_type: &str, body: &[u8]) -> Self {
        Self {
            response: Ok((status, content_type.to_string(), body.to_vec())),
            captured: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn http_err(status: u16) -> Self {
        Self {
            response: Err(format!("HTTP:{status}")),
            captured: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn requests(&self) -> Vec<FetchRequest> {
        self.captured.lock().expect("lock captured").clone()
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        let url = request.url.clone();
        self.captured.lock().expect("lock captured").push(request);
        match &self.response {
            Ok((status, ct, body)) => Ok(FetchResponse {
                url,
                status: *status,
                content_type: ct.clone(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: body.clone().into(),
                title: None,
                text: None,
                elapsed_ms: 7,
            }),
            Err(tag) => {
                if let Some(code_str) = tag.strip_prefix("HTTP:")
                    && let Ok(code) = code_str.parse::<u16>()
                {
                    return Err(BeastError::HttpStatus(code));
                }
                Err(BeastError::Transport(tag.clone()))
            }
        }
    }
}

fn base_spec(id: &str) -> CustomSourceSpec {
    CustomSourceSpec {
        id: id.to_string(),
        url: Some("https://api.example.com/v1/items".to_string()),
        ..CustomSourceSpec::default()
    }
}

// ============================================================================
// 1. Auth ID validation & Windows-safe stems (~95 tests)
// ============================================================================

macro_rules! valid_source_id_tests {
    ($($name:ident => $input:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(validate_source_id($input).unwrap(), $expected);
            }
        )+
    };
}

valid_source_id_tests! {
    src_id_valid_single_letter => "a", "a";
    src_id_valid_single_digit => "0", "0";
    src_id_valid_single_nine => "9", "9";
    src_id_valid_simple => "myapi", "myapi";
    src_id_valid_hyphen => "my-api", "my-api";
    src_id_valid_underscore => "my_api", "my_api";
    src_id_valid_mixed_sep => "a-b_c-1_2", "a-b_c-1_2";
    src_id_valid_trailing_hyphen => "api-", "api-";
    src_id_valid_trailing_underscore => "api_", "api_";
    src_id_valid_uppercase_norm => "My-API_1", "my-api_1";
    src_id_valid_trimmed => "  acme-news  ", "acme-news";
    src_id_valid_digits_only => "123456", "123456";
    src_id_valid_starts_digit => "0source", "0source";
    src_id_valid_double_hyphen => "a--b", "a--b";
    src_id_valid_double_underscore => "a__b", "a__b";
    src_id_valid_github_like => "github-enterprise-1", "github-enterprise-1";
    src_id_valid_jira => "jira_cloud", "jira_cloud";
    src_id_valid_confluence => "confluence-docs", "confluence-docs";
    src_id_valid_rss => "internal-rss", "internal-rss";
    src_id_valid_jobs => "greenhouse-jobs", "greenhouse-jobs";
}

#[test]
fn src_id_length_boundary_1() {
    assert_eq!(validate_source_id("z").unwrap().len(), 1);
}

#[test]
fn src_id_length_boundary_63() {
    let s = "a".repeat(63);
    assert_eq!(validate_source_id(&s).unwrap().len(), 63);
}

#[test]
fn src_id_length_boundary_64() {
    let s = "a".repeat(MAX_SOURCE_ID_LEN);
    assert_eq!(validate_source_id(&s).unwrap().len(), 64);
}

#[test]
fn src_id_length_boundary_65_rejected() {
    let s = "a".repeat(65);
    assert!(validate_source_id(&s).is_err());
}

#[test]
fn src_id_length_boundary_128_rejected() {
    let s = "b".repeat(128);
    assert!(validate_source_id(&s).is_err());
}

macro_rules! invalid_source_id_tests {
    ($($name:ident => $input:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert!(validate_source_id($input).is_err(), "expected {:?} to fail", $input);
            }
        )+
    };
}

invalid_source_id_tests! {
    src_id_bad_empty => "";
    src_id_bad_whitespace => "   ";
    src_id_bad_tab => "\t";
    src_id_bad_newline => "\n";
    src_id_bad_leading_hyphen => "-api";
    src_id_bad_leading_underscore => "_api";
    src_id_bad_leading_dot => ".api";
    src_id_bad_dot_inside => "my.api";
    src_id_bad_trailing_dot => "api.";
    src_id_bad_colon => "source:api";
    src_id_bad_double_colon => "a::b";
    src_id_bad_slash => "a/b";
    src_id_bad_backslash => "a\\b";
    src_id_bad_traversal_posix => "../etc/passwd";
    src_id_bad_traversal_win => "..\\windows";
    src_id_bad_traversal_mid => "foo/../bar";
    src_id_bad_space_inside => "my api";
    src_id_bad_at_sign => "user@host";
    src_id_bad_question => "api?q=1";
    src_id_bad_hash => "api#frag";
    src_id_bad_percent => "api%20id";
    src_id_bad_star => "api*";
    src_id_bad_dollar => "$api";
    src_id_bad_null => "api\0id";
    src_id_bad_crlf => "api\r\n";
    src_id_bad_unicode_e_acute => "café";
    src_id_bad_unicode_cjk => "ソース";
    src_id_bad_unicode_emoji => "api🚀";
    src_id_bad_plus => "a+b";
    src_id_bad_equals => "a=b";
    src_id_bad_tilde => "~api";
    src_id_bad_semicolon => "a;b";
    src_id_bad_pipe => "a|b";
    src_id_bad_angle => "<a>";
    src_id_bad_quote => "\"api\"";
    src_id_bad_single_quote => "'api'";
}

macro_rules! normalize_cred_id_ok_tests {
    ($($name:ident => $input:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_credential_id($input).unwrap(), $expected);
            }
        )+
    };
}

normalize_cred_id_ok_tests! {
    cred_norm_x => "x", "x";
    cred_norm_x_upper => "X", "x";
    cred_norm_twitter => "twitter", "x";
    cred_norm_twitter_upper => "Twitter", "x";
    cred_norm_instagram => "instagram", "instagram";
    cred_norm_insta => "insta", "instagram";
    cred_norm_linkedin => "linkedin", "linkedin";
    cred_norm_facebook => "facebook", "facebook";
    cred_norm_tiktok => "tiktok", "tiktok";
    cred_norm_trimmed_social => "  linkedin  ", "linkedin";
    cred_norm_prefixed_custom => "source:my-api", "source:my-api";
    cred_norm_prefixed_upper => "SOURCE:MY-API", "source:my-api";
    cred_norm_prefixed_mixed => "Source:Acme_Jobs-1", "source:acme_jobs-1";
    cred_norm_prefixed_custom_hyphen => "source:acme-news", "source:acme-news";
    cred_norm_prefixed_custom_upper_us => "source:ACME_API", "source:acme_api";
    cred_norm_prefixed_x_is_custom => "source:x", "source:x";
    cred_norm_prefixed_youtube_is_custom => "source:youtube", "source:youtube";
    cred_norm_trimmed_custom => "  source:feeds_1  ", "source:feeds_1";
}

macro_rules! normalize_cred_id_err_tests {
    ($($name:ident => $input:expr, $code:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let err = normalize_credential_id($input).unwrap_err();
                assert_eq!(err.code(), $code);
            }
        )+
    };
}

normalize_cred_id_err_tests! {
    cred_reject_youtube => "youtube", "UNSUPPORTED_PLATFORM";
    cred_reject_youtube_upper => "YOUTUBE", "UNSUPPORTED_PLATFORM";
    cred_reject_youtube_mixed => "YouTube", "UNSUPPORTED_PLATFORM";
    cred_reject_yt => "yt", "UNSUPPORTED_PLATFORM";
    cred_reject_yt_upper => "YT", "UNSUPPORTED_PLATFORM";
    cred_reject_yt_trimmed => "  yt  ", "UNSUPPORTED_PLATFORM";
    cred_reject_empty => "", "INVALID_ARGS";
    cred_reject_source_empty => "source:", "INVALID_ARGS";
    cred_reject_source_double_colon => "source:a:b", "INVALID_ARGS";
    cred_reject_source_traversal => "source:../secret", "INVALID_ARGS";
    cred_reject_bare_traversal => "../secret", "INVALID_ARGS";
    cred_reject_bare_backslash => "a\\b", "INVALID_ARGS";
    cred_reject_source_unicode => "source:café", "INVALID_ARGS";
    cred_reject_source_leading_hyphen => "source:-bad", "INVALID_ARGS";
    cred_reject_source_65 => "source:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "INVALID_ARGS";
}

macro_rules! stem_and_path_tests {
    ($($name:ident => $canonical:expr, $expected_stem:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let stem = credential_file_stem($canonical);
                assert_eq!(stem, $expected_stem);
                assert!(!stem.contains(':'), "Windows-safe stem must not contain ':'");
                let tmp = TempDir::new().unwrap();
                assert!(metadata_path(tmp.path(), $canonical).ends_with(format!("{stem}.meta.json")));
                assert!(plaintext_secret_path(tmp.path(), $canonical).ends_with(format!("{stem}.secret")));
                assert!(encrypted_secret_path(tmp.path(), $canonical).ends_with(format!("{stem}.auth.enc")));
            }
        )+
    };
}

stem_and_path_tests! {
    stem_social_x => "x", "x";
    stem_social_instagram => "instagram", "instagram";
    stem_social_linkedin => "linkedin", "linkedin";
    stem_social_facebook => "facebook", "facebook";
    stem_social_tiktok => "tiktok", "tiktok";
    stem_custom_simple => "source:demo", "source__demo";
    stem_custom_hyphen => "source:acme-jobs", "source__acme-jobs";
    stem_custom_underscore => "source:my_feed", "source__my_feed";
    stem_custom_digits => "source:0123", "source__0123";
    stem_custom_nested_underscore => "source:a__b", "source__a__b";
}

// ============================================================================
// 2. CustomSourceSpec validation matrix (~165 tests)
// ============================================================================

macro_rules! spec_matrix_tests {
    ($($name:ident => $auth:expr, $fmt:expr, $method:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("matrix-src");
                spec.auth = $auth;
                spec.format = $fmt;
                spec.method = $method;
                if $auth == CustomSourceAuthMode::Header {
                    spec.header_name = Some("X-Custom-Key".to_string());
                }
                if $auth == CustomSourceAuthMode::QueryParam {
                    spec.param_name = Some("token".to_string());
                }
                if $auth != CustomSourceAuthMode::None {
                    spec.auth_ref = Some("source:matrix-src".to_string());
                }
                assert!(validate_custom_source_spec(&spec).is_ok(), "spec failed: {spec:?}");
            }
        )+
    };
}

spec_matrix_tests! {
    // auth = None (12)
    spec_none_auto_get => CustomSourceAuthMode::None, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_none_auto_post => CustomSourceAuthMode::None, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_none_json_get => CustomSourceAuthMode::None, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_none_json_post => CustomSourceAuthMode::None, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_none_rss_get => CustomSourceAuthMode::None, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_none_rss_post => CustomSourceAuthMode::None, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_none_atom_get => CustomSourceAuthMode::None, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_none_atom_post => CustomSourceAuthMode::None, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_none_html_get => CustomSourceAuthMode::None, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_none_html_post => CustomSourceAuthMode::None, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_none_text_get => CustomSourceAuthMode::None, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_none_text_post => CustomSourceAuthMode::None, CustomSourceFormat::Text, CustomSourceMethod::Post;
    // auth = Bearer (12)
    spec_bearer_auto_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_bearer_auto_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_bearer_json_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_bearer_json_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_bearer_rss_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_bearer_rss_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_bearer_atom_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_bearer_atom_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_bearer_html_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_bearer_html_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_bearer_text_get => CustomSourceAuthMode::Bearer, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_bearer_text_post => CustomSourceAuthMode::Bearer, CustomSourceFormat::Text, CustomSourceMethod::Post;
    // auth = Header (12)
    spec_header_auto_get => CustomSourceAuthMode::Header, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_header_auto_post => CustomSourceAuthMode::Header, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_header_json_get => CustomSourceAuthMode::Header, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_header_json_post => CustomSourceAuthMode::Header, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_header_rss_get => CustomSourceAuthMode::Header, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_header_rss_post => CustomSourceAuthMode::Header, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_header_atom_get => CustomSourceAuthMode::Header, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_header_atom_post => CustomSourceAuthMode::Header, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_header_html_get => CustomSourceAuthMode::Header, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_header_html_post => CustomSourceAuthMode::Header, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_header_text_get => CustomSourceAuthMode::Header, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_header_text_post => CustomSourceAuthMode::Header, CustomSourceFormat::Text, CustomSourceMethod::Post;
    // auth = Basic (12)
    spec_basic_auto_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_basic_auto_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_basic_json_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_basic_json_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_basic_rss_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_basic_rss_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_basic_atom_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_basic_atom_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_basic_html_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_basic_html_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_basic_text_get => CustomSourceAuthMode::Basic, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_basic_text_post => CustomSourceAuthMode::Basic, CustomSourceFormat::Text, CustomSourceMethod::Post;
    // auth = QueryParam (12)
    spec_qparam_auto_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_qparam_auto_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_qparam_json_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_qparam_json_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_qparam_rss_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_qparam_rss_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_qparam_atom_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_qparam_atom_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_qparam_html_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_qparam_html_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_qparam_text_get => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_qparam_text_post => CustomSourceAuthMode::QueryParam, CustomSourceFormat::Text, CustomSourceMethod::Post;
    // auth = Cookie (12)
    spec_cookie_auto_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Auto, CustomSourceMethod::Get;
    spec_cookie_auto_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Auto, CustomSourceMethod::Post;
    spec_cookie_json_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Json, CustomSourceMethod::Get;
    spec_cookie_json_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Json, CustomSourceMethod::Post;
    spec_cookie_rss_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Rss, CustomSourceMethod::Get;
    spec_cookie_rss_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Rss, CustomSourceMethod::Post;
    spec_cookie_atom_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Atom, CustomSourceMethod::Get;
    spec_cookie_atom_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Atom, CustomSourceMethod::Post;
    spec_cookie_html_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Html, CustomSourceMethod::Get;
    spec_cookie_html_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Html, CustomSourceMethod::Post;
    spec_cookie_text_get => CustomSourceAuthMode::Cookie, CustomSourceFormat::Text, CustomSourceMethod::Get;
    spec_cookie_text_post => CustomSourceAuthMode::Cookie, CustomSourceFormat::Text, CustomSourceMethod::Post;
}

macro_rules! spec_domain_tests {
    ($($name:ident => $domain:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("domain-src");
                spec.domain = Some($domain.to_string());
                assert!(validate_custom_source_spec(&spec).is_ok());
            }
        )+
    };
}

spec_domain_tests! {
    spec_domain_news => "news";
    spec_domain_jobs => "jobs";
    spec_domain_papers => "papers";
    spec_domain_markets => "markets";
    spec_domain_datasets => "datasets";
    spec_domain_custom => "custom";
    spec_domain_forums => "forums";
    spec_domain_startups => "startups";
    spec_domain_media => "media";
    spec_domain_books => "books";
    spec_domain_apis => "apis";
    spec_domain_legal => "legal";
}

#[test]
fn spec_missing_both_urls_rejected() {
    let spec = CustomSourceSpec {
        id: "no-url".to_string(),
        ..CustomSourceSpec::default()
    };
    let errs = validate_custom_source_spec(&spec).unwrap_err();
    assert!(errs.iter().any(|e| e.contains("url")));
}

#[test]
fn spec_blank_urls_rejected() {
    let spec = CustomSourceSpec {
        id: "blank-url".to_string(),
        url: Some("   ".to_string()),
        query_url: Some("\t".to_string()),
        ..CustomSourceSpec::default()
    };
    assert!(validate_custom_source_spec(&spec).is_err());
}

#[test]
fn spec_query_url_only_valid() {
    let spec = CustomSourceSpec {
        id: "qurl".to_string(),
        query_url: Some("https://api.example.com/search?q={query}&limit={limit}".to_string()),
        ..CustomSourceSpec::default()
    };
    assert!(validate_custom_source_spec(&spec).is_ok());
}

#[test]
fn spec_invalid_id_rejected() {
    let mut spec = base_spec("../evil");
    spec.id = "../evil".to_string();
    assert!(validate_custom_source_spec(&spec).is_err());
}

#[test]
fn spec_header_auth_missing_header_name_rejected() {
    let mut spec = base_spec("hdr");
    spec.auth = CustomSourceAuthMode::Header;
    assert!(validate_custom_source_spec(&spec).is_err());
}

#[test]
fn spec_header_auth_blank_header_name_rejected() {
    let mut spec = base_spec("hdr");
    spec.auth = CustomSourceAuthMode::Header;
    spec.header_name = Some("   ".to_string());
    assert!(validate_custom_source_spec(&spec).is_err());
}

#[test]
fn spec_query_param_auth_missing_param_name_rejected() {
    let mut spec = base_spec("prm");
    spec.auth = CustomSourceAuthMode::QueryParam;
    assert!(validate_custom_source_spec(&spec).is_err());
}

#[test]
fn spec_query_param_auth_blank_param_name_rejected() {
    let mut spec = base_spec("prm");
    spec.auth = CustomSourceAuthMode::QueryParam;
    spec.param_name = Some("  ".to_string());
    assert!(validate_custom_source_spec(&spec).is_err());
}

macro_rules! spec_env_var_tests {
    ($($name:ident => $env_name:expr, $ok:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("env-src");
                spec.api_key_env = Some($env_name.to_string());
                assert_eq!(validate_custom_source_spec(&spec).is_ok(), $ok, "env={:?}", $env_name);
            }
        )+
    };
}

spec_env_var_tests! {
    spec_env_ok_upper => "MY_API_KEY", true;
    spec_env_ok_underscore => "_INTERNAL_KEY", true;
    spec_env_ok_digits => "API_KEY_V2", true;
    spec_env_ok_lower => "my_key", true;
    spec_env_bad_leading_digit => "1KEY", false;
    spec_env_bad_hyphen => "sk-live-1234", false;
    spec_env_bad_dot => "my.api.key", false;
    spec_env_bad_space => "MY KEY", false;
    spec_env_bad_equals => "KEY=VALUE", false;
    spec_env_bad_slash => "PATH/KEY", false;
}

macro_rules! spec_auth_ref_tests {
    ($($name:ident => $auth_ref:expr, $ok:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("ref-src");
                spec.auth_ref = Some($auth_ref.to_string());
                assert_eq!(validate_custom_source_spec(&spec).is_ok(), $ok, "auth_ref={:?}", $auth_ref);
            }
        )+
    };
}

spec_auth_ref_tests! {
    spec_auth_ref_ok_custom => "source:my-api", true;
    spec_auth_ref_ok_upper => "SOURCE:MY-API", true;
    spec_auth_ref_bad_social => "x", false;
    spec_auth_ref_bad_youtube => "youtube", false;
    spec_auth_ref_bad_yt => "yt", false;
    spec_auth_ref_bad_traversal => "source:../x", false;
    spec_auth_ref_bad_colon => "source:a:b", false;
    spec_auth_ref_bad_unicode => "source:café", false;
}

macro_rules! spec_sensitive_header_rejected_tests {
    ($($name:ident => $hdr:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("hdr-rej");
                spec.headers.insert($hdr.to_string(), "raw-secret".to_string());
                let errs = validate_custom_source_spec(&spec).unwrap_err();
                assert!(errs.iter().any(|e| e.contains($hdr)), "errs={errs:?}");
            }
        )+
    };
}

spec_sensitive_header_rejected_tests! {
    spec_hdr_rej_authorization => "Authorization";
    spec_hdr_rej_authorization_lower => "authorization";
    spec_hdr_rej_proxy_auth => "Proxy-Authorization";
    spec_hdr_rej_cookie => "Cookie";
    spec_hdr_rej_cookie_lower => "cookie";
    spec_hdr_rej_x_api_key => "X-Api-Key";
    spec_hdr_rej_x_api_key_upper => "X-API-KEY";
    spec_hdr_rej_api_key => "Api-Key";
    spec_hdr_rej_apikey => "Apikey";
    spec_hdr_rej_auth_key => "Auth-Key";
    spec_hdr_rej_auth_key_lower => "auth-key";
}

macro_rules! spec_safe_header_accepted_tests {
    ($($name:ident => $hdr:expr, $val:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("hdr-ok");
                spec.headers.insert($hdr.to_string(), $val.to_string());
                assert!(validate_custom_source_spec(&spec).is_ok());
            }
        )+
    };
}

spec_safe_header_accepted_tests! {
    spec_hdr_ok_accept => "Accept", "application/json";
    spec_hdr_ok_accept_lang => "Accept-Language", "en-US";
    spec_hdr_ok_user_agent => "User-Agent", "beast-search/0.5";
    spec_hdr_ok_cache => "Cache-Control", "no-cache";
    spec_hdr_ok_client_ver => "X-Client-Version", "1.0";
}

macro_rules! spec_ssrf_url_rejected_tests {
    ($($name:ident => $url:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let spec_u = CustomSourceSpec {
                    id: "ssrf-u".to_string(),
                    url: Some($url.to_string()),
                    ..CustomSourceSpec::default()
                };
                assert!(validate_custom_source_spec(&spec_u).is_err(), "url must fail: {}", $url);
                let spec_q = CustomSourceSpec {
                    id: "ssrf-q".to_string(),
                    query_url: Some($url.to_string()),
                    ..CustomSourceSpec::default()
                };
                assert!(validate_custom_source_spec(&spec_q).is_err(), "query_url must fail: {}", $url);
            }
        )+
    };
}

spec_ssrf_url_rejected_tests! {
    spec_ssrf_localhost => "http://localhost/api";
    spec_ssrf_localhost_dot => "http://localhost./api";
    spec_ssrf_sub_localhost => "http://sub.localhost/api";
    spec_ssrf_127_0_0_1 => "http://127.0.0.1/api";
    spec_ssrf_127_0_0_1_port => "http://127.0.0.1:8080/api";
    spec_ssrf_127_short => "http://127.1/api";
    spec_ssrf_0_0_0_0 => "http://0.0.0.0/api";
    spec_ssrf_10_0_0_1 => "http://10.0.0.1/api";
    spec_ssrf_10_255_255_254 => "http://10.255.255.254/api";
    spec_ssrf_172_16_0_1 => "http://172.16.0.1/api";
    spec_ssrf_172_31_255_254 => "http://172.31.255.254/api";
    spec_ssrf_192_168_0_1 => "http://192.168.0.1/api";
    spec_ssrf_192_168_1_100 => "http://192.168.1.100/api";
    spec_ssrf_169_254_169_254 => "http://169.254.169.254/latest/meta-data/";
    spec_ssrf_azure_wireserver => "http://168.63.129.16/machine";
    spec_ssrf_cgnat => "http://100.64.0.1/api";
    spec_ssrf_ipv6_loopback => "http://[::1]/api";
    spec_ssrf_ipv6_mapped_loop => "http://[::ffff:127.0.0.1]/api";
    spec_ssrf_ipv6_mapped_meta => "http://[::ffff:169.254.169.254]/api";
    spec_ssrf_ipv6_ula_fc => "http://[fc00::1]/api";
    spec_ssrf_ipv6_ula_fd => "http://[fd12:3456::1]/api";
    spec_ssrf_ipv6_link_local => "http://[fe80::1]/api";
    spec_ssrf_userinfo_basic => "https://user:pass@example.com/api";
    spec_ssrf_userinfo_at => "https://example.com@8.8.8.8/api";
    spec_ssrf_ftp => "ftp://example.com/api";
    spec_ssrf_file => "file:///etc/passwd";
    spec_ssrf_gopher => "gopher://127.0.0.1:6379/";
    spec_ssrf_javascript => "javascript:alert(1)";
    spec_ssrf_data => "data:text/html,hi";
    spec_ssrf_hex_ip => "http://0x7f000001/api";
    spec_ssrf_decimal_ip => "http://2130706433/api";
    spec_ssrf_octal_ip => "http://0177.0.0.1/api";
    spec_ssrf_meta_google => "http://metadata.google.internal/computeMetadata/v1/";
    spec_ssrf_local_tld => "http://printer.local/api";
    spec_ssrf_internal_tld => "http://service.internal/api";
}

#[test]
fn spec_is_enabled_defaults_true_and_respects_false() {
    let mut spec = base_spec("en");
    assert!(spec.is_enabled());
    spec.enabled = Some(false);
    assert!(!spec.is_enabled());
    spec.enabled = Some(true);
    assert!(spec.is_enabled());
}

#[test]
fn spec_resolve_target_url_prefers_query_url() {
    let mut spec = base_spec("pref");
    spec.query_url = Some("https://api.example.com/search?q={query}&n={limit}".to_string());
    assert_eq!(
        spec.resolve_target_url("rust lang", 12).as_deref(),
        Some("https://api.example.com/search?q=rust%20lang&n=12")
    );
}

#[test]
fn spec_sensitive_header_and_param_names() {
    let mut spec = base_spec("sens");
    spec.auth = CustomSourceAuthMode::Header;
    spec.header_name = Some("X-Vendor-Key".to_string());
    assert_eq!(spec.sensitive_header_names(), vec!["X-Vendor-Key"]);
    assert!(spec.sensitive_param_names().is_empty());

    spec.auth = CustomSourceAuthMode::QueryParam;
    spec.param_name = Some("vendor_tok".to_string());
    assert!(spec.sensitive_header_names().is_empty());
    assert_eq!(spec.sensitive_param_names(), vec!["vendor_tok"]);
}

// ============================================================================
// 3. url_encode_component, render_query_template, render_json_body_template (~60 tests)
// ============================================================================

macro_rules! url_encode_tests {
    ($($name:ident => $input:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(url_encode_component($input), $expected);
            }
        )+
    };
}

url_encode_tests! {
    urlencode_empty => "", "";
    urlencode_unreserved_alpha => "AZaz", "AZaz";
    urlencode_unreserved_digits => "0123456789", "0123456789";
    urlencode_unreserved_punct => "-_.~", "-_.~";
    urlencode_space => "a b", "a%20b";
    urlencode_plus => "a+b", "a%2Bb";
    urlencode_ampersand => "a&b", "a%26b";
    urlencode_equals => "a=b", "a%3Db";
    urlencode_question => "a?b", "a%3Fb";
    urlencode_hash => "a#b", "a%23b";
    urlencode_slash => "a/b", "a%2Fb";
    urlencode_backslash => "a\\b", "a%5Cb";
    urlencode_colon => "a:b", "a%3Ab";
    urlencode_percent => "100%", "100%25";
    urlencode_at => "a@b", "a%40b";
    urlencode_bang => "hi!", "hi%21";
    urlencode_dollar => "$1", "%241";
    urlencode_single_quote => "'x'", "%27x%27";
    urlencode_double_quote => "\"x\"", "%22x%22";
    urlencode_parens => "(a)", "%28a%29";
    urlencode_star => "a*b", "a%2Ab";
    urlencode_comma => "a,b", "a%2Cb";
    urlencode_semicolon => "a;b", "a%3Bb";
    urlencode_brackets => "[a]", "%5Ba%5D";
    urlencode_angles => "<a>", "%3Ca%3E";
    urlencode_newline => "a\nb", "a%0Ab";
    urlencode_unicode_e_acute => "café", "caf%C3%A9";
    urlencode_unicode_emoji => "🦀", "%F0%9F%A6%80";
    urlencode_unicode_cjk => "検索", "%E6%A4%9C%E7%B4%A2";
}

macro_rules! render_query_tests {
    ($($name:ident => $tpl:expr, $q:expr, $limit:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(render_query_template($tpl, $q, $limit), $expected);
            }
        )+
    };
}

render_query_tests! {
    rqt_basic => "https://api.example.com/s?q={query}&n={limit}", "rust", 10, "https://api.example.com/s?q=rust&n=10";
    rqt_spaces => "https://api.example.com/s?q={query}", "rust async", 5, "https://api.example.com/s?q=rust%20async";
    rqt_amp => "https://api.example.com/s?q={query}&n={limit}", "a&b=c", 3, "https://api.example.com/s?q=a%26b%3Dc&n=3";
    rqt_unicode => "https://api.example.com/s?q={query}", "café", 1, "https://api.example.com/s?q=caf%C3%A9";
    rqt_no_placeholders => "https://api.example.com/static", "ignored", 99, "https://api.example.com/static";
    rqt_repeated_query => "https://api.example.com/s?a={query}&b={query}", "hi there", 1, "https://api.example.com/s?a=hi%20there&b=hi%20there";
    rqt_limit_only => "https://api.example.com/s?limit={limit}", "ignored", 25, "https://api.example.com/s?limit=25";
    rqt_empty_query => "https://api.example.com/s?q={query}&limit={limit}", "", 0, "https://api.example.com/s?q=&limit=0";
    rqt_path_segment => "https://api.example.com/{query}/items", "a/b", 1, "https://api.example.com/a%2Fb/items";
}

macro_rules! render_json_body_tests {
    ($($name:ident => $tpl:expr, $q:expr, $limit:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let rendered = render_json_body_template($tpl, $q, $limit);
                let parsed: serde_json::Value = serde_json::from_str(&rendered)
                    .unwrap_or_else(|e| panic!("invalid JSON {rendered:?}: {e}"));
                if $tpl.contains("\"{query}\"") {
                    assert_eq!(parsed["query"].as_str(), Some($q));
                }
                if $tpl.contains("{limit}") {
                    assert_eq!(parsed["limit"].as_u64(), Some($limit as u64));
                }
            }
        )+
    };
}

render_json_body_tests! {
    rjbt_simple => r#"{"query":"{query}","limit":{limit}}"#, "rust", 10;
    rjbt_quotes => r#"{"query":"{query}","limit":{limit}}"#, "a\"b\"c", 5;
    rjbt_backslash => r#"{"query":"{query}","limit":{limit}}"#, "a\\b\\c", 2;
    rjbt_newline => r#"{"query":"{query}","limit":{limit}}"#, "line1\nline2", 3;
    rjbt_crlf => r#"{"query":"{query}","limit":{limit}}"#, "line1\r\nline2", 4;
    rjbt_tab => r#"{"query":"{query}","limit":{limit}}"#, "col1\tcol2", 6;
    rjbt_unicode => r#"{"query":"{query}","limit":{limit}}"#, "café 🦀 検索", 7;
    rjbt_empty => r#"{"query":"{query}","limit":{limit}}"#, "", 1;
    rjbt_json_injection => r#"{"query":"{query}","limit":{limit}}"#, r#"", "admin": true, "x": ""#, 1;
    rjbt_control_char => r#"{"query":"{query}","limit":{limit}}"#, "a\u{0008}b\u{000c}c", 1;
    rjbt_static_no_placeholders => r#"{"mode":"all"}"#, "ignored", 9;
    rjbt_limit_only => r#"{"limit":{limit}}"#, "ignored", 42;
}

#[test]
fn rjbt_preserves_nested_fields() {
    let tpl = r#"{"q":"{query}","meta":{"limit":{limit}}}"#;
    let out = render_json_body_template(tpl, "test \"q\"", 15);
    let val: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(val["q"], "test \"q\"");
    assert_eq!(val["meta"]["limit"], 15);
}

// ============================================================================
// 4. Redaction & cross-origin redirect stripping (~65 tests)
// ============================================================================

macro_rules! redact_url_param_tests {
    ($($name:ident => $url:expr, $params:expr, $secret:expr, $keep:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let out = redact_url_with_params($url, $params);
                assert!(!out.contains($secret), "secret leaked in {out}");
                if !$keep.is_empty() {
                    assert!(out.contains($keep), "non-secret param missing in {out}");
                }
            }
        )+
    };
}

redact_url_param_tests! {
    redact_single_lower => "https://api.example.com/?q=rust&api_key=TOPSECRET", &["api_key"], "TOPSECRET", "q=rust";
    redact_single_upper_in_url => "https://api.example.com/?q=rust&API_KEY=TOPSECRET", &["api_key"], "TOPSECRET", "q=rust";
    redact_single_mixed_in_param => "https://api.example.com/?q=rust&api_key=TOPSECRET", &["Api_Key"], "TOPSECRET", "q=rust";
    redact_multi_params => "https://api.example.com/?q=go&k1=S1&k2=S2&page=2", &["k1", "k2"], "S1", "page=2";
    redact_multi_params_second => "https://api.example.com/?q=go&k1=S1&k2=S2&page=2", &["k1", "k2"], "S2", "q=go";
    redact_userinfo_and_param => "https://u:PW123@api.example.com/?token=TOK456&q=ok", &["token"], "PW123", "q=ok";
    redact_userinfo_token_gone => "https://u:PW123@api.example.com/?token=TOK456&q=ok", &["token"], "TOK456", "***@";
    redact_fragment_stripped => "https://api.example.com/?q=ok#FRAGSECRET", &[], "FRAGSECRET", "q=ok";
    redact_empty_param_ignored => "https://api.example.com/?q=ok&tok=SEC", &["", "tok"], "SEC", "q=ok";
    redact_malformed_url_fallback => "http://user:BADPW@bad host/?k=BADTOK", &["k"], "BADPW", "***@";
    redact_malformed_query_gone => "http://user:BADPW@bad host/?k=BADTOK", &["k"], "BADTOK", "";
    redact_no_query => "https://api.example.com/clean", &["api_key"], "SECRET", "/clean";
}

macro_rules! strip_query_tests {
    ($($name:ident => $url:expr, $params:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(strip_query_params($url, $params).as_deref(), $expected);
            }
        )+
    };
}

strip_query_tests! {
    stripq_single => "https://api.example.com/?q=rust&key=SEC", &["key"], Some("https://api.example.com/?q=rust");
    stripq_case_insensitive => "https://api.example.com/?q=rust&API_KEY=SEC&p=1", &["api_key"], Some("https://api.example.com/?q=rust&p=1");
    stripq_removes_question_mark => "https://api.example.com/v1?token=SEC", &["token"], Some("https://api.example.com/v1");
    stripq_multi => "https://api.example.com/?a=1&b=2&c=3", &["a", "c"], Some("https://api.example.com/?b=2");
    stripq_empty_params_noop => "https://api.example.com/?a=1", &[], Some("https://api.example.com/?a=1");
    stripq_empty_string_in_params => "https://api.example.com/?a=1&b=2", &["", "a"], Some("https://api.example.com/?b=2");
    stripq_no_query => "https://api.example.com/v1", &["token"], Some("https://api.example.com/v1");
    stripq_invalid_url => "not a url", &["token"], None;
}

macro_rules! strip_redirect_hdr_tests {
    ($($name:ident => $hdr:expr, $custom:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut headers = vec![
                    ($hdr.to_string(), "SUPERSECRET".to_string()),
                    ("Accept".to_string(), "application/json".to_string()),
                ];
                strip_sensitive_redirect_headers_with(&mut headers, $custom);
                assert_eq!(headers, vec![("Accept".to_string(), "application/json".to_string())]);
            }
        )+
    };
}

strip_redirect_hdr_tests! {
    rhdr_authorization => "Authorization", &[];
    rhdr_authorization_lower => "authorization", &[];
    rhdr_proxy_auth => "Proxy-Authorization", &[];
    rhdr_cookie => "Cookie", &[];
    rhdr_x_api_key => "X-Api-Key", &[];
    rhdr_api_key => "Api-Key", &[];
    rhdr_apikey => "Apikey", &[];
    rhdr_auth_key => "Auth-Key", &[];
    rhdr_x_auth_token => "X-Auth-Token", &[];
    rhdr_x_access_token => "X-Access-Token", &[];
    rhdr_x_secret_key => "X-Secret-Key", &[];
    rhdr_x_subscription_token => "X-Subscription-Token", &[];
    rhdr_ocp_apim => "Ocp-Apim-Subscription-Key", &[];
    rhdr_private_token => "Private-Token", &[];
    rhdr_x_gitlab_token => "X-Gitlab-Token", &[];
    rhdr_x_goog_api_key => "X-Goog-Api-Key", &[];
    rhdr_x_vendor_token => "X-Vendor-Token", &[];
    rhdr_x_my_apikey => "X-My-Apikey", &[];
    rhdr_x_foo_secret => "X-Foo-Secret", &[];
    rhdr_x_foo_auth => "X-Foo-Auth", &[];
    rhdr_custom_exact => "X-Partner-Cred", &["X-Partner-Cred"];
    rhdr_custom_lower => "X-Partner-Cred", &["x-partner-cred"];
    rhdr_custom_mixed => "x-partner-cred", &["X-PARTNER-CRED"];
    rhdr_custom_multi => "X-Beta-Header", &["X-Alpha", "x-beta-header"];
}

#[test]
fn rhdr_keeps_benign_headers() {
    let mut headers = vec![
        ("Accept".to_string(), "text/html".to_string()),
        ("Accept-Language".to_string(), "en".to_string()),
        ("User-Agent".to_string(), "bs/0.5".to_string()),
        ("Cache-Control".to_string(), "no-cache".to_string()),
    ];
    let expected = headers.clone();
    strip_sensitive_redirect_headers_with(&mut headers, &["x-vendor-key"]);
    assert_eq!(headers, expected);
}

macro_rules! strip_redirect_qparam_tests {
    ($($name:ident => $param:expr, $custom:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let url = format!("https://other.example/cb?q=rust&{}=SUPERSECRET&page=2", $param);
                let out = strip_sensitive_redirect_query_params(&url, $custom);
                assert!(!out.contains("SUPERSECRET"), "secret leaked for {}: {out}", $param);
                assert!(out.contains("q=rust"));
                assert!(out.contains("page=2"));
            }
        )+
    };
}

strip_redirect_qparam_tests! {
    rq_api_key => "api_key", &[];
    rq_api_key_upper => "API_KEY", &[];
    rq_apikey => "apikey", &[];
    rq_api_dash_key => "api-key", &[];
    rq_key => "key", &[];
    rq_token => "token", &[];
    rq_access_token => "access_token", &[];
    rq_auth => "auth", &[];
    rq_auth_token => "auth_token", &[];
    rq_secret => "secret", &[];
    rq_client_secret => "client_secret", &[];
    rq_password => "password", &[];
    rq_sig => "sig", &[];
    rq_signature => "signature", &[];
    rq_custom_exact => "my_tok", &["my_tok"];
    rq_custom_case => "MY_TOK", &["my_tok"];
    rq_custom_multi => "vendor_k", &["other", "vendor_k"];
}

// ============================================================================
// 5. detect_response_format & parse_custom_source_response (~80 tests)
// ============================================================================

macro_rules! detect_format_tests {
    ($($name:ident => $spec_fmt:expr, $ct:expr, $body:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(detect_response_format($spec_fmt, $ct, $body), $expected);
            }
        )+
    };
}

detect_format_tests! {
    dfmt_override_json => CustomSourceFormat::Json, "text/plain", b"hello", CustomSourceFormat::Json;
    dfmt_override_rss => CustomSourceFormat::Rss, "text/plain", b"hello", CustomSourceFormat::Rss;
    dfmt_override_atom => CustomSourceFormat::Atom, "text/plain", b"hello", CustomSourceFormat::Atom;
    dfmt_override_html => CustomSourceFormat::Html, "application/json", b"{}", CustomSourceFormat::Html;
    dfmt_override_text => CustomSourceFormat::Text, "text/html", b"<html>", CustomSourceFormat::Text;
    dfmt_ct_json => CustomSourceFormat::Auto, "application/json", b"", CustomSourceFormat::Json;
    dfmt_ct_json_charset => CustomSourceFormat::Auto, "Application/JSON; charset=utf-8", b"", CustomSourceFormat::Json;
    dfmt_ct_vnd_json => CustomSourceFormat::Auto, "application/vnd.api+json", b"", CustomSourceFormat::Json;
    dfmt_ct_problem_json => CustomSourceFormat::Auto, "application/problem+json", b"", CustomSourceFormat::Json;
    dfmt_ct_atom => CustomSourceFormat::Auto, "application/atom+xml", b"", CustomSourceFormat::Atom;
    dfmt_ct_rss => CustomSourceFormat::Auto, "application/rss+xml", b"", CustomSourceFormat::Rss;
    dfmt_ct_html => CustomSourceFormat::Auto, "text/html; charset=utf-8", b"", CustomSourceFormat::Html;
    dfmt_ct_xhtml => CustomSourceFormat::Auto, "application/xhtml+xml", b"", CustomSourceFormat::Html;
    dfmt_ct_plain => CustomSourceFormat::Auto, "text/plain", b"{}", CustomSourceFormat::Text;
    dfmt_ct_markdown => CustomSourceFormat::Auto, "text/markdown", b"# hi", CustomSourceFormat::Text;
    dfmt_sniff_obj => CustomSourceFormat::Auto, "", b"  {\"a\":1}", CustomSourceFormat::Json;
    dfmt_sniff_arr => CustomSourceFormat::Auto, "", b"\n[1,2]", CustomSourceFormat::Json;
    dfmt_sniff_atom => CustomSourceFormat::Auto, "application/xml", b"<?xml version=\"1.0\"?><feed></feed>", CustomSourceFormat::Atom;
    dfmt_sniff_rss => CustomSourceFormat::Auto, "application/xml", b"<rss version=\"2.0\"></rss>", CustomSourceFormat::Rss;
    dfmt_sniff_xml_channel => CustomSourceFormat::Auto, "application/xml", b"<?xml version=\"1.0\"?><channel></channel>", CustomSourceFormat::Rss;
    dfmt_sniff_doctype => CustomSourceFormat::Auto, "", b"<!DOCTYPE html><html></html>", CustomSourceFormat::Html;
    dfmt_sniff_html => CustomSourceFormat::Auto, "", b"  <html><body>x</body></html>", CustomSourceFormat::Html;
    dfmt_sniff_text => CustomSourceFormat::Auto, "", b"just plain text", CustomSourceFormat::Text;
    dfmt_sniff_empty => CustomSourceFormat::Auto, "", b"", CustomSourceFormat::Text;
}

macro_rules! json_container_tests {
    ($($name:ident => $key:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let body = format!(r#"{{"{}":[{{"title":"Item 1","url":"https://example.com/1"}}],"extra":true}}"#, $key);
                let spec = base_spec("json-c");
                let (fmt, items, _) = parse_custom_source_response(
                    body.as_bytes(),
                    "application/json",
                    "https://example.com",
                    &spec,
                    10,
                ).unwrap();
                assert_eq!(fmt, CustomSourceFormat::Json);
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].title.as_deref(), Some("Item 1"));
                assert_eq!(items[0].url.as_deref(), Some("https://example.com/1"));
            }
        )+
    };
}

json_container_tests! {
    json_wrap_items => "items";
    json_wrap_results => "results";
    json_wrap_data => "data";
    json_wrap_entries => "entries";
    json_wrap_articles => "articles";
    json_wrap_hits => "hits";
}

#[test]
fn json_top_level_array_and_limit() {
    let body = br#"[{"title":"A"},{"title":"B"},{"title":"C"}]"#;
    let spec = base_spec("arr");
    let (_, items, _) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 2)
            .unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title.as_deref(), Some("A"));
    assert_eq!(items[1].title.as_deref(), Some("B"));
}

#[test]
fn json_alternate_field_aliases() {
    let body = br#"[{"name":"N1","link":"https://example.com/l1","date":"2026-01-01","description":"D1"},{"headline":"H2","href":"https://example.com/l2","published_at":"2026-01-02","body":"B2"},{"title":"T3","url":"https://example.com/l3","pubDate":"2026-01-03","snippet":"S3"}]"#;
    let spec = base_spec("alias");
    let (_, items, _) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 10)
            .unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].title.as_deref(), Some("N1"));
    assert_eq!(items[0].url.as_deref(), Some("https://example.com/l1"));
    assert_eq!(items[0].published.as_deref(), Some("2026-01-01"));
    assert_eq!(items[0].summary.as_deref(), Some("D1"));
    assert_eq!(items[1].title.as_deref(), Some("H2"));
    assert_eq!(items[1].url.as_deref(), Some("https://example.com/l2"));
    assert_eq!(items[1].published.as_deref(), Some("2026-01-02"));
    assert_eq!(items[1].summary.as_deref(), Some("B2"));
    assert_eq!(items[2].title.as_deref(), Some("T3"));
    assert_eq!(items[2].summary.as_deref(), Some("S3"));
}

#[test]
fn json_missing_null_and_wrong_typed_fields() {
    let body = br#"[{"title":null,"url":false,"summary":[]},{"title":42},{"empty":true},{}, "str", 123, null]"#;
    let spec = base_spec("nulls");
    let (_, items, _) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 10)
            .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title.as_deref(), Some("42"));
    assert!(items[0].url.is_none());
}

#[test]
fn json_unmapped_object_falls_back_to_pretty_text() {
    let body = br#"{"status":"healthy","uptime":99}"#;
    let spec = base_spec("raw");
    let (fmt, items, text) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 10)
            .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Json);
    assert!(items.is_empty());
    assert!(text.unwrap().contains("healthy"));
}

#[test]
fn json_malformed_returns_error() {
    let spec = base_spec("badjson");
    let err = parse_custom_source_response(
        b"{not json",
        "application/json",
        "https://example.com",
        &spec,
        10,
    )
    .unwrap_err();
    assert!(err.to_string().contains("invalid JSON"));
}

#[test]
fn json_limit_clamped_to_at_least_one() {
    let body = br#"[{"title":"OnlyOne"},{"title":"Second"}]"#;
    let spec = base_spec("clamp");
    let (_, items, _) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 0)
            .unwrap();
    assert_eq!(items.len(), 1);
}

#[test]
fn rss_2_0_parsing_multiple_items_and_limit() {
    let rss = br#"<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title>
        <item><title>Post 1</title><link>https://example.com/1</link><description>D1</description></item>
        <item><title>Post 2</title><link>https://example.com/2</link><description>D2</description></item>
        <item><title>Post 3</title><link>https://example.com/3</link><description>D3</description></item>
    </channel></rss>"#;
    let spec = base_spec("rss");
    let (fmt, items, _) = parse_custom_source_response(
        rss,
        "application/rss+xml",
        "https://example.com/rss",
        &spec,
        2,
    )
    .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Rss);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title.as_deref(), Some("Post 1"));
    assert_eq!(items[1].title.as_deref(), Some("Post 2"));
}

#[test]
fn atom_1_0_parsing() {
    let atom = br#"<?xml version="1.0" encoding="utf-8"?>
        <feed xmlns="http://www.w3.org/2005/Atom">
            <title>Atom Feed</title>
            <entry>
                <title>Entry One</title>
                <link href="https://example.com/e1"/>
                <id>urn:uuid:1</id>
                <updated>2026-01-01T00:00:00Z</updated>
                <summary>Summary One</summary>
            </entry>
        </feed>"#;
    let spec = base_spec("atom");
    let (fmt, items, _) = parse_custom_source_response(
        atom,
        "application/atom+xml",
        "https://example.com/atom",
        &spec,
        5,
    )
    .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Atom);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title.as_deref(), Some("Entry One"));
    assert_eq!(items[0].url.as_deref(), Some("https://example.com/e1"));
}

#[test]
fn malformed_rss_returns_empty_items_gracefully() {
    let mut spec = base_spec("bad-rss");
    spec.format = CustomSourceFormat::Rss;
    let (fmt, items, _) = parse_custom_source_response(
        b"<rss><broken",
        "application/rss+xml",
        "https://example.com",
        &spec,
        5,
    )
    .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Rss);
    assert!(items.is_empty());
}

#[test]
fn html_css_selector_extracts_links_and_respects_limit() {
    let html = br#"<html><body>
        <a class="hit" href="https://example.com/1">One</a>
        <a class="hit" href="https://example.com/2">Two</a>
        <a class="hit" href="https://example.com/3">Three</a>
    </body></html>"#;
    let mut spec = base_spec("html-css");
    spec.css_selector = Some("a.hit".to_string());
    let (fmt, items, _) =
        parse_custom_source_response(html, "text/html", "https://example.com", &spec, 2).unwrap();
    assert_eq!(fmt, CustomSourceFormat::Html);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].title.as_deref(), Some("One"));
    assert_eq!(items[0].url.as_deref(), Some("https://example.com/1"));
}

#[test]
fn html_default_markdown_extractor_runs_without_selector() {
    let html = br#"<html><head><title>Doc</title></head><body><main><h1>Hello</h1><p>World content here.</p></main></body></html>"#;
    let spec = base_spec("html-md");
    let (fmt, items, text) =
        parse_custom_source_response(html, "text/html", "https://example.com", &spec, 5).unwrap();
    assert_eq!(fmt, CustomSourceFormat::Html);
    assert!(items.is_empty());
    let md = text.unwrap();
    assert!(md.contains("Hello"));
    assert!(md.contains("World content"));
}

#[test]
fn html_invalid_css_selector_returns_error() {
    let mut spec = base_spec("bad-css");
    spec.css_selector = Some("a[[[invalid".to_string());
    spec.format = CustomSourceFormat::Html;
    assert!(
        parse_custom_source_response(b"<a>x</a>", "text/html", "https://example.com", &spec, 5)
            .is_err()
    );
}

#[test]
fn plain_text_passthrough() {
    let spec = base_spec("txt");
    let (fmt, items, text) = parse_custom_source_response(
        b"hello world",
        "text/plain",
        "https://example.com",
        &spec,
        5,
    )
    .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Text);
    assert!(items.is_empty());
    assert_eq!(text.as_deref(), Some("hello world"));
}

#[test]
fn invalid_utf8_text_lossy_decoding() {
    let spec = base_spec("utf8");
    let (fmt, _, text) = parse_custom_source_response(
        b"ok \xff\xfe end",
        "text/plain",
        "https://example.com",
        &spec,
        5,
    )
    .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Text);
    assert!(text.unwrap().contains("ok "));
}

macro_rules! jq_valid_tests {
    ($($name:ident => $filter:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("jq-ok");
                spec.format = CustomSourceFormat::Json;
                spec.jq = Some($filter.to_string());
                assert!(validate_custom_source_full(&spec).is_ok(), "jq should pass: {}", $filter);
            }
        )+
    };
}

jq_valid_tests! {
    jq_ok_identity => ".";
    jq_ok_items => ".items[]";
    jq_ok_results => ".results[]";
    jq_ok_data_nested => ".data.rows[]";
    jq_ok_index => ".[0]";
    jq_ok_map_title => ".items | map({title: .name})";
    jq_ok_select => ".items[] | select(.active == true)";
    jq_ok_keys => "keys";
    jq_ok_length => ".items | length";
}

macro_rules! jq_invalid_tests {
    ($($name:ident => $filter:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let mut spec = base_spec("jq-bad");
                spec.format = CustomSourceFormat::Json;
                spec.jq = Some($filter.to_string());
                assert!(validate_custom_source_full(&spec).is_err(), "jq must fail: {}", $filter);
            }
        )+
    };
}

jq_invalid_tests! {
    jq_bad_syntax_open_brace => "{foo:";
    jq_bad_syntax_unclosed_bracket => ".items[";
    jq_bad_env => "env.HOME";
    jq_bad_recurse => "..";
    jq_bad_import => "import \"foo\" as bar; .";
    jq_bad_include => "include \"foo\"; .";
    jq_bad_def => "def f: 1; f";
    jq_bad_input => "input";
    jq_bad_inputs => "inputs";
    jq_bad_debug => ". | debug";
    jq_bad_empty_pipe => ". |";
    jq_bad_overlong => &(".".to_string() + &" | .".repeat(600));
}

#[test]
fn jq_filter_transforms_json_items() {
    let body = br#"{"payload":{"records":[{"name":"Alpha","link":"https://example.com/a"}]}}"#;
    let mut spec = base_spec("jq-run");
    spec.format = CustomSourceFormat::Json;
    spec.jq = Some(".payload.records[]".to_string());
    let (fmt, items, _) =
        parse_custom_source_response(body, "application/json", "https://example.com", &spec, 5)
            .unwrap();
    assert_eq!(fmt, CustomSourceFormat::Json);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title.as_deref(), Some("Alpha"));
}

// ============================================================================
// 6. PageCacheKey::for_custom_source & fingerprint isolation (~40 tests)
// ============================================================================

#[test]
fn cache_key_identical_inputs_match() {
    let a = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "bearer:hash1",
        ExtractFormat::Text,
        Some(".items[]"),
    );
    let b = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "bearer:hash1",
        ExtractFormat::Text,
        Some(".items[]"),
    );
    assert_eq!(a, b);
}

#[test]
fn cache_key_trimmed_filter_matches() {
    let a = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "fp",
        ExtractFormat::Text,
        Some("  .items[]  "),
    );
    let b = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "fp",
        ExtractFormat::Text,
        Some(".items[]"),
    );
    assert_eq!(a, b);
}

#[test]
fn cache_key_empty_and_none_filter_match() {
    let a = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "fp",
        ExtractFormat::Text,
        None,
    );
    let b = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        "fp",
        ExtractFormat::Text,
        Some("   "),
    );
    assert_eq!(a, b);
}

#[test]
fn cache_key_never_embeds_raw_auth_fingerprint() {
    let raw = "bearer:super_sensitive_token_marker";
    let k = PageCacheKey::for_custom_source(
        "https://api.example.com/x",
        raw,
        ExtractFormat::Text,
        Some(".secret_field"),
    );
    assert!(!k.url.contains(raw));
    assert!(!k.url.contains("super_sensitive_token_marker"));
    assert!(!k.url.contains(".secret_field"));
}

macro_rules! cache_key_diff_tests {
    ($($name:ident => ($u1:expr, $a1:expr, $f1:expr, $q1:expr), ($u2:expr, $a2:expr, $f2:expr, $q2:expr));+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let k1 = PageCacheKey::for_custom_source($u1, $a1, $f1, $q1);
                let k2 = PageCacheKey::for_custom_source($u2, $a2, $f2, $q2);
                assert_ne!(k1, k2);
            }
        )+
    };
}

cache_key_diff_tests! {
    ck_diff_url => ("https://a.example/1", "fp", ExtractFormat::Text, None), ("https://a.example/2", "fp", ExtractFormat::Text, None);
    ck_diff_auth => ("https://a.example/1", "fp1", ExtractFormat::Text, None), ("https://a.example/1", "fp2", ExtractFormat::Text, None);
    ck_diff_fmt_md_text => ("https://a.example/1", "fp", ExtractFormat::Markdown, None), ("https://a.example/1", "fp", ExtractFormat::Text, None);
    ck_diff_fmt_md_html => ("https://a.example/1", "fp", ExtractFormat::Markdown, None), ("https://a.example/1", "fp", ExtractFormat::Html, None);
    ck_diff_fmt_text_html => ("https://a.example/1", "fp", ExtractFormat::Text, None), ("https://a.example/1", "fp", ExtractFormat::Html, None);
    ck_diff_filter_none_some => ("https://a.example/1", "fp", ExtractFormat::Text, None), ("https://a.example/1", "fp", ExtractFormat::Text, Some(".a[]"));
    ck_diff_filter_a_b => ("https://a.example/1", "fp", ExtractFormat::Text, Some(".a[]")), ("https://a.example/1", "fp", ExtractFormat::Text, Some(".b[]"));
    ck_diff_scheme => ("https://a.example/1", "fp", ExtractFormat::Text, None), ("http://a.example/1", "fp", ExtractFormat::Text, None);
    ck_diff_auth_case => ("https://a.example/1", "FP", ExtractFormat::Text, None), ("https://a.example/1", "fp", ExtractFormat::Text, None);
    ck_diff_empty_auth => ("https://a.example/1", "", ExtractFormat::Text, None), ("https://a.example/1", "none", ExtractFormat::Text, None);
}

#[test]
fn fingerprint_deterministic_and_64_hex() {
    let spec = base_spec("fp-det");
    let a = custom_source_cache_fingerprint(&spec, Some("abcd"));
    let b = custom_source_cache_fingerprint(&spec, Some("abcd"));
    assert_eq!(a, b);
    assert_eq!(a.len(), 64);
    assert!(
        a.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
}

macro_rules! fingerprint_field_isolation_tests {
    ($($name:ident => $mutate:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let s1 = base_spec("fp-iso");
                let mut s2 = base_spec("fp-iso");
                let f: fn(&mut CustomSourceSpec) = $mutate;
                f(&mut s2);
                assert_ne!(
                    custom_source_cache_fingerprint(&s1, Some("h1")),
                    custom_source_cache_fingerprint(&s2, Some("h1"))
                );
            }
        )+
    };
}

fingerprint_field_isolation_tests! {
    fp_diff_id => |s| s.id = "fp-iso-2".to_string();
    fp_diff_method => |s| s.method = CustomSourceMethod::Post;
    fp_diff_auth_bearer => |s| s.auth = CustomSourceAuthMode::Bearer;
    fp_diff_auth_basic => |s| s.auth = CustomSourceAuthMode::Basic;
    fp_diff_auth_cookie => |s| s.auth = CustomSourceAuthMode::Cookie;
    fp_diff_header_name => |s| s.header_name = Some("X-Other".to_string());
    fp_diff_param_name => |s| s.param_name = Some("api_key".to_string());
    fp_diff_format_json => |s| s.format = CustomSourceFormat::Json;
    fp_diff_format_rss => |s| s.format = CustomSourceFormat::Rss;
    fp_diff_format_atom => |s| s.format = CustomSourceFormat::Atom;
    fp_diff_format_html => |s| s.format = CustomSourceFormat::Html;
    fp_diff_format_text => |s| s.format = CustomSourceFormat::Text;
    fp_diff_jq => |s| s.jq = Some(".items[]".to_string());
    fp_diff_css => |s| s.css_selector = Some("article".to_string());
}

#[test]
fn fp_diff_cred_hash_and_never_leaks_hash() {
    let spec = base_spec("fp-cred");
    let fp1 = custom_source_cache_fingerprint(&spec, Some("deadbeef"));
    let fp2 = custom_source_cache_fingerprint(&spec, Some("cafebabe"));
    let fp3 = custom_source_cache_fingerprint(&spec, None);
    assert_ne!(fp1, fp2);
    assert_ne!(fp1, fp3);
    assert!(!fp1.contains("deadbeef"));
}

// ============================================================================
// 7. encode_base64 RFC 4648 vectors & account_hash / credential_fingerprint (~40 tests)
// ============================================================================

macro_rules! base64_rfc4648_tests {
    ($($name:ident => $input:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(encode_base64($input), $expected);
            }
        )+
    };
}

base64_rfc4648_tests! {
    b64_rfc_empty => b"", "";
    b64_rfc_f => b"f", "Zg==";
    b64_rfc_fo => b"fo", "Zm8=";
    b64_rfc_foo => b"foo", "Zm9v";
    b64_rfc_foob => b"foob", "Zm9vYg==";
    b64_rfc_fooba => b"fooba", "Zm9vYmE=";
    b64_rfc_foobar => b"foobar", "Zm9vYmFy";
    b64_user_pass => b"user:pass", "dXNlcjpwYXNz";
    b64_api_key_colon => b"sk_test_123:", "c2tfdGVzdF8xMjM6";
    b64_single_zero => b"\x00", "AA==";
    b64_two_zeros => b"\x00\x00", "AAA=";
    b64_three_zeros => b"\x00\x00\x00", "AAAA";
    b64_single_ff => b"\xff", "/w==";
    b64_two_ff => b"\xff\xff", "//8=";
    b64_three_ff => b"\xff\xff\xff", "////";
    b64_plus_slash => b"\xfb\xff\xbf", "+/+/";
    b64_hello_world => b"Hello, World!", "SGVsbG8sIFdvcmxkIQ==";
    b64_utf8 => "café".as_bytes(), "Y2Fmw6k=";
}

#[test]
fn b64_length_always_multiple_of_4() {
    for len in 0..=32 {
        let data: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let encoded = encode_base64(&data);
        assert_eq!(encoded.len() % 4, 0, "len={len}");
    }
}

macro_rules! account_hash_tests {
    ($($name:ident => $a:expr, $b:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let ha = account_hash($a);
                let hb = account_hash($b);
                assert_eq!(ha.len(), ACCOUNT_HASH_HEX_LEN);
                assert_eq!(ha, account_hash($a));
                assert!(ha.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
                assert_ne!(ha, hb);
            }
        )+
    };
}

account_hash_tests! {
    ah_diff_basic => b"secret-1", b"secret-2";
    ah_diff_case => b"Secret", b"secret";
    ah_diff_whitespace => b"tok", b"tok ";
    ah_diff_empty_vs_zero => b"", b"\x00";
    ah_diff_prefix => b"sk_live_abc", b"sk_live_abd";
    ah_diff_len => b"a", b"aa";
}

#[test]
fn credential_fingerprint_reads_metadata_without_secret() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    assert!(credential_fingerprint(dir.path(), "source:my-api").is_none());
    let secret = SecretString::new("super-secret-value-999");
    let status = set_auth(
        dir.path(),
        "source:my-api",
        &secret,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let fp = credential_fingerprint(dir.path(), "source:my-api").unwrap();
    assert_eq!(Some(fp.clone()), status.account_hash);
    assert_eq!(fp, account_hash(b"super-secret-value-999"));
    assert!(!fp.contains("super-secret"));
    // Bare unknown IDs are rejected; explicit case-insensitive source: prefix resolves
    assert!(credential_fingerprint(dir.path(), "my-api").is_none());
    assert_eq!(
        credential_fingerprint(dir.path(), "SOURCE:MY-API"),
        Some(fp)
    );
    // Invalid ID returns None
    assert!(credential_fingerprint(dir.path(), "../bad").is_none());
}

// ============================================================================
// 8. Async execute_custom_source with MockFetcher (~35 tests)
// ============================================================================

#[tokio::test]
async fn exec_http_200_json() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let fetcher = MockFetcher::ok(
        200,
        "application/json",
        br#"{"items":[{"title":"Rust News","url":"https://rust-lang.org"}]}"#,
    );
    let res = execute_custom_source(&base_spec("j200"), "rust", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.status, 200);
    assert_eq!(res.detected_format, "json");
    assert_eq!(res.items.len(), 1);
    assert_eq!(res.source_id, "j200");
    assert_eq!(res.cache_fingerprint.len(), 64);
}

#[tokio::test]
async fn exec_http_200_rss() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let rss = br#"<?xml version="1.0"?><rss version="2.0"><channel><title>T</title><item><title>Rss1</title><link>https://example.com/1</link></item></channel></rss>"#;
    let fetcher = MockFetcher::ok(200, "application/rss+xml", rss);
    let res = execute_custom_source(&base_spec("r200"), "", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.status, 200);
    assert_eq!(res.detected_format, "rss");
    assert_eq!(res.items.len(), 1);
}

#[tokio::test]
async fn exec_http_200_atom() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let atom = br#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><title>T</title><entry><title>Atom1</title><link href="https://example.com/a1"/><id>1</id><updated>2026-01-01T00:00:00Z</updated></entry></feed>"#;
    let fetcher = MockFetcher::ok(200, "application/atom+xml", atom);
    let res = execute_custom_source(&base_spec("a200"), "", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.detected_format, "atom");
    assert_eq!(res.items.len(), 1);
}

#[tokio::test]
async fn exec_http_200_html_selector() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let mut spec = base_spec("h200");
    spec.css_selector = Some("a.item".to_string());
    let fetcher = MockFetcher::ok(
        200,
        "text/html",
        br#"<a class="item" href="https://example.com/h">H1</a>"#,
    );
    let res = execute_custom_source(&spec, "", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.detected_format, "html");
    assert_eq!(res.items.len(), 1);
}

#[tokio::test]
async fn exec_http_200_text_empty_body() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let fetcher = MockFetcher::ok(200, "text/plain", b"");
    let res = execute_custom_source(&base_spec("t200"), "", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.status, 200);
    assert_eq!(res.detected_format, "text");
    assert_eq!(res.text.as_deref(), Some(""));
}

#[tokio::test]
async fn exec_http_200_large_text_body() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let big = vec![b'x'; 256 * 1024];
    let fetcher = MockFetcher::ok(200, "text/plain", &big);
    let res = execute_custom_source(&base_spec("tbig"), "", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    assert_eq!(res.text.unwrap().len(), 256 * 1024);
}

macro_rules! exec_http_error_tests {
    ($($name:ident => $status:expr);+ $(;)?) => {
        $(
            #[tokio::test]
            async fn $name() {
                let dir = TempDir::new().unwrap();
                let kr = MockKeyring::available();
                let fetcher = MockFetcher::http_err($status);
                let err = execute_custom_source(&base_spec("err-src"), "q", 5, &fetcher, dir.path(), &kr)
                    .await
                    .unwrap_err();
                assert!(matches!(err, BeastError::HttpStatus($status)), "got {err:?}");
            }
        )+
    };
}

exec_http_error_tests! {
    exec_http_401 => 401;
    exec_http_403 => 403;
    exec_http_404 => 404;
    exec_http_429 => 429;
    exec_http_500 => 500;
    exec_http_502 => 502;
    exec_http_503 => 503;
}

#[tokio::test]
async fn exec_auth_bearer_header_applied() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let sec = SecretString::new("BEARER_TOK_XYZ");
    set_auth(
        dir.path(),
        "source:b-src",
        &sec,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("b-src");
    spec.auth = CustomSourceAuthMode::Bearer;
    spec.auth_ref = Some("source:b-src".to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    let res = execute_custom_source(&spec, "q", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert_eq!(reqs.len(), 1);
    assert!(
        reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer BEARER_TOK_XYZ")
    );
    assert!(
        !serde_json::to_string(&res)
            .unwrap()
            .contains("BEARER_TOK_XYZ")
    );
}

#[tokio::test]
async fn exec_auth_basic_header_applied() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let sec = SecretString::new("user:pass");
    set_auth(
        dir.path(),
        "source:ba-src",
        &sec,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("ba-src");
    spec.auth = CustomSourceAuthMode::Basic;
    spec.auth_ref = Some("source:ba-src".to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    execute_custom_source(&spec, "q", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert!(
        reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Basic dXNlcjpwYXNz")
    );
}

#[tokio::test]
async fn exec_auth_custom_header_applied() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let sec = SecretString::new("HDR_VAL_99");
    set_auth(
        dir.path(),
        "source:h-src",
        &sec,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("h-src");
    spec.auth = CustomSourceAuthMode::Header;
    spec.header_name = Some("X-Vendor-Key".to_string());
    spec.auth_ref = Some("source:h-src".to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    let res = execute_custom_source(&spec, "q", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert!(
        reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "X-Vendor-Key" && v == "HDR_VAL_99")
    );
    assert!(!serde_json::to_string(&res).unwrap().contains("HDR_VAL_99"));
}

#[tokio::test]
async fn exec_auth_cookie_header_applied() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let sec = SecretString::new("sid=SECRET_COOKIE");
    set_auth(
        dir.path(),
        "source:c-src",
        &sec,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("c-src");
    spec.auth = CustomSourceAuthMode::Cookie;
    spec.auth_ref = Some("source:c-src".to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    let res = execute_custom_source(&spec, "q", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert!(
        reqs[0]
            .headers
            .iter()
            .any(|(k, v)| k == "Cookie" && v == "sid=SECRET_COOKIE")
    );
    assert!(
        !serde_json::to_string(&res)
            .unwrap()
            .contains("SECRET_COOKIE")
    );
}

#[tokio::test]
async fn exec_auth_query_param_applied_and_redacted_in_result() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let sec = SecretString::new("QP_SUPER_SECRET");
    set_auth(
        dir.path(),
        "source:qp-src",
        &sec,
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("qp-src");
    spec.query_url = Some("https://api.example.com/search?q={query}&limit={limit}".to_string());
    spec.auth = CustomSourceAuthMode::QueryParam;
    spec.param_name = Some("vendor_key".to_string());
    spec.auth_ref = Some("source:qp-src".to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    let res = execute_custom_source(&spec, "rust", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert!(reqs[0].url.contains("vendor_key=QP_SUPER_SECRET"));
    assert!(!res.url.contains("QP_SUPER_SECRET"));
    assert!(res.url.contains("q=rust"));
    assert!(
        !serde_json::to_string(&res)
            .unwrap()
            .contains("QP_SUPER_SECRET")
    );
}

#[tokio::test]
async fn exec_post_method_renders_escaped_json_body() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let mut spec = base_spec("post-src");
    spec.method = CustomSourceMethod::Post;
    spec.body_template = Some(r#"{"query":"{query}","limit":{limit}}"#.to_string());
    let fetcher = MockFetcher::ok(200, "application/json", b"[]");
    execute_custom_source(&spec, "rust \"async\"", 8, &fetcher, dir.path(), &kr)
        .await
        .unwrap();
    let reqs = fetcher.requests();
    assert_eq!(reqs[0].method, HttpMethod::Post);
    assert_eq!(reqs[0].content_type.as_deref(), Some("application/json"));
    let body_str = String::from_utf8(reqs[0].body.clone().unwrap()).unwrap();
    let val: serde_json::Value = serde_json::from_str(&body_str).unwrap();
    assert_eq!(val["query"], "rust \"async\"");
    assert_eq!(val["limit"], 8);
}

#[tokio::test]
async fn exec_ssrf_url_rejected_without_invoking_fetcher() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let spec = CustomSourceSpec {
        id: "evil".to_string(),
        url: Some("http://169.254.169.254/latest/meta-data/".to_string()),
        ..CustomSourceSpec::default()
    };
    let fetcher = MockFetcher::ok(200, "text/plain", b"never");
    let err = execute_custom_source(&spec, "q", 5, &fetcher, dir.path(), &kr)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("invalid custom source"));
    assert!(fetcher.requests().is_empty());
}

#[test]
fn resolve_credential_prefers_auth_ref_over_env() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    set_auth(
        dir.path(),
        "source:pref",
        &SecretString::new("from-keyring"),
        SetAuthOptions::default(),
        &kr,
    )
    .unwrap();
    let mut spec = base_spec("pref");
    spec.auth = CustomSourceAuthMode::Bearer;
    spec.auth_ref = Some("source:pref".to_string());
    spec.api_key_env = Some("MY_KEY".to_string());
    let sec =
        resolve_custom_source_credential(&spec, dir.path(), &kr, |_| Some("from-env".to_string()))
            .unwrap()
            .unwrap();
    assert_eq!(sec.expose_secret().unwrap(), "from-keyring");
}

#[test]
fn resolve_credential_falls_back_to_env_when_auth_ref_absent() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let mut spec = base_spec("envfb");
    spec.auth = CustomSourceAuthMode::Bearer;
    spec.auth_ref = Some("source:envfb".to_string());
    spec.api_key_env = Some("MY_KEY".to_string());
    let sec = resolve_custom_source_credential(&spec, dir.path(), &kr, |k| {
        (k == "MY_KEY").then(|| "from-env".to_string())
    })
    .unwrap()
    .unwrap();
    assert_eq!(sec.expose_secret().unwrap(), "from-env");
}

#[test]
fn resolve_credential_none_when_auth_mode_is_none() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let spec = base_spec("noauth");
    let sec = resolve_custom_source_credential(&spec, dir.path(), &kr, |_| {
        Some("should-not-read".to_string())
    })
    .unwrap();
    assert!(sec.is_none());
}

#[test]
fn resolve_credential_unavailable_keyring_with_stored_entry_errors() {
    let dir = TempDir::new().unwrap();
    let kr_avail = MockKeyring::available();
    set_auth(
        dir.path(),
        "source:locked",
        &SecretString::new("sec"),
        SetAuthOptions::default(),
        &kr_avail,
    )
    .unwrap();
    let mut spec = base_spec("locked");
    spec.auth = CustomSourceAuthMode::Bearer;
    spec.auth_ref = Some("source:locked".to_string());
    let kr_off = DefaultUnavailableKeyring;
    assert!(resolve_custom_source_credential(&spec, dir.path(), &kr_off, |_| None).is_err());
}

#[test]
fn apply_auth_missing_header_name_or_param_name_errors() {
    let sec = SecretString::new("tok");
    let mut url = "https://api.example.com/v1".to_string();
    let mut hdrs = Vec::new();
    let mut spec = base_spec("miss");
    spec.auth = CustomSourceAuthMode::Header;
    assert!(apply_custom_source_auth(&spec, &sec, &mut url, &mut hdrs).is_err());
    spec.auth = CustomSourceAuthMode::QueryParam;
    assert!(apply_custom_source_auth(&spec, &sec, &mut url, &mut hdrs).is_err());
}

#[test]
fn apply_auth_replaces_existing_authorization_header() {
    let sec = SecretString::new("NEW_TOK");
    let mut url = "https://api.example.com/v1".to_string();
    let mut hdrs = vec![("authorization".to_string(), "Bearer OLD".to_string())];
    let mut spec = base_spec("repl");
    spec.auth = CustomSourceAuthMode::Bearer;
    apply_custom_source_auth(&spec, &sec, &mut url, &mut hdrs).unwrap();
    assert_eq!(hdrs.len(), 1);
    assert_eq!(hdrs[0].1, "Bearer NEW_TOK");
}

// ============================================================================
// 9. ChaCha20Poly1305Cipher / seal_auth_enc / open_auth_enc (~45 tests)
// ============================================================================

macro_rules! aead_roundtrip_tests {
    ($($name:ident => $len:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let cipher = ChaCha20Poly1305Cipher;
                let key = generate_master_key().unwrap();
                let payload: Vec<u8> = (0..$len).map(|i| (i * 31 % 256) as u8).collect();
                let secret = SecretString::from_bytes(payload.clone());
                let blob = seal_auth_enc(&key, "source:rt-test", &secret, &cipher).unwrap();
                assert_eq!(&blob[..AUTH_ENC_MAGIC.len()], AUTH_ENC_MAGIC);
                assert_eq!(blob[AUTH_ENC_MAGIC.len()], AUTH_ENC_VERSION);
                let opened = open_auth_enc(&key, "source:rt-test", &blob, &cipher).unwrap();
                assert_eq!(opened.as_bytes(), payload.as_slice());
            }
        )+
    };
}

aead_roundtrip_tests! {
    aead_rt_0 => 0;
    aead_rt_1 => 1;
    aead_rt_15 => 15;
    aead_rt_16 => 16;
    aead_rt_17 => 17;
    aead_rt_32 => 32;
    aead_rt_64 => 64;
    aead_rt_256 => 256;
    aead_rt_1024 => 1024;
    aead_rt_4096 => 4096;
    aead_rt_65536 => 65536;
}

#[test]
fn aead_fresh_nonces_produce_distinct_blobs() {
    let cipher = ChaCha20Poly1305Cipher;
    let key = generate_master_key().unwrap();
    let sec = SecretString::new("same-secret");
    let b1 = seal_auth_enc(&key, "source:n", &sec, &cipher).unwrap();
    let b2 = seal_auth_enc(&key, "source:n", &sec, &cipher).unwrap();
    assert_ne!(b1, b2);
}

#[test]
fn aead_wrong_key_rejected() {
    let cipher = ChaCha20Poly1305Cipher;
    let k1 = generate_master_key().unwrap();
    let k2 = generate_master_key().unwrap();
    let sec = SecretString::new("secret");
    let blob = seal_auth_enc(&k1, "source:wk", &sec, &cipher).unwrap();
    assert!(open_auth_enc(&k2, "source:wk", &blob, &cipher).is_err());
}

#[test]
fn aead_wrong_platform_aad_rejected() {
    let cipher = ChaCha20Poly1305Cipher;
    let key = generate_master_key().unwrap();
    let sec = SecretString::new("secret");
    let blob = seal_auth_enc(&key, "source:alpha", &sec, &cipher).unwrap();
    assert!(open_auth_enc(&key, "source:beta", &blob, &cipher).is_err());
    assert!(open_auth_enc(&key, "x", &blob, &cipher).is_err());
}

macro_rules! aead_tamper_byte_tests {
    ($($name:ident => $idx:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let cipher = ChaCha20Poly1305Cipher;
                let key = generate_master_key().unwrap();
                let sec = SecretString::new("tamper-proof-secret");
                let mut blob = seal_auth_enc(&key, "source:tp", &sec, &cipher).unwrap();
                blob[$idx] ^= 0x01;
                assert!(open_auth_enc(&key, "source:tp", &blob, &cipher).is_err());
            }
        )+
    };
}

aead_tamper_byte_tests! {
    aead_tamper_magic_0 => 0;
    aead_tamper_magic_1 => 1;
    aead_tamper_magic_2 => 2;
    aead_tamper_magic_3 => 3;
    aead_tamper_version => 4;
    aead_tamper_nonce_first => 5;
    aead_tamper_nonce_last => 16;
    aead_tamper_ct_first => 17;
    aead_tamper_ct_mid => 25;
    aead_tamper_tag_last => 5 + AEAD_NONCE_LEN + 19 + AEAD_TAG_LEN - 1;
}

macro_rules! aead_version_rejected_tests {
    ($($name:ident => $ver:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let cipher = ChaCha20Poly1305Cipher;
                let key = generate_master_key().unwrap();
                let sec = SecretString::new("ver");
                let mut blob = seal_auth_enc(&key, "source:v", &sec, &cipher).unwrap();
                blob[AUTH_ENC_MAGIC.len()] = $ver;
                let err = open_auth_enc(&key, "source:v", &blob, &cipher).unwrap_err();
                assert!(err.to_string().contains("version"));
            }
        )+
    };
}

aead_version_rejected_tests! {
    aead_bad_ver_0 => 0;
    aead_bad_ver_2 => 2;
    aead_bad_ver_99 => 99;
    aead_bad_ver_255 => 255;
}

macro_rules! aead_truncated_tests {
    ($($name:ident => $len:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let cipher = ChaCha20Poly1305Cipher;
                let key = generate_master_key().unwrap();
                let blob = vec![0u8; $len];
                assert!(open_auth_enc(&key, "source:tr", &blob, &cipher).is_err());
            }
        )+
    };
}

aead_truncated_tests! {
    aead_trunc_0 => 0;
    aead_trunc_1 => 1;
    aead_trunc_4 => 4;
    aead_trunc_5 => 5;
    aead_trunc_16 => 16;
    aead_trunc_32 => 32;
}

#[test]
fn aead_direct_invalid_key_and_nonce_lengths() {
    let cipher = ChaCha20Poly1305Cipher;
    let good_key = [7u8; AEAD_KEY_LEN];
    let good_nonce = generate_nonce().unwrap();
    assert!(cipher.encrypt(&[0u8; 16], &good_nonce, b"x", b"").is_err());
    assert!(cipher.encrypt(&good_key, &[0u8; 8], b"x", b"").is_err());
    assert!(
        cipher
            .decrypt(&[0u8; 16], &good_nonce, &[0u8; 20], b"")
            .is_err()
    );
    assert!(
        cipher
            .decrypt(&good_key, &[0u8; 8], &[0u8; 20], b"")
            .is_err()
    );
    assert!(
        cipher
            .decrypt(&good_key, &good_nonce, &[0u8; 4], b"")
            .is_err()
    );
}

#[test]
fn aead_unavailable_cipher_fails_closed() {
    let c = UnavailableCipher;
    assert_eq!(c.name(), "unavailable");
    assert!(c.encrypt(&[0u8; 32], &[0u8; 12], b"x", b"").is_err());
    assert!(c.decrypt(&[0u8; 32], &[0u8; 12], &[0u8; 20], b"").is_err());
}

// ============================================================================
// 10. sources_cli fuzzy did_you_mean & auth_cli custom source flows (~40 tests)
// ============================================================================

macro_rules! unknown_subcommand_fuzzy_tests {
    ($($name:ident => $typo:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let env = unknown_sources_subcommand_envelope($typo);
                assert_eq!(env.error.code, "UNKNOWN_SUBCOMMAND");
                assert!(!env.error.retryable);
                assert_eq!(env.exit_code, Some(2));
                assert!(
                    env.error.did_you_mean.as_ref().is_some_and(|v| v.contains(&$expected.to_string())),
                    "expected {} in {:?}",
                    $expected,
                    env.error.did_you_mean
                );
            }
        )+
    };
}

unknown_subcommand_fuzzy_tests! {
    sub_typo_ad => "ad", "add";
    sub_typo_addd => "addd", "add";
    sub_typo_lst => "lst", "list";
    sub_typo_lsit => "lsit", "list";
    sub_typo_tst => "tst", "test";
    sub_typo_tets => "tets", "test";
    sub_typo_rmove => "rmove", "remove";
    sub_typo_remov => "remov", "remove";
    sub_typo_verfy => "verfy", "verify";
    sub_typo_veirfy => "veirfy", "verify";
    sub_typo_snc => "snc", "sync";
    sub_typo_sycn => "sycn", "sync";
}

#[test]
fn unknown_subcommand_unrelated_lists_supported() {
    let env = unknown_sources_subcommand_envelope("zzzzzzzzzz");
    assert_eq!(env.error.code, "UNKNOWN_SUBCOMMAND");
    for cmd in SOURCES_SUBCOMMANDS {
        assert!(
            env.error.hint.contains(cmd),
            "hint missing {cmd}: {}",
            env.error.hint
        );
    }
}

macro_rules! unknown_source_id_fuzzy_tests {
    ($($name:ident => $typo:expr, $known:expr, $expected:expr);+ $(;)?) => {
        $(
            #[test]
            fn $name() {
                let known: Vec<String> = $known.iter().map(|s| s.to_string()).collect();
                let env = unknown_custom_source_envelope($typo, &known);
                assert_eq!(env.error.code, "SOURCE_NOT_FOUND");
                assert_eq!(env.exit_code, Some(1));
                assert!(
                    env.error.did_you_mean.as_ref().is_some_and(|v| v.contains(&$expected.to_string())),
                    "expected {} in {:?}",
                    $expected,
                    env.error.did_you_mean
                );
            }
        )+
    };
}

unknown_source_id_fuzzy_tests! {
    src_typo_single => "my-newz", &["my-news"], "my-news";
    src_typo_multi => "acme-job", &["my-news", "acme-jobs", "wiki"], "acme-jobs";
    src_typo_swap => "wki", &["wiki", "news"], "wiki";
    src_typo_prefix => "gh-api", &["gh-apis", "jira"], "gh-apis";
    src_typo_missing_char => "confluenc", &["confluence"], "confluence";
}

#[test]
fn unknown_source_id_empty_known_gives_helpful_hint() {
    let env = unknown_custom_source_envelope("anything", &[]);
    assert_eq!(env.error.code, "SOURCE_NOT_FOUND");
    assert!(env.error.hint.contains("bs sources add"));
}

#[test]
fn sources_cli_add_list_remove_roundtrip_human_and_json() {
    let dir = TempDir::new().unwrap();
    let spec = CustomSourceSpec {
        id: "demo-api".to_string(),
        domain: Some("news".to_string()),
        query_url: Some("https://api.example.com/news?q={query}&limit={limit}".to_string()),
        format: CustomSourceFormat::Json,
        ..CustomSourceSpec::default()
    };
    let added = handle_sources_add(dir.path(), spec, false).unwrap();
    assert!(added.contains("demo-api"));
    let listed = handle_sources_custom_list(Some(dir.path()), false);
    assert!(listed.contains("demo-api"));
    let removed = handle_sources_remove(dir.path(), "demo-api", false).unwrap();
    assert!(removed.contains("removed custom source 'demo-api'"));
}

#[test]
fn sources_cli_add_rejects_invalid_spec_json_envelope() {
    let dir = TempDir::new().unwrap();
    let spec = CustomSourceSpec {
        id: "../evil".to_string(),
        url: Some("http://127.0.0.1/bad".to_string()),
        ..CustomSourceSpec::default()
    };
    let err = handle_sources_add(dir.path(), spec, true).unwrap_err();
    assert!(err.to_string().contains("INVALID_ARGS"));
}

#[test]
fn sources_cli_list_empty_message() {
    let dir = TempDir::new().unwrap();
    assert!(handle_sources_custom_list(Some(dir.path()), false).contains("No custom sources"));
    let json = handle_sources_custom_list(Some(dir.path()), true);
    let val: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(val["count"], 0);
}

#[tokio::test]
async fn sources_cli_test_runs_and_handles_missing_id() {
    let dir = TempDir::new().unwrap();
    let auth_dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let fetcher = MockFetcher::ok(
        200,
        "application/json",
        br#"{"items":[{"title":"Hit1","url":"https://example.com/1"}]}"#,
    );
    let spec = CustomSourceSpec {
        id: "ok-src".to_string(),
        query_url: Some("https://api.example.com/s?q={query}&n={limit}".to_string()),
        ..CustomSourceSpec::default()
    };
    handle_sources_add(dir.path(), spec, true).unwrap();

    let out = handle_sources_test(
        Some(dir.path()),
        "ok-src",
        "rust",
        5,
        &fetcher,
        auth_dir.path(),
        &kr,
        true,
    )
    .await
    .unwrap();
    let val: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(val["source_id"], "ok-src");
    assert_eq!(val["status"], 200);

    let miss = handle_sources_test(
        Some(dir.path()),
        "ok-srz",
        "rust",
        5,
        &fetcher,
        auth_dir.path(),
        &kr,
        true,
    )
    .await
    .unwrap_err();
    assert!(miss.to_string().contains("SOURCE_NOT_FOUND"));
    assert!(miss.to_string().contains("ok-src"));
}

#[test]
fn auth_cli_custom_source_no_tos_required_and_zero_secret_leak() {
    let dir = TempDir::new().unwrap();
    let kr = MockKeyring::available();
    let raw_secret = "ULTRA_PRIVATE_BYO_KEY_42";
    let sec = SecretString::new(raw_secret);

    let set_out =
        handle_auth_set(dir.path(), "source:acme", &sec, false, false, true, &kr).unwrap();
    assert!(!set_out.contains(raw_secret));
    let val: serde_json::Value = serde_json::from_str(&set_out).unwrap();
    assert_eq!(val["platform"], "source:acme");
    assert_eq!(val["configured"], true);
    assert_eq!(val["storage_mode"], "keyring");
    assert_eq!(val["warning"], CUSTOM_SOURCE_AUTH_WARNING);

    let st_out = handle_auth_status(dir.path(), Some("source:acme"), false).unwrap();
    assert!(!st_out.contains(raw_secret));
    assert!(st_out.contains("source:acme"));

    let all_out = handle_auth_status(dir.path(), None, true).unwrap();
    assert!(!all_out.contains(raw_secret));
    assert!(all_out.contains("source:acme"));

    let ver_out = handle_auth_verify(dir.path(), "source:acme", true, &kr).unwrap();
    assert!(!ver_out.contains(raw_secret));
    assert!(ver_out.contains("\"valid\": true"));

    let rem_out = handle_auth_remove(dir.path(), "source:acme", true, &kr).unwrap();
    assert!(rem_out.contains("\"removed\": true"));
}

#[test]
fn auth_cli_custom_source_plaintext_fallback_warns_without_leak() {
    let dir = TempDir::new().unwrap();
    let kr = DefaultUnavailableKeyring;
    let raw_secret = "PT_BYO_SECRET_77";
    let sec = SecretString::new(raw_secret);

    assert!(handle_auth_set(dir.path(), "source:pt", &sec, false, false, true, &kr).is_err());

    let out = handle_auth_set(dir.path(), "source:pt", &sec, false, true, true, &kr).unwrap();
    assert!(!out.contains(raw_secret));
    let val: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(val["storage_mode"], StorageMode::PlaintextFile.as_str());
    assert!(
        val["storage_warning"]
            .as_str()
            .unwrap()
            .contains("plaintext")
    );
}
