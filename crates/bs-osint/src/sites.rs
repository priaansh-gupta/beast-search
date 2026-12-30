#![forbid(unsafe_code)]
//! Declarative handle and site-signature checker with bounded concurrency.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use bs_core::{BeastError, FetchRequest, Fetcher};
use serde::Deserialize;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::error::{OsintError, Result};
pub use crate::sites_types::{
    CompiledSiteRule, HandleCheckOptions, HandleCheckResult, HandleStatus, SiteSignature,
};

const BUILTIN_SITES_JSON: &str = include_str!("../data/sites.json");
const DEFAULT_OVERALL_DEADLINE_MS: u64 = 11_000;

/// Maximum JSON payload size accepted by runtime username rule loaders (32 MiB).
pub const MAX_RUNTIME_RULES_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct ExternalRulesEnvelope {
    sites: BTreeMap<String, ExternalSiteEntry>,
}

/// Runtime site signature matching the external `data.json` schema (`{username}`,
/// `urlProbe`, `presenseStrs`, `absenceStrs`, `regexCheck`, `tags`).
#[derive(Debug, Deserialize)]
struct ExternalSiteEntry {
    #[serde(default)]
    url: String,
    #[serde(default, rename = "urlProbe")]
    url_probe: Option<String>,
    #[serde(default, rename = "regexCheck")]
    regex_check: Option<String>,
    #[serde(default, rename = "presenseStrs")]
    presence_strs: Vec<String>,
    #[serde(default, rename = "absenceStrs")]
    absence_strs: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    disabled: bool,
}

/// Registry of compiled declarative site signatures.
#[derive(Debug, Clone)]
pub struct SiteRegistry {
    rules: Arc<Vec<CompiledSiteRule>>,
}

impl SiteRegistry {
    /// Loads and compiles the built-in `data/sites.json` registry.
    pub fn builtin() -> Result<Self> {
        Self::from_json(BUILTIN_SITES_JSON)
    }

