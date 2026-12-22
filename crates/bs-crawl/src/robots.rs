//! RFC 9309 `robots.txt` parser and per-origin async cache.

use std::{collections::HashMap, sync::Arc, time::Duration};

use bs_core::{
    cache::TtlLruCache,
    error::BeastError,
    traits::{FetchRequest, Fetcher, ImpersonateProfile},
};
use tokio::sync::Mutex;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
struct PathRule {
    allow: bool,
    pattern: String,
}

#[derive(Debug, Default, Clone)]
struct AgentGroup {
    agents: Vec<String>,
    rules: Vec<PathRule>,
    crawl_delay: Option<Duration>,
    request_rate_delay: Option<Duration>,
}

const MAX_ROBOTS_SITEMAPS: usize = 64;
const MAX_ROBOTS_GROUPS: usize = 1024;
const MAX_ROBOTS_RULES_PER_GROUP: usize = 1024;
const MAX_ROBOTS_DELAY_SECS: f64 = 300.0;
const MAX_ROBOTS_CACHE_ORIGINS: usize = 1024;
const MAX_ROBOTS_CACHE_BYTES: usize = 4 * 1024 * 1024;
const MAX_ROBOTS_LOCKS: usize = 512;
const ROBOTS_CACHE_TTL: Duration = Duration::from_secs(3600);

/// Compiled `robots.txt` ruleset for a specific `User-Agent` on a single origin.
#[derive(Debug, Clone, Default)]
pub struct RobotsRules {
    rules: Vec<PathRule>,
    crawl_delay: Option<Duration>,
    request_rate_delay: Option<Duration>,
    sitemaps: Vec<String>,
}

impl RobotsRules {
    /// Returns a permissive ruleset allowing all paths with no delay.
    #[must_use]
    pub fn allow_all() -> Self {
        Self::default()
    }

    /// Returns a restrictive ruleset disallowing all paths.
    #[must_use]
    pub fn disallow_all() -> Self {
        Self {
            rules: vec![PathRule {
                allow: false,
                pattern: "/".to_string(),
            }],
            crawl_delay: None,
            request_rate_delay: None,
            sitemaps: Vec::new(),
        }
    }

    /// Parses `robots.txt` content and selects the best-matching group for `user_agent`.
    ///
    /// # Examples
    ///
    /// ```
    /// use bs_crawl::robots::RobotsRules;
    ///
    /// let raw = "User-agent: *\nDisallow: /admin/\nAllow: /admin/public\nCrawl-delay: 1.5\n";
    /// let rules = RobotsRules::parse(raw, "BeastSearchBot/0.1");
    /// assert!(rules.is_allowed("/index.html"));
    /// assert!(!rules.is_allowed("/admin/secret"));
    /// assert!(rules.is_allowed("/admin/public"));
    /// assert_eq!(rules.min_delay().map(|d| d.as_millis()), Some(1500));
    /// ```
    #[must_use]
    pub fn parse(content: &str, user_agent: &str) -> Self {
        let stripped = content.strip_prefix('\u{feff}').unwrap_or(content);
        let mut groups: Vec<AgentGroup> = Vec::new();
        let mut current = AgentGroup::default();
        let mut seen_non_ua_directive = false;
        let mut sitemaps: Vec<String> = Vec::new();

        for raw_line in stripped.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((field_raw, val_raw)) = line.split_once(':') else {
                continue;
            };
            let field = field_raw.trim().to_ascii_lowercase();
            let val = val_raw.trim();

            if field == "sitemap" {
                if !val.is_empty()
                    && sitemaps.len() < MAX_ROBOTS_SITEMAPS
                    && !sitemaps.iter().any(|s| s == val)
                {
                    sitemaps.push(val.to_string());
                }
                continue;
            }

            if field == "user-agent" {
                if seen_non_ua_directive && !current.agents.is_empty() {
                    if groups.len() < MAX_ROBOTS_GROUPS {
                        groups.push(current);
                    }
                    current = AgentGroup::default();
                    seen_non_ua_directive = false;
                }
                if !val.is_empty() && current.agents.len() < MAX_ROBOTS_RULES_PER_GROUP {
                    current.agents.push(val.to_ascii_lowercase());
                }
                continue;
            }

            if current.agents.is_empty() {
                continue;
            }
            seen_non_ua_directive = true;

            match field.as_str() {
                "disallow" => {
                    if !val.is_empty() && current.rules.len() < MAX_ROBOTS_RULES_PER_GROUP {
                        current.rules.push(PathRule {
                            allow: false,
                            pattern: val.to_string(),
                        });
                    }
                }
                "allow" => {
                    if !val.is_empty() && current.rules.len() < MAX_ROBOTS_RULES_PER_GROUP {
                        current.rules.push(PathRule {
                            allow: true,
                            pattern: val.to_string(),
                        });
                    }
                }
                "crawl-delay" => {
                    if let Ok(secs) = val.parse::<f64>()
                        && secs.is_finite()
                        && secs >= 0.0
                    {
                        current.crawl_delay =
                            Some(Duration::from_secs_f64(secs.min(MAX_ROBOTS_DELAY_SECS)));
                    }
                }
                "request-rate" => {
                    if let Some(delay) = parse_request_rate(val) {
                        current.request_rate_delay = Some(delay);
                    }
                }
                _ => {}
            }
        }
        if !current.agents.is_empty() && groups.len() < MAX_ROBOTS_GROUPS {
            groups.push(current);
        }

