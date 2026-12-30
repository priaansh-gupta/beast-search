//! Lightweight site discovery (`llms.txt`, `robots.txt`, `sitemap.xml`, and 1-hop links).

use std::collections::{HashSet, VecDeque};

use bs_core::{
    error::Result,
    ssrf::{ValidatedUrl, validate_url},
    traits::{ExtractOptions, FetchRequest, Fetcher},
};
use bs_extract::Document;
use serde::Serialize;

use crate::{links::has_ignored_extension, robots::RobotsRules};

const MAP_USER_AGENT: &str = "BeastSearchBot/0.1";
const MAX_SITEMAPS: usize = 64;
const MAX_LOCS_PER_SITEMAP: usize = 5_000;
const SITEMAP_CONCURRENCY: usize = 6;
const MAP_DEADLINE_MS: u64 = 10_000;

/// Configuration for [`map_site`] site structure discovery.
#[derive(Debug, Clone)]
pub struct MapConfig {
    /// Seed URL to map (scheme, host, and optional 1-hop link scan target).
    pub seed_url: String,
    /// Maximum number of discovered page URLs to return.
    pub max_urls: usize,
    /// Maximum `<sitemapindex>` recursion depth (`0` parses only top-level sitemaps).
    pub max_sitemap_depth: usize,
    /// Per-request HTTP fetch timeout in milliseconds.
    pub timeout_ms: u64,
    /// Whether to run a 1-hop `<a href>` link scan on `seed_url`.
    pub include_links: bool,
    /// When `true` and `seed_url` has a non-root path, ignore path-prefix scoping and map the whole host.
    pub whole_site: bool,
}

impl MapConfig {
    /// Creates a [`MapConfig`] with sensible defaults for `url`.
    #[must_use]
    pub fn for_url(url: impl Into<String>) -> Self {
        Self {
            seed_url: url.into(),
            max_urls: 200,
            max_sitemap_depth: 2,
            timeout_ms: 15_000,
            include_links: true,
            whole_site: false,
        }
    }
}

