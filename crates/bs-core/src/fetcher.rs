#![forbid(unsafe_code)]
//! Stealth [`wreq`] HTTP client implementing [`Fetcher`] with SSRF pinning, manual
//! redirects, streaming byte cutoff, whole-fetch deadlines, coalescing, rate limiting,
//! link-preview fallbacks, and challenge replay.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use tokio::time::Instant;

use crate::{
    builder::BeastFetcherBuilder,
    coalesce::{CoalesceKey, Coalescer},
    error::{BeastError, Result},
    fallback::{
        FALLBACK_AGENTS, ProxyRotator, build_request_headers, contains_script_tag,
        count_valid_links, detect_bot_check, is_proxy_error, is_sparse_scripted, stripped_text_len,
    },
    http_util::{
        CookieJar, HopPayload, TRANSIENT_MAX_RETRIES, TRANSIENT_RETRY_BASE, TRANSIENT_RETRY_MAX,
        alternate_impersonate_profiles, apply_challenge_outcome, backoff_with_jitter,
        build_response, decode_text, effective_text_len, is_transient_retryable_status,
        make_challenge_request, map_wreq_error, read_hop_payload, should_try_alternate_profile,
        strip_profile_bound_headers, to_wreq_method,
    },
    md_sanitize::{looks_like_html_prefix, sanitize_markdown},
    profiles,
    ratelimit::HostRateLimiter,
    resolver::PinnedResolver,
    ssrf,
    traits::{
        ChallengeSolver, ExtractOptions, Extractor, FetchRequest, FetchResponse, Fetcher,
        HttpMethod, ImpersonateProfile,
    },
};

const CHALLENGE_ROUNDS: usize = 2;
const MAX_PROXY_RETRIES: usize = 3;

/// Production SSRF-safe stealth HTTP [`Fetcher`] backed by `wreq`.
///
/// # Examples
///
/// ```
/// use bs_core::BeastFetcher;
///
/// let fetcher = BeastFetcher::new().expect("client builds");
/// drop(fetcher);
/// ```
#[derive(Clone)]
pub struct BeastFetcher {
    client: wreq::Client,
    resolver: Arc<PinnedResolver>,
    challenge_solver: Option<Arc<dyn ChallengeSolver>>,
    extractor: Option<Arc<dyn Extractor>>,
    proxy_rotator: Option<Arc<ProxyRotator>>,
    rate_limiter: Option<Arc<HostRateLimiter>>,
    coalescer: Arc<Coalescer>,
    coalescing: bool,
}

impl BeastFetcher {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_parts(
        client: wreq::Client,
        resolver: Arc<PinnedResolver>,
        challenge_solver: Option<Arc<dyn ChallengeSolver>>,
        extractor: Option<Arc<dyn Extractor>>,
        proxy_rotator: Option<Arc<ProxyRotator>>,
        rate_limiter: Option<Arc<HostRateLimiter>>,
        coalescer: Arc<Coalescer>,
        coalescing: bool,
    ) -> Self {
        Self {
            client,
            resolver,
            challenge_solver,
            extractor,
            proxy_rotator,
            rate_limiter,
            coalescer,
            coalescing,
        }
    }

    /// Creates a [`BeastFetcher`] with default production SSRF guard and coalescing.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Transport`] if `wreq::Client` initialization fails.
    pub fn new() -> Result<Self> {
        BeastFetcherBuilder::new().build()
    }

    /// Returns a [`BeastFetcherBuilder`] for custom dependency injection.
    #[must_use]
    pub fn builder() -> BeastFetcherBuilder {
        BeastFetcherBuilder::new()
    }