        let mut selected = select_matching_group(&groups, user_agent);
        selected.sitemaps = sitemaps;
        selected
    }

    /// Returns any `Sitemap:` URLs declared in `robots.txt` (capped).
    #[must_use]
    pub fn sitemaps(&self) -> &[String] {
        &self.sitemaps
    }

    /// Returns `true` if `path_and_query` (e.g. `"/docs?v=1"`) is permitted.
    #[must_use]
    pub fn is_allowed(&self, path_and_query: &str) -> bool {
        let target = if path_and_query.is_empty() {
            "/"
        } else {
            path_and_query
        };

        let mut best_len: Option<usize> = None;
        let mut best_allow = true;

        for rule in &self.rules {
            if pattern_matches(&rule.pattern, target) {
                let len = rule.pattern.len();
                let better = match best_len {
                    None => true,
                    Some(prev) if len > prev => true,
                    Some(prev) if len == prev => rule.allow && !best_allow,
                    _ => false,
                };
                if better {
                    best_len = Some(len);
                    best_allow = rule.allow;
                }
            }
        }
        best_allow
    }

    /// Returns the effective minimum delay from `Crawl-delay` and `Request-rate`.
    #[must_use]
    pub fn min_delay(&self) -> Option<Duration> {
        match (self.crawl_delay, self.request_rate_delay) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }
}

fn parse_request_rate(val: &str) -> Option<Duration> {
    let rate_part = val.split_whitespace().next()?;
    let (req_str, sec_str) = rate_part.split_once('/')?;
    let requests: f64 = req_str.trim().parse().ok()?;
    let seconds: f64 = sec_str.trim().parse().ok()?;
    if requests > 0.0 && seconds >= 0.0 && requests.is_finite() && seconds.is_finite() {
        let delay = (seconds / requests).clamp(0.0, MAX_ROBOTS_DELAY_SECS);
        Some(Duration::from_secs_f64(delay))
    } else {
        None
    }
}

