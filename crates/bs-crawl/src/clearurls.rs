//! Runtime-only tracking-parameter ruleset loader with redirections disabled.
//!
//! External `LGPL-3.0` tracking-parameter lists are **never** bundled in the
//! binary. Callers may supply a runtime-fetched JSON ruleset matching the
//! standard `providers` schema (`globalRules`, per-provider `rules` and
//! `referralMarketing`).
//!
//! For SSRF and open-redirect safety, `redirections` and `forceRedirection`
//! entries are **strictly ignored** during both loading and URL cleaning. All
//! parameter matching is linear (`HashSet` exact keys + simple `starts_with`
//! prefixes) to guarantee zero ReDoS backtracking risk.

use std::collections::{HashMap, HashSet};

use bs_core::{
    error::{BeastError, Result},
    url_norm::{host_key, strip_tracking_params_bounded},
};
use serde::Deserialize;

/// Hard maximum byte size accepted for a runtime-loaded tracking ruleset JSON.
pub const MAX_RULESET_BYTES: usize = 4 * 1024 * 1024;

/// Maximum byte length returned on the queryless URL fast path (4 KiB).
const MAX_QUERYLESS_URL_BYTES: usize = 4 * 1024;

/// Summary statistics for a loaded runtime tracking-parameter ruleset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearUrlsStats {
    /// Total provider entries parsed from the JSON document.
    pub provider_count: usize,
    /// Number of literal or `prefix*` global parameter rules retained.
    pub global_rule_count: usize,
    /// Number of provider-scoped literal/prefix parameter rules retained.
    pub provider_rule_count: usize,
    /// Number of `redirections` / `forceRedirection` entries ignored for safety.
    pub redirections_ignored_count: usize,
    /// Always `true`: redirection unwrapping is disabled unconditionally.
    pub redirections_disabled: bool,
}

#[derive(Debug, Deserialize)]
struct RawRuleset {
    #[serde(default)]
    providers: HashMap<String, RawProvider>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawProvider {
    #[serde(default)]
    url_pattern: String,
    #[serde(default)]
    rules: Vec<String>,
    #[serde(default)]
    referral_marketing: Vec<String>,
    #[serde(default)]
    redirections: Vec<String>,
    #[serde(default)]
    force_redirection: bool,
}

/// Compiled linear-time tracking-parameter ruleset loaded from runtime JSON.
#[derive(Debug, Clone, Default)]
pub struct ClearUrlsRuleset {
    global_keys: HashSet<String>,
    global_prefixes: Vec<String>,
    /// Provider name / domain token -> compiled keys (lowercase).
    provider_keys: HashMap<String, Vec<String>>,
    stats: ClearUrlsStats,
}

impl Default for ClearUrlsStats {
    fn default() -> Self {
        Self {
            provider_count: 0,
            global_rule_count: 0,
            provider_rule_count: 0,
            redirections_ignored_count: 0,
            redirections_disabled: true,
        }
    }
}

impl ClearUrlsRuleset {
    /// Parses a runtime-fetched ruleset JSON payload.
    ///
    /// Rejects payloads larger than [`MAX_RULESET_BYTES`] and strictly ignores
    /// all `redirections` and `forceRedirection` directives.
    ///
    /// # Errors
    ///
    /// Returns [`BeastError::Config`] if the payload exceeds
    /// [`MAX_RULESET_BYTES`] or is not valid JSON matching the expected schema.
    pub fn from_runtime_json(json_bytes: &[u8]) -> Result<Self> {
        if json_bytes.len() > MAX_RULESET_BYTES {
            return Err(BeastError::Config(format!(
                "tracking ruleset exceeds maximum allowed size ({} > {MAX_RULESET_BYTES} bytes)",
                json_bytes.len()
            )));
        }
        let value: serde_json::Value = serde_json::from_slice(json_bytes)
            .map_err(|e| BeastError::Config(format!("invalid tracking ruleset JSON: {e}")))?;
        if !value.is_object() {
            return Err(BeastError::Config(
                "invalid tracking ruleset JSON: root must be a JSON object".to_string(),
            ));
        }
        let raw: RawRuleset = serde_json::from_value(value)
            .map_err(|e| BeastError::Config(format!("invalid tracking ruleset JSON: {e}")))?;

        let mut ruleset = Self {
            stats: ClearUrlsStats {
                provider_count: raw.providers.len(),
                redirections_disabled: true,
                ..ClearUrlsStats::default()
            },
            ..Self::default()
        };

        for (name, provider) in raw.providers {
            // Redirections are strictly disabled to prevent open-redirect / SSRF chains.
            ruleset.stats.redirections_ignored_count += provider.redirections.len();
            if provider.force_redirection {
                ruleset.stats.redirections_ignored_count += 1;
            }

            let is_global = name.eq_ignore_ascii_case("globalrules");
            let mut extracted = Vec::new();
            for rule in provider
                .rules
                .into_iter()
                .chain(provider.referral_marketing)
            {
                if let Some(simple) = normalize_simple_param_rule(&rule) {
                    extracted.push(simple);
                }
            }

            if is_global {
                for rule in extracted {
                    if let Some(prefix) = rule.strip_suffix('*') {
                        if !prefix.is_empty()
                            && !ruleset.global_prefixes.iter().any(|p| p == prefix)
                        {
                            ruleset.global_prefixes.push(prefix.to_string());
                        }
                    } else {
                        ruleset.global_keys.insert(rule);
                    }
                    ruleset.stats.global_rule_count += 1;
                }
            } else if !extracted.is_empty() {
                ruleset.stats.provider_rule_count += extracted.len();
                let key = provider_match_token(&name, &provider.url_pattern);
                if !key.is_empty() {
                    ruleset
                        .provider_keys
                        .entry(key)
                        .or_default()
                        .extend(extracted);
                }
            }
        }

        Ok(ruleset)
    }