    /// Loads and compiles a custom JSON array of [`SiteSignature`] entries.
    pub fn from_json(json: &str) -> Result<Self> {
        let signatures: Vec<SiteSignature> = serde_json::from_str(json)?;
        let rules = signatures
            .into_iter()
            .map(CompiledSiteRule::compile)
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            rules: Arc::new(rules),
        })
    }

    /// Loads and compiles a runtime username rule pack formatted as
    /// `{"sites": {"<name>": {"url": "...{username}...", ...}}}`.
    ///
    /// Rejects payloads larger than [`MAX_RUNTIME_RULES_BYTES`] and gracefully skips
    /// disabled entries, non-HTTP(S) URL templates, and regexes unsupported by Rust's
    /// linear-time `regex` engine (e.g. lookarounds).
    pub fn from_maigret_json(json: &str) -> Result<Self> {
        Self::from_maigret_json_bounded(json, usize::MAX)
    }

    /// Loads a runtime username rule pack with an explicit maximum compiled rule count.
    pub fn from_maigret_json_bounded(json: &str, max_rules: usize) -> Result<Self> {
        if json.len() > MAX_RUNTIME_RULES_BYTES {
            return Err(OsintError::InvalidInput(format!(
                "runtime username rule payload {} bytes exceeds {} byte cap",
                json.len(),
                MAX_RUNTIME_RULES_BYTES
            )));
        }
        let envelope: ExternalRulesEnvelope = serde_json::from_str(json)?;
        let mut rules = Vec::new();
        for (name, entry) in envelope.sites {
            if rules.len() >= max_rules {
                break;
            }
            if entry.disabled {
                continue;
            }
            let raw_url = entry.url.trim();
            if raw_url.is_empty()
                || !(raw_url.starts_with("https://") || raw_url.starts_with("http://"))
            {
                continue;
            }
            let url = raw_url.replace("{username}", "{handle}");
            let probe_url = entry
                .url_probe
                .as_deref()
                .map(str::trim)
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                .map(|u| u.replace("{username}", "{handle}"));
            let category = entry
                .tags
                .iter()
                .map(|t| t.trim().to_ascii_lowercase())
                .find(|t| !t.is_empty())
                .unwrap_or_else(|| "other".to_owned());
            let sig = SiteSignature {
                name,
                category,
                url,
                probe_url,
                username_regex: entry.regex_check.filter(|s| !s.trim().is_empty()),
                exists_status: vec![200],
                missing_status: vec![404, 410],
                missing_body_contains: entry
                    .absence_strs
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect(),
                exists_body_contains: entry
                    .presence_strs
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect(),
                missing_body_regex: None,
                exists_body_regex: None,
                missing_redirect_contains: Vec::new(),
            };
            if let Ok(compiled) = CompiledSiteRule::compile(sig) {
                rules.push(compiled);
            }
        }
        Ok(Self {
            rules: Arc::new(rules),
        })
    }

    /// Auto-detects either the native JSON array format or the runtime `{"sites": {...}}` schema.
    pub fn from_json_auto(json: &str) -> Result<Self> {
        let trimmed = json.trim_start_matches('\u{feff}').trim_start();
        if trimmed.starts_with('{') {
            Self::from_maigret_json(trimmed)
        } else {
            Self::from_json(trimmed)
        }
    }

    /// Returns the number of loaded site rules.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Returns `true` if no site rules are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Returns all compiled rules.
    #[must_use]
    pub fn rules(&self) -> &[CompiledSiteRule] {
        &self.rules
    }

    /// Evaluates a single HTTP response against a declarative rule.
    #[must_use]
    pub fn evaluate_response(
        rule: &CompiledSiteRule,
        http_status: u16,
        final_url: &str,
        body: &str,
    ) -> (HandleStatus, String) {
        let sig = &rule.signature;
        let final_lower = final_url.to_ascii_lowercase();
        if let Some(trap) = sig
            .missing_redirect_contains
            .iter()
            .find(|s| !s.is_empty() && final_lower.contains(&s.to_ascii_lowercase()))
        {
            return (
                HandleStatus::Missing,
                format!("redirected to missing indicator `{trap}`"),
            );
        }

        if sig.missing_status.contains(&http_status) {
            return (HandleStatus::Missing, format!("HTTP {http_status}"));
        }

        let body_lower = body.to_ascii_lowercase();
        if let Some(marker) = sig
            .missing_body_contains
            .iter()
            .find(|m| !m.is_empty() && body_lower.contains(&m.to_ascii_lowercase()))
        {
            return (
                HandleStatus::Missing,
                format!("body matched missing marker `{marker}`"),
            );
        }

        if let Some(re) = &rule.missing_body_re
            && re.is_match(body)
        {
            return (
                HandleStatus::Missing,
                "body matched missing regex".to_owned(),
            );
        }

        if sig.exists_status.contains(&http_status) {
            if !sig.exists_body_contains.is_empty()
                && !sig
                    .exists_body_contains
                    .iter()
                    .any(|m| !m.is_empty() && body_lower.contains(&m.to_ascii_lowercase()))
            {
                return (
                    HandleStatus::Missing,
                    "missing required positive body marker".to_owned(),
                );
            }
            if let Some(re) = &rule.exists_body_re
                && !re.is_match(body)
            {
                return (
                    HandleStatus::Missing,
                    "body did not match required positive regex".to_owned(),
                );
            }
            return (HandleStatus::Found, format!("HTTP {http_status} match"));
        }

        (
            HandleStatus::Unknown,
            format!("unclassified HTTP {http_status}"),
        )
    }

    /// Probes `handle` concurrently across matching site rules using `fetcher`.
    pub async fn check_handle<F: Fetcher + 'static>(
        &self,
        fetcher: Arc<F>,
        handle: &str,
        options: &HandleCheckOptions,
    ) -> Result<Vec<HandleCheckResult>> {
        let handle = handle.trim().trim_start_matches('@');
        if handle.is_empty() {
            return Err(OsintError::InvalidInput("handle is empty".to_owned()));
        }

        let cat_filter: Vec<String> = options
            .categories
            .iter()
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| !c.is_empty())
            .collect();
        let site_filter: Vec<String> = options
            .sites
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let mut selected: Vec<CompiledSiteRule> = self
            .rules
            .iter()
            .filter(|r| {
                (cat_filter.is_empty()
                    || cat_filter.contains(&r.signature.category.to_ascii_lowercase()))
                    && (site_filter.is_empty()
                        || site_filter
                            .iter()
                            .any(|f| r.signature.name.to_ascii_lowercase().contains(f)))
            })
            .cloned()
            .collect();
        if let Some(limit) = options.limit {
            selected.truncate(limit);
        }

        let concurrency = options.concurrency.clamp(1, 64);
        let sem = Arc::new(Semaphore::new(concurrency));
        let mut set = JoinSet::new();

        for rule in selected {
            let profile_url = rule.profile_url(handle);
            if !rule.accepts_handle(handle) {
                let res = HandleCheckResult::from_rule(
                    &rule,
                    profile_url,
                    HandleStatus::InvalidHandle,
                    None,
                    None,
                    "handle failed username_regex",
                );
                set.spawn(async move { res });
                continue;
            }

            let probe_url = rule.probe_url(handle);
            let fetcher = Arc::clone(&fetcher);
            let sem = Arc::clone(&sem);
            let timeout_ms = options.timeout_ms;

            set.spawn(async move {
                let Ok(_permit) = sem.acquire_owned().await else {
                    return HandleCheckResult::from_rule(
                        &rule,
                        profile_url,
                        HandleStatus::Error,
                        None,
                        None,
                        "semaphore closed",
                    );
                };

                let mut req = FetchRequest::get(probe_url);
                req.timeout_ms = timeout_ms;
                req.allow_fallbacks = false;
                req.solve_challenges = false;
                req.max_bytes = 512 * 1024;

                match fetcher.fetch(req).await {
                    Ok(resp) => {
                        let body = String::from_utf8_lossy(&resp.body);
                        let (status, reason) =
                            Self::evaluate_response(&rule, resp.status, &resp.url, &body);
                        HandleCheckResult::from_rule(
                            &rule,
                            profile_url,
                            status,
                            Some(resp.status),
                            Some(resp.url),
                            reason,
                        )
                    }
                    Err(e @ BeastError::HttpStatus(code)) => {
                        if matches!(code, 404 | 410)
                            || rule.signature.missing_status.contains(&code)
                        {
                            HandleCheckResult::from_rule(
                                &rule,
                                profile_url,
                                HandleStatus::Missing,
                                Some(code),
                                None,
                                format!("HTTP {code}"),
                            )
                        } else {
                            HandleCheckResult::from_rule(
                                &rule,
                                profile_url,
                                HandleStatus::Error,
                                Some(code),
                                None,
                                e.to_string(),
                            )
                        }
                    }
                    Err(
                        e @ BeastError::Blocked {
                            status: Some(code), ..
                        },
                    ) => HandleCheckResult::from_rule(
                        &rule,
                        profile_url,
                        HandleStatus::Error,
                        Some(code),
                        None,
                        e.to_string(),
                    ),
                    Err(e) => HandleCheckResult::from_rule(
                        &rule,
                        profile_url,
                        HandleStatus::Error,
                        None,
                        None,
                        e.to_string(),
                    ),
                }
            });
        }

        let deadline = options.limit.is_none().then(|| {
            tokio::time::Instant::now() + Duration::from_millis(DEFAULT_OVERALL_DEADLINE_MS)
        });
        let mut results = Vec::new();
        loop {
            let next = match deadline {
                Some(dl) => match tokio::time::timeout_at(dl, set.join_next()).await {
                    Ok(item) => item,
                    Err(_) => {
                        set.abort_all();
                        break;
                    }
                },
                None => set.join_next().await,
            };
            let Some(joined) = next else {
                break;
            };
            if let Ok(item) = joined {
                results.push(item);
            }
        }
        results.sort_by(|a, b| a.site.cmp(&b.site));
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::FetchResponse;

    struct StatusErrFetcher {
        status: u16,
    }

    #[async_trait]
    impl Fetcher for StatusErrFetcher {
        async fn fetch(&self, _req: FetchRequest) -> bs_core::Result<FetchResponse> {
            Err(BeastError::HttpStatus(self.status))
        }
    }

    struct BlockedErrFetcher {
        status: Option<u16>,
        reason: String,
    }

    #[async_trait]
    impl Fetcher for BlockedErrFetcher {
        async fn fetch(&self, _req: FetchRequest) -> bs_core::Result<FetchResponse> {
            Err(BeastError::Blocked {
                status: self.status,
                reason: self.reason.clone(),
            })
        }
    }

    #[tokio::test]
    async fn blocked_error_with_status_preserves_http_status() {
        let reg = SiteRegistry::from_json(
            r#"[
                {"name": "Example", "category": "social", "url": "https://example.com/{handle}"}
            ]"#,
        )
        .unwrap();

        let fetcher_403 = Arc::new(BlockedErrFetcher {
            status: Some(403),
            reason: "HTTP 403 challenge".to_owned(),
        });
        let out_403 = reg
            .check_handle(fetcher_403, "octocat", &HandleCheckOptions::default())
            .await
            .unwrap();
        assert_eq!(out_403.len(), 1);
        assert_eq!(out_403[0].status, HandleStatus::Error);
        assert_eq!(out_403[0].http_status, Some(403));
        assert!(out_403[0].reason.contains("HTTP 403 challenge"));

        let fetcher_none = Arc::new(BlockedErrFetcher {
            status: None,
            reason: "bot interstitial".to_owned(),
        });
        let out_none = reg
            .check_handle(fetcher_none, "octocat", &HandleCheckOptions::default())
            .await
            .unwrap();
        assert_eq!(out_none[0].status, HandleStatus::Error);
        assert_eq!(out_none[0].http_status, None);
    }

    #[test]
    fn builtin_sites_all_compile() {
        let reg = SiteRegistry::builtin().expect("all builtin site signatures must compile");
        assert!(reg.len() >= 450, "expected >= 450 sites, got {}", reg.len());
    }

    #[test]
    fn default_options_use_tuned_concurrency_and_timeout() {
        let opts = HandleCheckOptions::default();
        assert_eq!(opts.concurrency, 24);
        assert_eq!(opts.timeout_ms, 4_500);
    }

    #[tokio::test]
    async fn http_status_404_and_410_errors_map_to_missing() {
        let reg = SiteRegistry::from_json(
            r#"[
                {"name": "Example", "category": "social", "url": "https://example.com/{handle}"}
            ]"#,
        )
        .unwrap();

        for code in [404, 410] {
            let fetcher = Arc::new(StatusErrFetcher { status: code });
            let out = reg
                .check_handle(fetcher, "octocat", &HandleCheckOptions::default())
                .await
                .unwrap();
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].status, HandleStatus::Missing);
            assert_eq!(out[0].http_status, Some(code));
            assert_eq!(out[0].reason, format!("HTTP {code}"));
        }

        for code in [403, 500] {
            let fetcher = Arc::new(StatusErrFetcher { status: code });
            let out = reg
                .check_handle(fetcher, "octocat", &HandleCheckOptions::default())
                .await
                .unwrap();
            assert_eq!(out[0].status, HandleStatus::Error);
            assert_eq!(out[0].http_status, Some(code));
        }
    }

    #[test]
    fn github_profile_regex_matches_overview_and_fullname_titles() {
        let reg = SiteRegistry::builtin().expect("builtin sites compile");
        let gh = reg
            .rules()
            .iter()
            .find(|r| r.signature.name == "GitHub")
            .expect("GitHub rule exists");

        let overview = r#"<meta property="og:title" content="torvalds - Overview">"#;
        let (st, _) =
            SiteRegistry::evaluate_response(gh, 200, "https://github.com/torvalds", overview);
        assert_eq!(st, HandleStatus::Found);

        let fullname = r#"<meta property="og:title" content="torvalds (Linus Torvalds) · GitHub">"#;
        let (st, _) =
            SiteRegistry::evaluate_response(gh, 200, "https://github.com/torvalds", fullname);
        assert_eq!(st, HandleStatus::Found);

        let generic = r#"<meta property="og:title" content="GitHub">"#;
        let (st, _) =
            SiteRegistry::evaluate_response(gh, 200, "https://github.com/no-such-user", generic);
        assert_eq!(st, HandleStatus::Missing);
    }

    #[test]
    fn loads_maigret_runtime_schema_and_skips_invalid_entries() {
        let fixture = r#"{
            "sites": {
                "Codedex": {
                    "url": "https://www.codedex.io/@{username}",
                    "presenseStrs": [") | Codedex\""],
                    "tags": ["coding"]
                },
                "Juejin": {
                    "url": "https://juejin.cn/user/{username}",
                    "urlProbe": "https://api.juejin.cn/user_api/v1/user/get?user_id={username}",
                    "presenseStrs": ["\"user_name\":"],
                    "absenceStrs": ["\"user_id\":\"0\""],
                    "regexCheck": "^[0-9]+$",
                    "tags": ["cn", "coding"]
                },
                "DisabledSite": {
                    "url": "https://disabled.example/{username}",
                    "disabled": true
                },
                "LookaroundSite": {
                    "url": "https://lookaround.example/{username}",
                    "regexCheck": "^(?=.*[a-z])[a-z0-9]+$"
                },
                "NonHttpSite": {
                    "url": "ftp://example.com/{username}"
                }
            }
        }"#;

        let reg = SiteRegistry::from_json_auto(fixture).expect("maigret fixture loads");
        assert_eq!(reg.len(), 2);

        let juejin = reg
            .rules()
            .iter()
            .find(|r| r.signature.name == "Juejin")
            .expect("Juejin rule present");
        assert_eq!(juejin.signature.category, "cn");
        assert_eq!(juejin.profile_url("12345"), "https://juejin.cn/user/12345");
        assert_eq!(
            juejin.probe_url("12345"),
            "https://api.juejin.cn/user_api/v1/user/get?user_id=12345"
        );
        assert!(juejin.accepts_handle("12345"));
        assert!(!juejin.accepts_handle("alice"));

        let (found, _) = SiteRegistry::evaluate_response(
            juejin,
            200,
            "https://juejin.cn/user/12345",
            r#"{"user_name":"alice"}"#,
        );
        assert_eq!(found, HandleStatus::Found);

        let (missing, _) = SiteRegistry::evaluate_response(
            juejin,
            200,
            "https://juejin.cn/user/999",
            r#"{"user_id":"0"}"#,
        );
        assert_eq!(missing, HandleStatus::Missing);

        let bounded = SiteRegistry::from_maigret_json_bounded(fixture, 1).unwrap();
        assert_eq!(bounded.len(), 1);
    }
}