fn select_matching_group(groups: &[AgentGroup], user_agent: &str) -> RobotsRules {
    let ua_token = user_agent
        .split('/')
        .next()
        .unwrap_or(user_agent)
        .trim()
        .to_ascii_lowercase();

    let mut specific_match: Option<(usize, &AgentGroup)> = None;
    let mut wildcard_rules: Option<&AgentGroup> = None;

    for group in groups {
        for agent in &group.agents {
            if agent == "*" {
                if wildcard_rules.is_none() {
                    wildcard_rules = Some(group);
                }
            } else if !ua_token.is_empty() && ua_token.contains(agent.as_str()) {
                let score = agent.len();
                if specific_match.is_none_or(|(best, _)| score > best) {
                    specific_match = Some((score, group));
                }
            }
        }
    }

    let chosen = specific_match.map(|(_, g)| g).or(wildcard_rules);
    match chosen {
        Some(g) => RobotsRules {
            rules: g.rules.clone(),
            crawl_delay: g.crawl_delay,
            request_rate_delay: g.request_rate_delay,
            sitemaps: Vec::new(),
        },
        None => RobotsRules::allow_all(),
    }
}

fn pattern_matches(pattern: &str, target: &str) -> bool {
    let (core, anchored_end) = match pattern.strip_suffix('$') {
        Some(stripped) => (stripped, true),
        None => (pattern, false),
    };
    let parts: Vec<&str> = core.split('*').collect();
    if parts.len() == 1 {
        return if anchored_end {
            target == core
        } else {
            target.starts_with(core)
        };
    }

    let mut pos = 0_usize;
    let first = parts[0];
    if !first.is_empty() {
        if !target.starts_with(first) {
            return false;
        }
        pos = first.len();
    }

    for part in &parts[1..parts.len() - 1] {
        if part.is_empty() {
            continue;
        }
        let Some(idx) = target[pos..].find(part) else {
            return false;
        };
        pos += idx + part.len();
    }

    let last = parts[parts.len() - 1];
    if last.is_empty() {
        return !anchored_end || pos <= target.len();
    }
    if anchored_end {
        target[pos..].ends_with(last)
    } else {
        target[pos..].contains(last)
    }
}

