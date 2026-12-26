//! Zero-key OSV vulnerability/advisory batch checking via
//! `POST https://api.osv.dev/v1/querybatch`.

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ManifestDep, PkgEcosystem};

/// OSV batch query endpoint.
pub const OSV_QUERYBATCH_URL: &str = "https://api.osv.dev/v1/querybatch";

/// Security advisory or CVE returned by OSV.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkgAdvisory {
    /// Advisory identifier (e.g. `GHSA-...`, `RUSTSEC-...`, `CVE-...`).
    pub id: String,
    /// Short summary if provided.
    pub summary: String,
    /// Optional severity label (`CRITICAL`, `HIGH`, `MODERATE`, `LOW`).
    pub severity: Option<String>,
    /// Alias identifiers (e.g. CVE numbers).
    pub aliases: Vec<String>,
    /// Canonical advisory URL.
    pub url: String,
}

/// Checks a slice of dependencies against `POST https://api.osv.dev/v1/querybatch`.
/// Returns a `Vec` aligned with `deps` containing advisories for each dependency.
pub async fn check_advisories(
    fetcher: &dyn Fetcher,
    deps: &[ManifestDep],
) -> Result<Vec<Vec<PkgAdvisory>>> {
    let mut results = vec![Vec::new(); deps.len()];
    let eligible: Vec<(usize, &ManifestDep, &'static str)> = deps
        .iter()
        .enumerate()
        .filter_map(|(idx, dep)| {
            let eco = dep.ecosystem.osv_name()?;
            Some((idx, dep, eco))
        })
        .collect();

    for chunk in eligible.chunks(100) {
        let queries: Vec<Value> = chunk
            .iter()
            .map(|(_, dep, eco)| {
                let pkg = serde_json::json!({
                    "name": dep.name,
                    "ecosystem": eco,
                });
                if let Some(ref v) = dep.version {
                    let clean = v
                        .trim_start_matches(['^', '~', '=', '>', '<', 'v', ' '])
                        .trim();
                    if !clean.is_empty() && clean != "*" {
                        return serde_json::json!({
                            "package": pkg,
                            "version": clean,
                        });
                    }
                }
                serde_json::json!({ "package": pkg })
            })
            .collect();

        let body = serde_json::to_vec(&serde_json::json!({ "queries": queries })).map_err(|e| {
            BeastError::ExtractionFailed(format!("failed to serialize OSV query: {e}"))
        })?;

        let req = FetchRequest {
            url: OSV_QUERYBATCH_URL.to_string(),
            method: HttpMethod::Post,
            body: Some(body),
            content_type: Some("application/json".to_string()),
            allow_fallbacks: false,
            solve_challenges: false,
            max_bytes: 4 * 1024 * 1024,
            headers: vec![
                ("Accept".to_string(), "application/json".to_string()),
                ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
            ],
            ..Default::default()
        };

        let resp = fetcher.fetch(req).await?;
        if resp.status >= 400 {
            return Err(BeastError::HttpStatus(resp.status));
        }

        let json: Value = serde_json::from_slice(&resp.body)
            .map_err(|e| BeastError::ExtractionFailed(format!("invalid OSV response JSON: {e}")))?;

        if let Some(batch) = json["results"].as_array() {
            for (slot, res) in chunk.iter().zip(batch.iter()) {
                let advisories = parse_osv_vulns(res);
                results[slot.0] = advisories;
            }
        }
    }

    Ok(results)
}

fn parse_osv_vulns(result_entry: &Value) -> Vec<PkgAdvisory> {
    result_entry["vulns"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| {
                    let id = v["id"].as_str()?.to_string();
                    let aliases = v["aliases"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    let severity = v["database_specific"]["severity"]
                        .as_str()
                        .map(ToString::to_string);
                    let url = format!("https://osv.dev/vulnerability/{id}");
                    Some(PkgAdvisory {
                        id,
                        summary: v["summary"].as_str().unwrap_or("").to_string(),
                        severity,
                        aliases,
                        url,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl PkgEcosystem {
    /// Returns the OSV ecosystem identifier string, or `None` if unsupported by OSV.
    #[must_use]
    pub const fn osv_name(self) -> Option<&'static str> {
        match self {
            Self::CratesIo => Some("crates.io"),
            Self::Npm => Some("npm"),
            Self::Pypi => Some("PyPI"),
            Self::Go => Some("Go"),
            Self::MavenCentral => Some("Maven"),
            Self::NuGet => Some("NuGet"),
            Self::RubyGems => Some("RubyGems"),
            Self::Packagist => Some("Packagist"),
            Self::Hex => Some("Hex"),
            Self::Pub => Some("Pub"),
            Self::CocoaPods => Some("CocoaPods"),
            Self::Homebrew => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;

    struct OsvMockFetcher;

    #[async_trait]
    impl Fetcher for OsvMockFetcher {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            assert_eq!(req.method, HttpMethod::Post);
            assert_eq!(req.url, OSV_QUERYBATCH_URL);
            let body = req.body.unwrap();
            let parsed: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(parsed["queries"].as_array().unwrap().len(), 2);
            let resp = r#"{"results":[{"vulns":[{"id":"RUSTSEC-2024-0001","summary":"Demo vuln","aliases":["CVE-2024-1234"],"database_specific":{"severity":"HIGH"}}]},{}]}"#;
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(resp.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn querybatch_parses_advisories() {
        let deps = vec![
            ManifestDep::new(PkgEcosystem::CratesIo, "demo", Some("0.1.0")),
            ManifestDep::new(PkgEcosystem::Npm, "zod", Some("^3.23.0")),
        ];
        let res = check_advisories(&OsvMockFetcher, &deps).await.unwrap();
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].len(), 1);
        assert_eq!(res[0][0].id, "RUSTSEC-2024-0001");
        assert_eq!(res[0][0].aliases, vec!["CVE-2024-1234"]);
        assert!(res[1].is_empty());
    }
}