    async fn fetch_orchestrated(
        &self,
        request: &FetchRequest,
        started: Instant,
        deadline: Instant,
    ) -> Result<FetchResponse> {
        let mut base_page = None;
        let mut refusal = None;

        match self.fetch_with_challenges(request, deadline).await {
            Ok((mut resp, sparse)) => {
                if !(request.allow_fallbacks && sparse) {
                    resp.elapsed_ms = started.elapsed().as_millis() as u64;
                    return Ok(resp);
                }
                base_page = Some(resp);
            }
            Err(err @ BeastError::Blocked { .. }) if request.allow_fallbacks => {
                refusal = Some(err);
            }
            Err(err) => return Err(err),
        }

        if let Some(err) = &refusal
            && should_try_alternate_profile(err)
        {
            for &alt_profile in alternate_impersonate_profiles(request.impersonate) {
                let mut alt_req = request.clone();
                alt_req.impersonate = alt_profile;
                alt_req.allow_fallbacks = false;
                strip_profile_bound_headers(&mut alt_req.headers);
                if let Ok((mut alt_resp, alt_sparse)) =
                    self.fetch_with_challenges(&alt_req, deadline).await
                {
                    if !alt_sparse {
                        alt_resp.elapsed_ms = started.elapsed().as_millis() as u64;
                        return Ok(alt_resp);
                    }
                    if effective_text_len(&alt_resp)
                        > base_page.as_ref().map_or(0, effective_text_len)
                    {
                        base_page = Some(alt_resp);
                    }
                }
            }
        }

        let base_len = base_page.as_ref().map_or(0, effective_text_len);
        for agent in FALLBACK_AGENTS {
            let mut fb_req = request.clone();
            fb_req.impersonate = ImpersonateProfile::None;
            fb_req.stealthy_headers = false;
            fb_req.allow_fallbacks = false;
            fb_req
                .headers
                .retain(|(k, _)| !k.eq_ignore_ascii_case("user-agent"));
            fb_req
                .headers
                .push(("User-Agent".to_string(), agent.user_agent.to_string()));

            let Ok((mut other, _)) = self.fetch_with_challenges(&fb_req, deadline).await else {
                continue;
            };
            if effective_text_len(&other) > base_len {
                other.elapsed_ms = started.elapsed().as_millis() as u64;
                return Ok(other);
            }
        }

        if let Some(mut page) = base_page {
            page.elapsed_ms = started.elapsed().as_millis() as u64;
            return Ok(page);
        }
        Err(refusal.unwrap_or_else(|| BeastError::Blocked {
            status: None,
            reason: "blocked by origin".to_string(),
        }))
    }