/// Async per-origin cache that fetches and evaluates `robots.txt` on demand.
pub struct RobotsCache {
    fetcher: Arc<dyn Fetcher>,
    user_agent: String,
    impersonate: ImpersonateProfile,
    cache: TtlLruCache<String, Arc<RobotsRules>>,
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl RobotsCache {
    /// Creates a new [`RobotsCache`] using `fetcher` and `user_agent`.
    #[must_use]
    pub fn new(
        fetcher: Arc<dyn Fetcher>,
        user_agent: impl Into<String>,
        impersonate: ImpersonateProfile,
    ) -> Self {
        Self {
            fetcher,
            user_agent: user_agent.into(),
            impersonate,
            cache: TtlLruCache::new(
                MAX_ROBOTS_CACHE_ORIGINS,
                MAX_ROBOTS_CACHE_BYTES,
                ROBOTS_CACHE_TTL,
            ),
            locks: Mutex::new(HashMap::new()),
        }
    }

    /// Checks whether `url` is allowed and returns `(allowed, robots_min_delay)`.
    pub async fn check(&self, url: &str) -> (bool, Option<Duration>) {
        let Ok(parsed) = Url::parse(url) else {
            return (false, None);
        };
        let Some(origin) = origin_key(&parsed) else {
            return (false, None);
        };
        let rules = self.rules_for_origin(&origin).await;
        let mut path_query = parsed.path().to_string();
        if path_query.is_empty() {
            path_query.push('/');
        }
        if let Some(q) = parsed.query() {
            path_query.push('?');
            path_query.push_str(q);
        }
        (rules.is_allowed(&path_query), rules.min_delay())
    }

    async fn rules_for_origin(&self, origin: &str) -> Arc<RobotsRules> {
        let key = origin.to_string();
        if let Some(existing) = self.cache.get(&key) {
            return existing;
        }

        let origin_lock = {
            let mut locks = self.locks.lock().await;
            if locks.len() >= MAX_ROBOTS_LOCKS {
                locks.retain(|_, arc| Arc::strong_count(arc) > 1);
            }
            locks
                .entry(key.clone())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _guard = origin_lock.lock().await;

        let rules = if let Some(existing) = self.cache.get(&key) {
            existing
        } else {
            let fetched = Arc::new(self.fetch_rules(origin).await);
            let approx_bytes = rules_approx_bytes(&fetched).saturating_add(key.len());
            self.cache
                .insert(key.clone(), Arc::clone(&fetched), approx_bytes);
            fetched
        };

        drop(_guard);
        let mut locks = self.locks.lock().await;
        if let Some(stored) = locks.get(&key)
            && Arc::strong_count(stored) == 2
        {
            locks.remove(&key);
        }
        rules
    }

    async fn fetch_rules(&self, origin: &str) -> RobotsRules {
        let robots_url = format!("{origin}/robots.txt");
        let mut req = FetchRequest::get(robots_url);
        req.impersonate = self.impersonate;
        req.allow_fallbacks = false;
        req.solve_challenges = false;
        req.timeout_ms = 10_000;
        req.headers
            .push(("User-Agent".to_string(), self.user_agent.clone()));

        match self.fetcher.fetch(req).await {
            Ok(resp) => {
                if (200..300).contains(&resp.status) {
                    let text = String::from_utf8_lossy(&resp.body);
                    RobotsRules::parse(&text, &self.user_agent)
                } else if (400..500).contains(&resp.status) {
                    RobotsRules::allow_all()
                } else {
                    RobotsRules::disallow_all()
                }
            }
            Err(BeastError::HttpStatus(code)) if (400..500).contains(&code) => {
                RobotsRules::allow_all()
            }
            Err(_) => RobotsRules::disallow_all(),
        }
    }
}

fn rules_approx_bytes(rules: &RobotsRules) -> usize {
    let rule_bytes: usize = rules
        .rules
        .iter()
        .map(|r| r.pattern.len().saturating_add(16))
        .sum();
    let sm_bytes: usize = rules
        .sitemaps
        .iter()
        .map(|s| s.len().saturating_add(24))
        .sum();
    rule_bytes.saturating_add(sm_bytes).saturating_add(64)
}

fn origin_key(url: &Url) -> Option<String> {
    let host = url.host_str()?;
    let default_port = match url.scheme() {
        "http" => 80,
        "https" => 443,
        _ => return None,
    };
    let host_part = if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    match url.port() {
        Some(port) if port != default_port => {
            Some(format!("{}://{host_part}:{port}", url.scheme()))
        }
        _ => Some(format!("{}://{host_part}", url.scheme())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sitemaps_across_groups_with_dedup_and_cap() {
        let mut raw = String::from(
            "Sitemap: https://example.com/sitemap-top.xml\n\
             User-agent: *\n\
             Disallow: /private/\n\
             Sitemap: https://example.com/sitemap-top.xml\n\
             Sitemap: https://example.com/sitemap-news.xml\n",
        );
        for i in 0..80 {
            raw.push_str(&format!("Sitemap: https://example.com/s-{i}.xml\n"));
        }

        let rules = RobotsRules::parse(&raw, "BeastSearchBot/0.1");
        assert!(!rules.is_allowed("/private/a"));
        assert_eq!(rules.sitemaps().len(), MAX_ROBOTS_SITEMAPS);
        assert_eq!(rules.sitemaps()[0], "https://example.com/sitemap-top.xml");
        assert_eq!(rules.sitemaps()[1], "https://example.com/sitemap-news.xml");
    }

    #[test]
    fn clamps_extreme_crawl_delay_without_panicking() {
        let raw = "User-agent: *\nCrawl-delay: 1e30\nRequest-rate: 1/1e30\n";
        let rules = RobotsRules::parse(raw, "BeastSearchBot/0.2");
        assert_eq!(
            rules.min_delay(),
            Some(Duration::from_secs_f64(MAX_ROBOTS_DELAY_SECS))
        );
    }
}