    /// Returns statistics describing the loaded ruleset.
    #[must_use]
    pub const fn stats(&self) -> &ClearUrlsStats {
        &self.stats
    }

    /// Returns `true` unconditionally; redirection unwrapping is never enabled.
    #[must_use]
    pub const fn redirections_disabled(&self) -> bool {
        self.stats.redirections_disabled
    }

    /// Strips matching tracking query parameters from `raw` in linear time.
    ///
    /// Never follows or unwraps redirect target parameters (`redirect=`, `url=`,
    /// `u=`, etc.). Uses Rust `1.101.0` byte-slice [`<[u8]>::split_once`] to
    /// skip URL parsing on URLs that have no query string.
    #[optimize(speed)]
    #[must_use]
    pub fn clean_url(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        // Fast path: no `?` before `#` means no query string to strip.
        let before_fragment = trimmed
            .as_bytes()
            .split_once(|&b| b == b'#')
            .map_or(trimmed.as_bytes(), |(head, _)| head);
        if before_fragment.split_once(|&b| b == b'?').is_none() {
            return truncate_utf8_bytes(trimmed, MAX_QUERYLESS_URL_BYTES).to_string();
        }

        let mut extra: Vec<String> =
            Vec::with_capacity(self.global_keys.len() + self.global_prefixes.len() + 8);
        for key in &self.global_keys {
            extra.push(key.clone());
        }
        for prefix in &self.global_prefixes {
            extra.push(format!("{prefix}*"));
        }

        if let Some(host) = host_key(trimmed) {
            for (token, rules) in &self.provider_keys {
                if host_matches_token(&host, token) {
                    extra.extend(rules.iter().cloned());
                }
            }
        }

        let refs: Vec<&str> = extra.iter().map(String::as_str).collect();
        strip_tracking_params_bounded(trimmed, &refs)
    }
}

fn host_matches_token(host: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    if host == token {
        return true;
    }
    // Enforce dot boundaries so `"google"` matches `google.com` and `www.google.com`,
    // but NOT `evilgoogle.com` or `googleevil.com`.
    if host.ends_with(&format!(".{token}")) || host.starts_with(&format!("{token}.")) {
        return true;
    }
    host.contains(&format!(".{token}."))
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Converts a simple parameter rule string into a lowercase literal or `prefix*`
/// token, rejecting complex backtracking regex constructs.
fn normalize_simple_param_rule(rule: &str) -> Option<String> {
    let trimmed = rule
        .trim()
        .trim_start_matches(['?', '&', '^'])
        .trim_end_matches('$');
    if trimmed.is_empty() || trimmed.len() > 64 {
        return None;
    }
    if let Some(prefix) = trimmed
        .strip_suffix(".*")
        .or_else(|| trimmed.strip_suffix('*'))
        && is_plain_param_token(prefix)
    {
        return Some(format!("{}*", prefix.to_ascii_lowercase()));
    }
    if is_plain_param_token(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }
    None
}

fn is_plain_param_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn provider_match_token(name: &str, url_pattern: &str) -> String {
    let cleaned = name.trim().to_ascii_lowercase();
    if !cleaned.is_empty()
        && cleaned
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
    {
        return cleaned;
    }
    url_pattern
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .find(|part| part.len() >= 3 && !matches!(*part, "https" | "http" | "www" | "com"))
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RULESET: &[u8] = br#"{
        "providers": {
            "globalRules": {
                "rules": ["utm_.*", "fbclid", "mc_eid", "complex(?:a+)+b"],
                "referralMarketing": ["ref_tag"]
            },
            "example": {
                "urlPattern": "^https?://example\\.com",
                "rules": ["ex_track", "pk_.*"],
                "redirections": ["^https?://example\\.com/go\\?target=(.*)"],
                "forceRedirection": true
            }
        }
    }"#;

    #[test]
    fn parses_runtime_ruleset_and_disables_redirections() {
        let rs = ClearUrlsRuleset::from_runtime_json(SAMPLE_RULESET).expect("parse ruleset");
        let stats = rs.stats();
        assert!(rs.redirections_disabled());
        assert_eq!(stats.provider_count, 2);
        // 1 redirection pattern + forceRedirection flag
        assert_eq!(stats.redirections_ignored_count, 2);
        // Complex nested quantifier regex is safely rejected.
        assert_eq!(stats.global_rule_count, 4);
        assert_eq!(stats.provider_rule_count, 2);

        // Tracking params are stripped, redirect target stays untouched (never unwrapped).
        let cleaned = rs.clean_url(
            "https://example.com/go?target=https%3A%2F%2Fevil.test&ex_track=1&pk_kwd=abc&utm_source=nl&ref_tag=top&keep=ok#frag",
        );
        assert_eq!(
            cleaned,
            "https://example.com/go?target=https%3A%2F%2Fevil.test&keep=ok#frag"
        );
    }

    #[test]
    fn fast_path_preserves_queryless_url_and_caps_oversized_ruleset() {
        let rs = ClearUrlsRuleset::from_runtime_json(SAMPLE_RULESET).expect("parse ruleset");
        assert_eq!(
            rs.clean_url("https://example.com/docs#intro"),
            "https://example.com/docs#intro"
        );

        let too_big = vec![b' '; MAX_RULESET_BYTES + 1];
        assert!(ClearUrlsRuleset::from_runtime_json(&too_big).is_err());
        assert!(ClearUrlsRuleset::from_runtime_json(b"{not json").is_err());
        assert!(ClearUrlsRuleset::from_runtime_json(b"[]").is_err());
        assert!(ClearUrlsRuleset::from_runtime_json(b"null").is_err());
        assert!(ClearUrlsRuleset::from_runtime_json(b"42").is_err());
    }

    #[test]
    fn rejects_dot_only_hosts_without_modifying() {
        let rs = ClearUrlsRuleset::from_runtime_json(SAMPLE_RULESET).expect("parse ruleset");
        assert_eq!(
            rs.clean_url("https://./p?utm_source=x"),
            "https://./p?utm_source=x"
        );
    }

    #[test]
    fn domain_matching_enforces_dot_boundaries() {
        let raw = br#"{
            "providers": {
                "google": {
                    "urlPattern": "^https?://([a-z0-9-]+\\.)*google\\.",
                    "rules": ["ei", "ved"]
                }
            }
        }"#;
        let rs = ClearUrlsRuleset::from_runtime_json(raw).expect("parse ruleset");
        assert_eq!(
            rs.clean_url("https://evilgoogle.com/search?ei=abc&q=1"),
            "https://evilgoogle.com/search?ei=abc&q=1"
        );
        assert_eq!(
            rs.clean_url("https://googleevil.com/search?ei=abc&q=1"),
            "https://googleevil.com/search?ei=abc&q=1"
        );
        assert_eq!(
            rs.clean_url("https://www.google.com/search?ei=abc&q=1"),
            "https://www.google.com/search?q=1"
        );
        assert_eq!(
            rs.clean_url("https://google.co.uk/search?ved=xyz&q=1"),
            "https://google.co.uk/search?q=1"
        );
    }

    #[test]
    fn queryless_fast_path_caps_by_bytes_on_utf8_boundary() {
        let rs = ClearUrlsRuleset::from_runtime_json(SAMPLE_RULESET).expect("parse ruleset");
        // Each 'é' is 2 bytes; 10_000 chars = 20_000 bytes > 16 KiB.
        let url = format!("https://example.com/{}", "é".repeat(10_000));
        let out = rs.clean_url(&url);
        assert!(out.len() <= MAX_QUERYLESS_URL_BYTES);
        assert!(out.starts_with("https://example.com/"));
    }
}