    async fn fetch_with_challenges(
        &self,
        request: &FetchRequest,
        deadline: Instant,
    ) -> Result<(FetchResponse, bool)> {
        let initial = self.resolver.validate_url(&request.url)?;
        let mut jar = CookieJar::default();
        jar.seed(&initial.host, &request.cookies);

        let mut cur_req = request.clone();
        let mut shown_url: Option<String> = None;

        for round in 0..=CHALLENGE_ROUNDS {
            let hop = {
                let mut attempt = 0u32;
                loop {
                    match self.load_with_redirects(&cur_req, deadline, &mut jar).await {
                        Ok(h) => break h,
                        Err(BeastError::HttpStatus(status))
                            if cur_req.allow_fallbacks
                                && cur_req.method == HttpMethod::Get
                                && is_transient_retryable_status(status)
                                && (attempt as usize) < TRANSIENT_MAX_RETRIES =>
                        {
                            let seed = cur_req
                                .url
                                .bytes()
                                .fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
                                    (acc ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                                });
                            let delay = backoff_with_jitter(
                                TRANSIENT_RETRY_BASE,
                                attempt,
                                TRANSIENT_RETRY_MAX,
                                seed,
                            );
                            if deadline.saturating_duration_since(Instant::now()) <= delay {
                                return Err(BeastError::HttpStatus(status));
                            }
                            tokio::time::sleep(delay).await;
                            attempt += 1;
                        }
                        Err(err) => return Err(err),
                    }
                }
            };
            let is_html = matches!(
                hop.content_type.as_str(),
                "text/html" | "application/xhtml+xml"
            );
            let is_markdown = hop.content_type == "text/markdown";
            if is_markdown && !hop.body.trim_ascii().is_empty() {
                let suspicious =
                    looks_like_html_prefix(&hop.body) || detect_bot_check(&hop.body).is_some();
                if !suspicious {
                    let decoded = decode_text(&hop.body, hop.charset.as_deref());
                    let sanitized = sanitize_markdown(&decoded);
                    return Ok((build_response(shown_url, hop, None, Some(sanitized)), false));
                }
            } else if request.allow_binary || !is_html || hop.body.trim_ascii().is_empty() {
                let text = (!request.allow_binary && !hop.body.is_empty())
                    .then(|| decode_text(&hop.body, hop.charset.as_deref()));
                return Ok((build_response(shown_url, hop, None, text), false));
            }

            let (title, text, text_len, links) = self.extract_or_measure(&hop)?;
            let scripted = contains_script_tag(&hop.body);
            let bot_interstitial = detect_bot_check(&hop.body).is_some();
            if (text_len == 0 || bot_interstitial)
                && round < CHALLENGE_ROUNDS
                && scripted
                && request.solve_challenges
                && let Some(solver) = &self.challenge_solver
            {
                let creq = make_challenge_request(&hop, &cur_req.headers);
                if let Ok(Some(outcome)) = solver.solve(creq).await
                    && let Some(next) =
                        apply_challenge_outcome(&hop.url, &outcome, request, &mut jar)
                {
                    shown_url.get_or_insert_with(|| hop.url.clone());
                    cur_req = next;
                    continue;
                }
            }
            if bot_interstitial && request.allow_fallbacks {
                return Err(BeastError::Blocked {
                    status: Some(hop.status),
                    reason: "blocked by a bot check".to_string(),
                });
            }

            let sparse = is_sparse_scripted(&hop.body, text_len, links);
            return Ok((build_response(shown_url, hop, title, text), sparse));
        }