/// Discovered site metadata, sitemaps, and same-host URLs from [`map_site`].
#[derive(Debug, Clone, Serialize)]
pub struct MapResult {
    /// Normalized seed URL that was mapped.
    pub seed_url: String,
    /// Contents of `/llms.txt` if present and non-HTML.
    pub llms_txt: Option<String>,
    /// Contents of `/llms-full.txt` if present and non-HTML.
    pub llms_full_txt: Option<String>,
    /// Validated sitemap URLs successfully fetched during discovery.
    pub sitemaps: Vec<String>,
    /// Deduplicated, SSRF-validated, same-host URLs discovered (capped by `max_urls`).
    pub urls: Vec<String>,
    /// Non-fatal warnings encountered during discovery (e.g., seed fetch errors).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Extended site discovery result combining [`MapResult`] with `/AGENTS.md`.
#[derive(Debug, Clone, Serialize)]
pub struct SiteDiscovery {
    /// Core site map result (`llms.txt`, `llms-full.txt`, sitemaps, and URLs).
    pub map: MapResult,
    /// Contents of `/AGENTS.md` if present and non-HTML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents_md: Option<String>,
}

/// Probes `{origin}/AGENTS.md` for `seed_url`, returning `None` if missing or HTML.
///
/// # Errors
///
/// Returns an error if `seed_url` fails [`bs_core::ssrf::validate_url`].
pub async fn probe_agents_md(
    fetcher: &dyn Fetcher,
    seed_url: &str,
    timeout_ms: u64,
) -> Result<Option<String>> {
    let validated_seed = validate_url(seed_url)?;
    let origin = origin_from_validated(&validated_seed);
    let agents_url = format!("{origin}/AGENTS.md");
    let probe_timeout = std::time::Duration::from_millis(MAP_DEADLINE_MS.min(timeout_ms));

    let body = tokio::time::timeout(
        probe_timeout,
        fetch_text_non_html(fetcher, &agents_url, timeout_ms),
    )
    .await
    .ok()
    .flatten();

    Ok(body)
}

/// Runs [`map_site`] and [`probe_agents_md`] concurrently for `config.seed_url`.
///
/// # Errors
///
/// Returns an error if `config.seed_url` fails [`bs_core::ssrf::validate_url`].
pub async fn discover_site(fetcher: &dyn Fetcher, config: &MapConfig) -> Result<SiteDiscovery> {
    let (map_res, agents_res) = tokio::join!(
        map_site(fetcher, config),
        probe_agents_md(fetcher, &config.seed_url, config.timeout_ms),
    );
    Ok(SiteDiscovery {
        map: map_res?,
        agents_md: agents_res?,
    })
}

/// Probes `/llms.txt`, `/llms-full.txt`, `/robots.txt`, `/sitemap.xml`, and
/// optionally 1-hop links from `config.seed_url` to build a [`MapResult`].
///
/// # Errors
///
/// Returns an error if `config.seed_url` fails [`bs_core::ssrf::validate_url`].
pub async fn map_site(fetcher: &dyn Fetcher, config: &MapConfig) -> Result<MapResult> {
    let validated_seed = validate_url(&config.seed_url)?;
    let seed_host = validated_seed.host.clone();
    let origin = origin_from_validated(&validated_seed);
    let path_prefix = if config.whole_site {
        None
    } else {
        seed_path_prefix(&validated_seed)
    };
    let normalized_seed: String = validated_seed.url.into();

    let llms_url = format!("{origin}/llms.txt");
    let llms_full_url = format!("{origin}/llms-full.txt");
    let robots_url = format!("{origin}/robots.txt");
    let default_sitemap_url = format!("{origin}/sitemap.xml");

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(MAP_DEADLINE_MS);
    let probe_timeout = std::time::Duration::from_millis(MAP_DEADLINE_MS.min(config.timeout_ms));

    let (llms_txt, llms_full_txt, robots_body, (seed_links, seed_warning)) = tokio::join!(
        async {
            tokio::time::timeout(
                probe_timeout,
                fetch_text_non_html(fetcher, &llms_url, config.timeout_ms),
            )
            .await
            .ok()
            .flatten()
        },
        async {
            tokio::time::timeout(
                probe_timeout,
                fetch_text_non_html(fetcher, &llms_full_url, config.timeout_ms),
            )
            .await
            .ok()
            .flatten()
        },
        async {
            tokio::time::timeout(
                probe_timeout,
                fetch_text_non_html(fetcher, &robots_url, config.timeout_ms),
            )
            .await
            .ok()
            .flatten()
        },
        async {
            if config.include_links {
                tokio::time::timeout(
                    probe_timeout,
                    collect_seed_links(
                        fetcher,
                        &normalized_seed,
                        &seed_host,
                        config.timeout_ms,
                        config.max_urls,
                        path_prefix.as_deref(),
                    ),
                )
                .await
                .unwrap_or_else(|_| (Vec::new(), Some("seed link probe timed out".to_string())))
            } else {
                (Vec::new(), None)
            }
        },
    );

    let mut warnings = Vec::new();
    if let Some(w) = seed_warning {
        warnings.push(w);
    }

    let mut sitemap_queue: VecDeque<(String, usize)> = VecDeque::new();
    let mut visited_sitemaps: HashSet<String> = HashSet::new();

    if let Some(default_sm) = validate_same_host(&default_sitemap_url, &seed_host)
        && visited_sitemaps.insert(default_sm.clone())
    {
        sitemap_queue.push_back((default_sm, 0));
    }

    if let Some(robots_raw) = robots_body {
        let rules = RobotsRules::parse(&robots_raw, MAP_USER_AGENT);
        for sm in rules.sitemaps() {
            if visited_sitemaps.len() >= MAX_SITEMAPS {
                break;
            }
            if let Some(valid_sm) = validate_same_host(sm, &seed_host)
                && visited_sitemaps.insert(valid_sm.clone())
            {
                sitemap_queue.push_back((valid_sm, 0));
            }
        }
    }

    let mut sitemaps = Vec::new();
    let mut urls = Vec::new();
    let mut seen_urls: HashSet<String> = HashSet::new();

    // Merge seed_links into urls BEFORE fetching sitemaps.
    for valid_url in seed_links {
        if urls.len() >= config.max_urls {
            break;
        }
        if seen_urls.insert(valid_url.clone()) {
            urls.push(valid_url);
        }
    }
    let seed_links_matched = !urls.is_empty();

    let sem = tokio::sync::Semaphore::new(SITEMAP_CONCURRENCY);
    while !sitemap_queue.is_empty()
        && urls.len() < config.max_urls
        && tokio::time::Instant::now() < deadline
    {
        let batch: Vec<(String, usize)> = sitemap_queue.drain(..).collect();
        let sem_ref = &sem;
        let futs: Vec<_> = batch
            .into_iter()
            .map(|(sm_url, depth)| async move {
                let Ok(_permit) = sem_ref.acquire().await else {
                    return None;
                };
                let xml = fetch_text_non_html(fetcher, &sm_url, config.timeout_ms).await?;
                if !looks_like_sitemap_xml(&xml) {
                    return None;
                }
                Some((sm_url, depth, xml))
            })
            .collect();

        let Ok(fetched_wave) = tokio::time::timeout_at(deadline, join_all_concurrent(futs)).await
        else {
            break;
        };

        for (sm_url, depth, xml) in fetched_wave.into_iter().flatten() {
            if urls.len() >= config.max_urls {
                break;
            }
            sitemaps.push(sm_url);

            let locs = extract_xml_locs(&xml);
            if is_sitemap_index(&xml) {
                // Skip deep global sitemap indexes when path_prefix is set and seed_links already matched.
                if path_prefix.is_some() && seed_links_matched {
                    continue;
                }
                if depth < config.max_sitemap_depth {
                    for loc in locs {
                        if visited_sitemaps.len() >= MAX_SITEMAPS {
                            break;
                        }
                        if let Some(child_sm) = validate_same_host(&loc, &seed_host)
                            && visited_sitemaps.insert(child_sm.clone())
                        {
                            sitemap_queue.push_back((child_sm, depth + 1));
                        }
                    }
                }
            } else {
                for loc in locs {
                    if urls.len() >= config.max_urls {
                        break;
                    }
                    if let Some(valid_url) = validate_same_host(&loc, &seed_host)
                        && matches_path_prefix(&valid_url, path_prefix.as_deref())
                        && !bs_core::url_norm::is_crawl_trap(&valid_url)
                        && seen_urls.insert(valid_url.clone())
                    {
                        urls.push(valid_url);
                    }
                }
            }
        }
    }

    if urls.is_empty() && config.include_links && config.max_urls > 0 {
        urls.push(normalized_seed.clone());
    }

    Ok(MapResult {
        seed_url: normalized_seed,
        llms_txt,
        llms_full_txt,
        sitemaps,
        urls,
        warnings,
    })
}

async fn join_all_concurrent<T, F>(futures: Vec<F>) -> Vec<T>
where
    F: std::future::Future<Output = T>,
{
    let total = futures.len();
    let mut pending: Vec<Option<std::pin::Pin<Box<F>>>> =
        futures.into_iter().map(|f| Some(Box::pin(f))).collect();
    let mut results: Vec<Option<T>> = (0..total).map(|_| None).collect();

    std::future::poll_fn(|cx| {
        let mut all_done = true;
        for (idx, slot) in pending.iter_mut().enumerate() {
            if let Some(fut) = slot {
                match fut.as_mut().poll(cx) {
                    std::task::Poll::Ready(val) => {
                        results[idx] = Some(val);
                        *slot = None;
                    }
                    std::task::Poll::Pending => {
                        all_done = false;
                    }
                }
            }
        }
        if all_done {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;

    results.into_iter().flatten().collect()
}

async fn collect_seed_links(
    fetcher: &dyn Fetcher,
    seed_url: &str,
    seed_host: &str,
    timeout_ms: u64,
    max_urls: usize,
    path_prefix: Option<&str>,
) -> (Vec<String>, Option<String>) {
    let mut collected = Vec::new();
    let mut seen = HashSet::new();
    let mut req = FetchRequest::get(seed_url.to_string());
    req.timeout_ms = timeout_ms;
    req.allow_fallbacks = false;
    req.solve_challenges = false;

    let resp = match fetcher.fetch(req).await {
        Ok(r) => r,
        Err(e) => {
            return (
                collected,
                Some(format!("seed fetch failed for {seed_url}: {e}")),
            );
        }
    };
    if !(200..300).contains(&resp.status) {
        return (
            collected,
            Some(format!(
                "seed fetch returned HTTP {} for {}",
                resp.status, resp.url
            )),
        );
    }
    let is_html = resp.content_type.is_empty()
        || matches!(
            resp.content_type.as_str(),
            "text/html" | "application/xhtml+xml"
        );
    if !is_html {
        return (collected, None);
    }

    let effective_host = url::Url::parse(&resp.url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| seed_host.to_string());

    let doc = Document::parse(&resp.body, &resp.url, resp.charset.as_deref());
    let opts = ExtractOptions::markdown(resp.url.clone());
    let mut scratch = String::new();
    let Ok((_, raw_links)) = doc.extract_markdown_and_links(&opts, &mut scratch) else {
        return (collected, None);
    };

    for link in raw_links {
        if collected.len() >= max_urls {
            break;
        }
        if let Some(valid_url) = validate_same_host(&link, &effective_host)
            && matches_path_prefix(&valid_url, path_prefix)
            && !bs_core::url_norm::is_crawl_trap(&valid_url)
            && url::Url::parse(&valid_url)
                .map(|u| !has_ignored_extension(u.path()))
                .unwrap_or(false)
            && seen.insert(valid_url.clone())
        {
            collected.push(valid_url);
        }
    }
    (collected, None)
}

async fn fetch_text_non_html(fetcher: &dyn Fetcher, url: &str, timeout_ms: u64) -> Option<String> {
    let mut req = FetchRequest::get(url.to_string());
    req.timeout_ms = timeout_ms;
    req.allow_fallbacks = false;
    req.solve_challenges = false;

    let resp = fetcher.fetch(req).await.ok()?;
    if !(200..300).contains(&resp.status) {
        return None;
    }
    if is_html_soft_404(&resp.body) {
        return None;
    }
    let text = String::from_utf8_lossy(&resp.body).into_owned();
    if text.trim().is_empty() {
        return None;
    }
    Some(text)
}

fn is_html_soft_404(body: &[u8]) -> bool {
    bs_core::md_sanitize::looks_like_html_prefix(body)
}

fn looks_like_sitemap_xml(xml: &str) -> bool {
    let lower = xml.to_ascii_lowercase();
    lower.contains("<loc") && (lower.contains("<urlset") || lower.contains("<sitemapindex"))
}

fn is_sitemap_index(xml: &str) -> bool {
    xml.to_ascii_lowercase().contains("<sitemapindex")
}

fn extract_xml_locs(xml: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut cursor = 0_usize;

    while out.len() < MAX_LOCS_PER_SITEMAP
        && let Some(rel_start) = lower[cursor..].find("<loc")
    {
        let tag_start = cursor + rel_start;
        let Some(rel_gt) = lower[tag_start..].find('>') else {
            break;
        };
        let content_start = tag_start + rel_gt + 1;
        let Some(rel_end) = lower[content_start..].find("</loc>") else {
            break;
        };
        let content_end = content_start + rel_end;
        let raw_inner = xml[content_start..content_end].trim();
        let unquoted = raw_inner
            .strip_prefix("<![CDATA[")
            .and_then(|s| s.strip_suffix("]]>"))
            .unwrap_or(raw_inner)
            .trim();
        let decoded = unescape_xml_entities(unquoted);
        if !decoded.is_empty() {
            out.push(decoded);
        }
        cursor = content_end + "</loc>".len();
    }
    out
}

fn unescape_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn hosts_equivalent(a: &str, b: &str) -> bool {
    let a_norm = a.strip_prefix("www.").unwrap_or(a);
    let b_norm = b.strip_prefix("www.").unwrap_or(b);
    a_norm.eq_ignore_ascii_case(b_norm)
}

fn validate_same_host(raw_url: &str, seed_host: &str) -> Option<String> {
    let validated = validate_url(raw_url).ok()?;
    if !hosts_equivalent(&validated.host, seed_host) {
        return None;
    }
    Some(validated.url.into())
}

fn seed_path_prefix(v: &ValidatedUrl) -> Option<String> {
    let trimmed = v.url.path().trim_end_matches('/');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn matches_path_prefix(raw_url: &str, prefix: Option<&str>) -> bool {
    let Some(prefix) = prefix else {
        return true;
    };
    let Ok(parsed) = url::Url::parse(raw_url) else {
        return false;
    };
    let path = parsed.path();
    path == prefix || (path.starts_with(prefix) && path.as_bytes().get(prefix.len()) == Some(&b'/'))
}

fn origin_from_validated(v: &ValidatedUrl) -> String {
    let scheme = v.url.scheme();
    let default_port = if scheme == "https" { 443 } else { 80 };
    let host_part = if v.host.contains(':') {
        format!("[{}]", v.host)
    } else {
        v.host.clone()
    };
    if v.port != default_port {
        format!("{scheme}://{host_part}:{}", v.port)
    } else {
        format!("{scheme}://{host_part}")
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use async_trait::async_trait;
    use bs_core::{
        error::BeastError,
        traits::{FetchRequest, FetchResponse, Fetcher},
    };
    use bytes::Bytes;

    use super::*;

    struct MockFetcher {
        responses: HashMap<String, (u16, String, Vec<u8>)>,
    }

    impl MockFetcher {
        fn new(entries: Vec<(&str, u16, &str, &[u8])>) -> Self {
            let responses = entries
                .into_iter()
                .map(|(url, status, ct, body)| {
                    (url.to_string(), (status, ct.to_string(), body.to_vec()))
                })
                .collect();
            Self { responses }
        }
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
            match self.responses.get(&request.url) {
                Some((status, ct, body)) => Ok(FetchResponse {
                    url: request.url,
                    status: *status,
                    content_type: ct.clone(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: Bytes::from(body.clone()),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                }),
                None => Err(BeastError::HttpStatus(404)),
            }
        }
    }

    #[tokio::test]
    async fn maps_llms_robots_sitemaps_and_1hop_links() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/llms.txt",
                200,
                "text/plain",
                b"# Example\n> Docs",
            ),
            (
                "https://example.com/llms-full.txt",
                200,
                "text/html",
                b"<!DOCTYPE html><html><body>404 Not Found</body></html>",
            ),
            (
                "https://example.com/robots.txt",
                200,
                "text/plain",
                b"User-agent: *\nSitemap: https://example.com/sitemap-index.xml\nSitemap: https://evil.test/sitemap.xml\n",
            ),
            (
                "https://example.com/sitemap.xml",
                200,
                "text/html",
                b"  <html><body>Soft 404</body></html>",
            ),
            (
                "https://example.com/sitemap-index.xml",
                200,
                "application/xml",
                br#"<?xml version="1.0"?>
                <sitemapindex>
                    <sitemap><loc>https://example.com/sitemap-docs.xml</loc></sitemap>
                    <sitemap><loc>http://127.0.0.1/internal.xml</loc></sitemap>
                </sitemapindex>"#,
            ),
            (
                "https://example.com/sitemap-docs.xml",
                200,
                "application/xml",
                br#"<urlset>
                    <url><loc>https://example.com/docs/intro</loc></url>
                    <url><loc><![CDATA[https://example.com/docs/api?v=1&lang=en]]></loc></url>
                    <url><loc>https://other.com/offsite</loc></url>
                    <url><loc>http://169.254.169.254/latest/meta-data/</loc></url>
                </urlset>"#,
            ),
            (
                "https://example.com/",
                200,
                "text/html",
                br#"<html><body>
                    <a href="/docs/intro">Intro</a>
                    <a href="/pricing">Pricing</a>
                    <a href="https://external.org/out">Out</a>
                    <a href="/logo.png">Logo</a>
                </body></html>"#,
            ),
        ]);

        let cfg = MapConfig::for_url("https://example.com/");
        let res = map_site(&fetcher, &cfg).await.expect("map_site succeeds");

        assert_eq!(res.seed_url, "https://example.com/");
        assert_eq!(res.llms_txt.as_deref(), Some("# Example\n> Docs"));
        assert!(res.llms_full_txt.is_none());
        assert_eq!(
            res.sitemaps,
            vec![
                "https://example.com/sitemap-index.xml",
                "https://example.com/sitemap-docs.xml",
            ]
        );
        assert_eq!(
            res.urls,
            vec![
                "https://example.com/docs/intro",
                "https://example.com/pricing",
                "https://example.com/docs/api?v=1&lang=en",
            ]
        );
    }

    #[tokio::test]
    async fn respects_max_sitemap_depth_and_max_urls() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/sitemap.xml",
                200,
                "application/xml",
                br#"<sitemapindex>
                    <sitemap><loc>https://example.com/sm-1.xml</loc></sitemap>
                </sitemapindex>"#,
            ),
            (
                "https://example.com/sm-1.xml",
                200,
                "application/xml",
                br#"<sitemapindex>
                    <sitemap><loc>https://example.com/sm-2.xml</loc></sitemap>
                </sitemapindex>"#,
            ),
            (
                "https://example.com/sm-2.xml",
                200,
                "application/xml",
                br#"<urlset>
                    <url><loc>https://example.com/deep</loc></url>
                </urlset>"#,
            ),
        ]);

        let mut cfg = MapConfig::for_url("https://example.com/");
        cfg.max_sitemap_depth = 1;
        cfg.include_links = false;

        let res = map_site(&fetcher, &cfg).await.expect("map_site succeeds");
        assert!(res.urls.is_empty());
        assert_eq!(
            res.sitemaps,
            vec![
                "https://example.com/sitemap.xml",
                "https://example.com/sm-1.xml",
            ]
        );
    }

