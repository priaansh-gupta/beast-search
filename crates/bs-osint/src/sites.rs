#![forbid(unsafe_code)]
//! Declarative handle and site-signature checker with bounded concurrency.

use std::sync::Arc;
use std::time::Duration;

use bs_core::{BeastError, FetchRequest, Fetcher};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::error::{OsintError, Result};
pub use crate::sites_types::{
    CompiledSiteRule, HandleCheckOptions, HandleCheckResult, HandleStatus, SiteSignature,
};

const BUILTIN_SITES_JSON: &str = include_str!("../data/sites.json");
const DEFAULT_OVERALL_DEADLINE_MS: u64 = 11_000;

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
}