        Err(BeastError::Blocked {
            status: None,
            reason: "challenge loop exhausted".to_string(),
        })
    }

    fn extract_or_measure(
        &self,
        hop: &HopPayload,
    ) -> Result<(Option<String>, Option<String>, usize, usize)> {
        if let Some(extractor) = &self.extractor {
            let mut opts = ExtractOptions::markdown(&hop.url);
            opts.charset = hop.charset.clone();
            let page = extractor.extract(&hop.body, &opts)?;
            let len = page.text.len();
            Ok((Some(page.title), Some(page.text), len, page.link_count))
        } else {
            Ok((
                None,
                None,
                stripped_text_len(&hop.body),
                count_valid_links(&hop.body),
            ))
        }
    }

    async fn load_with_redirects(
        &self,
        req: &FetchRequest,
        deadline: Instant,
        jar: &mut CookieJar,
    ) -> Result<HopPayload> {
        let mut hop_req = req.clone();

        for hop in 0..=req.max_redirects {
            let (validated, _) = self.resolver.validate_and_pin(&hop_req.url).await?;
            if let Some(limiter) = &self.rate_limiter {
                limiter
                    .acquire_with_deadline(&validated.host, deadline)
                    .await?;
            }

            hop_req.url = validated.as_str().to_string();
            let resp = self
                .send_with_proxy_retry(&hop_req, &validated.host, jar, deadline)
                .await?;
            jar.ingest_set_cookie_headers(&validated.host, resp.headers());

            let status = resp.status().as_u16();
            let location = resp
                .headers()
                .get(http::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);

            if matches!(status, 301 | 302 | 303 | 307 | 308)
                && let Some(loc) = location
            {
                if hop == req.max_redirects {
                    return Err(BeastError::TooManyRedirects);
                }
                let next_url = ssrf::resolve_redirect_url(validated.as_str(), &loc)?;
                let is_same_origin = self
                    .resolver
                    .validate_url(&next_url)
                    .is_ok_and(|next_validated| validated.same_origin(&next_validated));
                if !is_same_origin {
                    let custom_hdrs: Vec<&str> =
                        req.sensitive_headers.iter().map(String::as_str).collect();
                    let custom_params: Vec<&str> = req
                        .sensitive_query_params
                        .iter()
                        .map(String::as_str)
                        .collect();
                    strip_sensitive_redirect_headers_with(&mut hop_req.headers, &custom_hdrs);
                    hop_req.url = strip_sensitive_redirect_query_params(&next_url, &custom_params);
                } else {
                    hop_req.url = next_url;
                }
                if status == 303
                    || (hop_req.method == HttpMethod::Post && matches!(status, 301 | 302))
                {
                    hop_req.method = HttpMethod::Get;
                    hop_req.body = None;
                    hop_req.content_type = None;
                    hop_req.headers.retain(|(k, _)| {
                        !k.eq_ignore_ascii_case("content-type")
                            && !k.eq_ignore_ascii_case("content-length")
                    });
                }
                continue;
            }

            return read_hop_payload(validated.url.into(), resp, req).await;
        }

        Err(BeastError::TooManyRedirects)
    }

    async fn send_with_proxy_retry(
        &self,
        hop_req: &FetchRequest,
        host: &str,
        jar: &CookieJar,
        deadline: Instant,
    ) -> Result<wreq::Response> {
        let attempts = if hop_req.proxy.is_none() {
            self.proxy_rotator
                .as_ref()
                .map_or(1, |r| r.len().clamp(1, MAX_PROXY_RETRIES))
        } else {
            1
        };

        for attempt in 0..attempts {
            let proxy_str = hop_req.proxy.as_deref().or_else(|| {
                self.proxy_rotator
                    .as_deref()
                    .and_then(ProxyRotator::next_proxy)
            });

            if let Some(proxy) = proxy_str {
                self.resolver.register_proxy_url(proxy).await?;
            }

            let sticky_persona = (hop_req.impersonate == ImpersonateProfile::Random)
                .then(|| profiles::default_persona_ring().persona_for(host));
            let emulation = sticky_persona
                .map(|p| p.to_emulation())
                .or_else(|| profiles::to_emulation(hop_req.impersonate));
            let has_emulation = emulation.is_some();
            let mut builder = self
                .client
                .request(to_wreq_method(hop_req.method), &hop_req.url);
            if let Some(emu) = emulation {
                builder = builder.emulation(emu);
            }
            if let Some(proxy) = proxy_str {
                let wreq_proxy = wreq::Proxy::all(proxy).map_err(|err| {
                    BeastError::Config(format!("invalid proxy {}: {err}", ssrf::redact_url(proxy)))
                })?;
                builder = builder.proxy(wreq_proxy);
            }
            for (name, value) in build_request_headers(hop_req, has_emulation) {
                builder = builder.header(name, value);
            }
            let is_https = hop_req
                .url
                .get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("https://"));
            if let Some(cookie_hdr) = jar.header_value_for_scheme(host, is_https) {
                builder = builder.header(http::header::COOKIE, cookie_hdr);
            }
            if let Some(bytes) = &hop_req.body {
                builder = builder.body(bytes.clone());
            }

            let remaining = deadline
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1));
            match builder.timeout(remaining).send().await {
                Ok(resp) => {
                    if let Some(persona) = sticky_persona {
                        let status = resp.status().as_u16();
                        profiles::default_persona_ring().record_outcome(
                            host,
                            persona.id,
                            status,
                            profiles::DEFAULT_PERSONA_COOLDOWN,
                        );
                    }
                    return Ok(resp);
                }
                Err(err) => {
                    let mapped = map_wreq_error(&err);
                    if attempt + 1 < attempts && is_proxy_error(&mapped) {
                        continue;
                    }
                    return Err(mapped);
                }
            }
        }

        Err(BeastError::Transport(
            "no send attempts executed".to_string(),
        ))
    }
}

