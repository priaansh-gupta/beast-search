//! Live latest-version verifier across crates.io, npm, PyPI, Go proxy, and GitHub Releases.

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    cache::{DEFAULT_VERSION_CACHE_TTL, DocsCache, fetch_cached, now_secs},
    resolve::{DocEcosystem, parse_github_repo},
};

/// Verified package or repository version metadata returned with `bs docs` results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// Latest resolved version string (e.g. `"1.40.0"` or `"v1.10.0"`).
    pub version: String,
    /// Unix epoch timestamp (seconds) when this version was verified.
    pub verified_at: u64,
    /// Authoritative registry or release endpoint used for verification.
    pub source_url: String,
    /// Whether the requested/active version matches the latest published release.
    pub is_latest: bool,
    /// Whether this verification result was served from local cache.
    pub cache_hit: bool,
}

/// Returns the registry metadata URL used to verify the latest version for `target`.
#[must_use]
pub fn version_registry_url(target: &str, ecosystem: DocEcosystem) -> Option<String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some((owner, repo)) = parse_github_repo(trimmed) {
        return Some(format!(
            "https://api.github.com/repos/{owner}/{repo}/releases/latest"
        ));
    }

    let enc = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();
    match ecosystem {
        DocEcosystem::DocsRs => Some(format!("https://crates.io/api/v1/crates/{enc}")),
        DocEcosystem::Npm => Some(format!("https://registry.npmjs.org/{trimmed}/latest")),
        DocEcosystem::Pypi => Some(format!("https://pypi.org/pypi/{enc}/json")),
        DocEcosystem::Go => Some(format!("https://proxy.golang.org/{trimmed}/@latest")),
        DocEcosystem::Mdn | DocEcosystem::Rfc => None,
    }
}

/// Extracts the latest version string from a registry JSON response.
#[must_use]
pub fn parse_latest_version_json(
    body: &[u8],
    ecosystem: DocEcosystem,
    source_url: &str,
) -> Option<String> {
    let json: Value = serde_json::from_slice(body).ok()?;
    let raw = if source_url.contains("api.github.com/repos/") {
        json.get("tag_name")
            .or_else(|| json.get("name"))
            .and_then(Value::as_str)
    } else {
        match ecosystem {
            DocEcosystem::DocsRs => json
                .pointer("/crate/max_stable_version")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| json.pointer("/crate/max_version").and_then(Value::as_str))
                .or_else(|| {
                    json.pointer("/crate/newest_version")
                        .and_then(Value::as_str)
                }),
            DocEcosystem::Npm => json.get("version").and_then(Value::as_str),
            DocEcosystem::Pypi => json.pointer("/info/version").and_then(Value::as_str),
            DocEcosystem::Go => json.get("Version").and_then(Value::as_str),
            DocEcosystem::Mdn | DocEcosystem::Rfc => None,
        }
    }?;

    let cleaned = raw.trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// Verifies the latest published version for `target` against the appropriate registry,
/// using persistent `DocsCache` with `ETag` revalidation.
pub async fn verify_latest_version(
    fetcher: &dyn Fetcher,
    cache: &DocsCache,
    target: &str,
    ecosystem: DocEcosystem,
    pinned_version: Option<&str>,
    refresh: bool,
    cache_only: bool,
) -> Option<VersionInfo> {
    let source_url = version_registry_url(target, ecosystem)?;
    let key = DocsCache::version_key("version", target, None, &source_url);
    let fetched = fetch_cached(
        fetcher,
        cache,
        &key,
        &source_url,
        refresh,
        cache_only,
        DEFAULT_VERSION_CACHE_TTL,
    )
    .await
    .ok()?;

    let latest = parse_latest_version_json(&fetched.body, ecosystem, &source_url)?;
    let is_latest = match pinned_version.map(str::trim).filter(|v| !v.is_empty()) {
        None => true,
        Some(pin) if pin.eq_ignore_ascii_case("latest") => true,
        Some(pin) => normalize_version_tag(pin) == normalize_version_tag(&latest),
    };

    Some(VersionInfo {
        version: latest,
        verified_at: now_secs(),
        source_url,
        is_latest,
        cache_hit: fetched.cache_hit,
    })
}

fn normalize_version_tag(v: &str) -> String {
    let trimmed = v.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::{
        Result,
        traits::{FetchRequest, FetchResponse},
    };
    use bytes::Bytes;
    use std::collections::HashMap;

    struct StaticJsonFetcher(HashMap<String, &'static str>);

    #[async_trait]
    impl Fetcher for StaticJsonFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let Some(body) = self.0.get(&req.url) else {
                return Ok(FetchResponse {
                    url: req.url,
                    status: 404,
                    content_type: "text/plain".to_string(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: Bytes::from_static(b"not found"),
                    title: None,
                    text: None,
                    elapsed_ms: 1,
                });
            };
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: vec![("ETag".to_string(), "\"ver-1\"".to_string())],
                body: Bytes::from_static(body.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[test]
    fn parses_registry_latest_versions() {
        assert_eq!(
            parse_latest_version_json(
                br#"{"crate":{"max_stable_version":"1.40.0","max_version":"1.41.0-rc.1"}}"#,
                DocEcosystem::DocsRs,
                "https://crates.io/api/v1/crates/tokio",
            )
            .as_deref(),
            Some("1.40.0")
        );
        assert_eq!(
            parse_latest_version_json(
                br#"{"version":"3.23.8"}"#,
                DocEcosystem::Npm,
                "https://registry.npmjs.org/zod/latest",
            )
            .as_deref(),
            Some("3.23.8")
        );
        assert_eq!(
            parse_latest_version_json(
                br#"{"info":{"version":"2.32.3"}}"#,
                DocEcosystem::Pypi,
                "https://pypi.org/pypi/requests/json",
            )
            .as_deref(),
            Some("2.32.3")
        );
        assert_eq!(
            parse_latest_version_json(
                br#"{"Version":"v1.10.0"}"#,
                DocEcosystem::Go,
                "https://proxy.golang.org/github.com/gin-gonic/gin/@latest",
            )
            .as_deref(),
            Some("v1.10.0")
        );
        assert_eq!(
            parse_latest_version_json(
                br#"{"tag_name":"v2.5.1"}"#,
                DocEcosystem::Go,
                "https://api.github.com/repos/org/repo/releases/latest",
            )
            .as_deref(),
            Some("v2.5.1")
        );
    }

    #[tokio::test]
    async fn verifies_latest_and_caches_result() {
        let dir = tempfile::tempdir().unwrap();
        let cache = DocsCache::with_dir(dir.path());
        let mut map = HashMap::new();
        map.insert(
            "https://crates.io/api/v1/crates/serde".to_string(),
            r#"{"crate":{"max_stable_version":"1.0.215"}}"#,
        );
        let fetcher = StaticJsonFetcher(map);

        let info = verify_latest_version(
            &fetcher,
            &cache,
            "serde",
            DocEcosystem::DocsRs,
            Some("1.0.210"),
            false,
            false,
        )
        .await
        .unwrap();
        assert_eq!(info.version, "1.0.215");
        assert!(!info.is_latest);
        assert!(!info.cache_hit);

        let cached = verify_latest_version(
            &fetcher,
            &cache,
            "serde",
            DocEcosystem::DocsRs,
            Some("v1.0.215"),
            false,
            false,
        )
        .await
        .unwrap();
        assert_eq!(cached.version, "1.0.215");
        assert!(cached.is_latest);
        assert!(cached.cache_hit);
    }
}