    #[tokio::test]
    async fn rejects_ssrf_seed_url() {
        let fetcher = MockFetcher::new(vec![]);
        let cfg = MapConfig::for_url("http://127.0.0.1:8080/");
        assert!(map_site(&fetcher, &cfg).await.is_err());
    }

    #[tokio::test]
    async fn scopes_non_root_seed_path_unless_whole_site() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/sitemap.xml",
                200,
                "application/xml",
                br#"<urlset>
                    <url><loc>https://example.com/docs</loc></url>
                    <url><loc>https://example.com/docs/guide</loc></url>
                    <url><loc>https://example.com/docs-v2/intro</loc></url>
                    <url><loc>https://example.com/pricing</loc></url>
                </urlset>"#,
            ),
            (
                "https://example.com/docs/start",
                200,
                "text/html",
                br#"<html><body>
                    <a href="/docs/faq">FAQ</a>
                    <a href="/blog/post">Blog</a>
                </body></html>"#,
            ),
        ]);

        let scoped_cfg = MapConfig::for_url("https://example.com/docs/");
        let scoped = map_site(&fetcher, &scoped_cfg).await.expect("scoped map");
        assert_eq!(
            scoped.urls,
            vec!["https://example.com/docs", "https://example.com/docs/guide",]
        );

        let mut whole_cfg = MapConfig::for_url("https://example.com/docs/start");
        whole_cfg.whole_site = true;
        let whole = map_site(&fetcher, &whole_cfg).await.expect("whole map");
        assert!(
            whole
                .urls
                .contains(&"https://example.com/pricing".to_string())
        );
        assert!(
            whole
                .urls
                .contains(&"https://example.com/docs-v2/intro".to_string())
        );
        assert!(
            whole
                .urls
                .contains(&"https://example.com/blog/post".to_string())
        );
    }

    #[tokio::test]
    async fn skips_deep_sitemap_index_when_path_prefix_and_seed_links_match() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/sitemap.xml",
                200,
                "application/xml",
                br#"<sitemapindex>
                    <sitemap><loc>https://example.com/sitemap-deep.xml</loc></sitemap>
                </sitemapindex>"#,
            ),
            (
                "https://example.com/sitemap-deep.xml",
                200,
                "application/xml",
                br#"<urlset>
                    <url><loc>https://example.com/docs/from-deep-sitemap</loc></url>
                </urlset>"#,
            ),
            (
                "https://example.com/docs",
                200,
                "text/html",
                br#"<html><body>
                    <a href="/docs/intro">Intro</a>
                </body></html>"#,
            ),
        ]);

        let cfg = MapConfig::for_url("https://example.com/docs");
        let res = map_site(&fetcher, &cfg).await.expect("map_site succeeds");
        assert_eq!(res.urls, vec!["https://example.com/docs/intro"]);
        assert_eq!(res.sitemaps, vec!["https://example.com/sitemap.xml"]);
    }

    #[tokio::test]
    async fn allows_apex_www_equivalence_and_falls_back_to_seed() {
        assert!(hosts_equivalent("rust-lang.org", "www.rust-lang.org"));
        assert!(hosts_equivalent("www.rust-lang.org", "rust-lang.org"));
        assert!(!hosts_equivalent("rust-lang.org", "docs.rs"));

        let fetcher = MockFetcher::new(vec![(
            "https://example.com/",
            200,
            "text/html",
            br#"<html><body><a href="https://other.example/">External</a></body></html>"#,
        )]);
        let cfg = MapConfig::for_url("https://example.com/");
        let res = map_site(&fetcher, &cfg).await.expect("map_site succeeds");
        assert_eq!(res.urls, vec!["https://example.com/"]);
    }

    #[tokio::test]
    async fn discovers_agents_md_and_rejects_html_soft_404() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/AGENTS.md",
                200,
                "text/markdown",
                b"# AGENTS\nUse `/llms.txt` for docs.",
            ),
            (
                "https://example.com/llms.txt",
                200,
                "text/plain",
                b"# Example LLMs",
            ),
            (
                "https://example.com/",
                200,
                "text/html",
                br#"<html><body><a href="/docs">Docs</a></body></html>"#,
            ),
        ]);

        let cfg = MapConfig::for_url("https://example.com/");
        let discovery = discover_site(&fetcher, &cfg)
            .await
            .expect("discover_site succeeds");
        assert_eq!(
            discovery.agents_md.as_deref(),
            Some("# AGENTS\nUse `/llms.txt` for docs.")
        );
        assert_eq!(discovery.map.llms_txt.as_deref(), Some("# Example LLMs"));
        assert_eq!(discovery.map.urls, vec!["https://example.com/docs"]);

        let soft_404_fetcher = MockFetcher::new(vec![(
            "https://example.com/AGENTS.md",
            200,
            "text/html",
            b"<!DOCTYPE html><html><body>Not Found</body></html>",
        )]);
        let missing = probe_agents_md(&soft_404_fetcher, "https://example.com/", 5_000)
            .await
            .expect("probe_agents_md succeeds");
        assert!(missing.is_none());

        assert!(
            probe_agents_md(&soft_404_fetcher, "http://127.0.0.1/", 5_000)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn filters_crawl_traps_from_sitemap_and_seed_links() {
        let fetcher = MockFetcher::new(vec![
            (
                "https://example.com/sitemap.xml",
                200,
                "application/xml",
                br#"<urlset>
                    <url><loc>https://example.com/docs/ok</loc></url>
                    <url><loc>https://example.com/items?page=200</loc></url>
                    <url><loc>https://example.com/calendar/view?month=2026-04</loc></url>
                </urlset>"#,
            ),
            (
                "https://example.com/",
                200,
                "text/html",
                br#"<html><body>
                    <a href="/guide">Guide</a>
                    <a href="/shop?filter=a&amp;sort=price&amp;color=red&amp;size=m">Trap</a>
                </body></html>"#,
            ),
        ]);

        let cfg = MapConfig::for_url("https://example.com/");
        let res = map_site(&fetcher, &cfg).await.expect("map_site succeeds");
        assert_eq!(
            res.urls,
            vec!["https://example.com/guide", "https://example.com/docs/ok"]
        );
    }
}