#[async_trait]
impl Fetcher for BeastFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        let started = Instant::now();
        let deadline = started + Duration::from_millis(request.timeout_ms.max(1));

        let fut = async {
            if self.coalescing
                && let Some(key) = CoalesceKey::from_request(&request)
            {
                return self
                    .coalescer
                    .run(key, || self.fetch_orchestrated(&request, started, deadline))
                    .await;
            }
            self.fetch_orchestrated(&request, started, deadline).await
        };

        match tokio::time::timeout_at(deadline, fut).await {
            Ok(result) => result,
            Err(_) => Err(BeastError::Timeout),
        }
    }
}

/// Standard query parameter names carrying API keys or tokens stripped on cross-origin redirects.
const SENSITIVE_REDIRECT_QUERY_PARAMS: &[&str] = &[
    "api_key",
    "apikey",
    "api-key",
    "key",
    "token",
    "access_token",
    "auth",
    "auth_token",
    "secret",
    "client_secret",
    "password",
    "sig",
    "signature",
];

fn is_sensitive_header_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization"
            | "proxy-authorization"
            | "cookie"
            | "x-api-key"
            | "api-key"
            | "apikey"
            | "auth-key"
            | "x-auth-token"
            | "x-access-token"
            | "x-secret-key"
            | "x-subscription-token"
            | "ocp-apim-subscription-key"
            | "private-token"
            | "x-gitlab-token"
            | "x-goog-api-key"
    ) || (lower.starts_with("x-")
        && (lower.contains("api-key")
            || lower.contains("apikey")
            || lower.contains("token")
            || lower.contains("secret")
            || lower.contains("auth")))
}

/// Strips standard sensitive authentication headers (plus any caller-specified custom
/// header names) before following a cross-origin redirect.
pub fn strip_sensitive_redirect_headers_with(
    headers: &mut Vec<(String, String)>,
    custom_headers: &[&str],
) {
    headers.retain(|(k, _)| {
        !is_sensitive_header_name(k)
            && !custom_headers
                .iter()
                .any(|c| !c.is_empty() && k.eq_ignore_ascii_case(c))
    });
}

/// Strips standard sensitive query parameters (plus any caller-specified custom param
/// names) from a redirect target URL before following a cross-origin redirect.
#[must_use]
pub fn strip_sensitive_redirect_query_params(url: &str, custom_params: &[&str]) -> String {
    let mut params: Vec<&str> =
        Vec::with_capacity(SENSITIVE_REDIRECT_QUERY_PARAMS.len() + custom_params.len());
    params.extend_from_slice(SENSITIVE_REDIRECT_QUERY_PARAMS);
    params.extend_from_slice(custom_params);
    ssrf::strip_query_params(url, &params).unwrap_or_else(|| url.to_string())
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn cross_origin_redirect_strips_auth_and_cookie_headers() {
        let mut headers = vec![
            ("Authorization".to_string(), "Bearer secret".to_string()),
            (
                "Proxy-Authorization".to_string(),
                "Basic cHJveHk=".to_string(),
            ),
            ("cookie".to_string(), "sid=abc".to_string()),
            ("X-Api-Key".to_string(), "key123".to_string()),
            ("auth-key".to_string(), "tok456".to_string()),
            ("X-Custom-Token".to_string(), "tok789".to_string()),
            ("Accept".to_string(), "text/html".to_string()),
        ];
        strip_sensitive_redirect_headers_with(&mut headers, &[]);
        assert_eq!(
            headers,
            vec![("Accept".to_string(), "text/html".to_string())]
        );

        let mut custom = vec![
            ("X-Vendor-Credential".to_string(), "secret".to_string()),
            ("Accept".to_string(), "application/json".to_string()),
        ];
        strip_sensitive_redirect_headers_with(&mut custom, &["x-vendor-credential"]);
        assert_eq!(
            custom,
            vec![("Accept".to_string(), "application/json".to_string())]
        );

        let stripped = strip_sensitive_redirect_query_params(
            "https://other.example/cb?q=rust&api_key=SECRET&my_tok=XYZ&page=2",
            &["my_tok"],
        );
        assert_eq!(stripped, "https://other.example/cb?q=rust&page=2");
    }
}
