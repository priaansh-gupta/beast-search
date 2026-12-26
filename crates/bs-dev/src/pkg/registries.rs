//! URL builders and zero-key HTTP lookup across all 12 package ecosystems.

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde_json::Value;

use super::{PkgEcosystem, PkgInfo, registry_parsers::parse_registry_response};

/// Builds the zero-key registry metadata URL for `ecosystem` and `name`.
#[must_use]
pub fn registry_url(ecosystem: PkgEcosystem, name: &str) -> String {
    let trimmed = name.trim();
    let enc = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect::<String>();

    match ecosystem {
        PkgEcosystem::CratesIo => format!("https://crates.io/api/v1/crates/{trimmed}"),
        PkgEcosystem::Npm => format!("https://registry.npmjs.org/{trimmed}"),
        PkgEcosystem::Pypi => format!("https://pypi.org/pypi/{trimmed}/json"),
        PkgEcosystem::Go => {
            let escaped = escape_go_module(trimmed);
            format!("https://proxy.golang.org/{escaped}/@latest")
        }
        PkgEcosystem::MavenCentral => {
            let q = if let Some((g, a)) = trimmed.split_once(':') {
                format!("g:{g}+AND+a:{a}")
            } else {
                enc
            };
            format!("https://search.maven.org/solrsearch/select?q={q}&rows=1&wt=json")
        }
        PkgEcosystem::NuGet => {
            format!("https://azuresearch-usnc.nuget.org/query?q=packageid:{enc}&take=1")
        }
        PkgEcosystem::RubyGems => format!("https://rubygems.org/api/v1/gems/{trimmed}.json"),
        PkgEcosystem::Packagist => {
            format!(
                "https://repo.packagist.org/p2/{}.json",
                trimmed.to_ascii_lowercase()
            )
        }
        PkgEcosystem::Hex => format!("https://hex.pm/api/packages/{trimmed}"),
        PkgEcosystem::Pub => format!("https://pub.dev/api/packages/{trimmed}"),
        PkgEcosystem::CocoaPods => format!("https://trunk.cocoapods.org/api/v1/pods/{trimmed}"),
        PkgEcosystem::Homebrew => format!("https://formulae.brew.sh/api/formula/{trimmed}.json"),
    }
}

/// Fetches package metadata from one of the 12 zero-key registries.
pub async fn fetch_package(
    fetcher: &dyn Fetcher,
    ecosystem: PkgEcosystem,
    name: &str,
) -> Result<PkgInfo> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    let url = registry_url(ecosystem, trimmed);
    let accept = match ecosystem {
        PkgEcosystem::Npm => "application/vnd.npm.install-v1+json",
        _ => "application/json",
    };
    let req = FetchRequest {
        url,
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 16 * 1024 * 1024,
        headers: vec![
            ("Accept".to_string(), accept.to_string()),
            ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
        ],
        ..Default::default()
    };
    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }
    let json: Value = serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid package JSON: {e}")))?;

    parse_registry_response(ecosystem, trimmed, &json).ok_or_else(|| {
        BeastError::ExtractionFailed(format!(
            "package '{trimmed}' not found in {}",
            ecosystem.display_name()
        ))
    })
}

/// Applies Go module proxy case encoding (`'A'` -> `"!a"`).
fn escape_go_module(module: &str) -> String {
    let mut out = String::with_capacity(module.len());
    for ch in module.chars() {
        if ch.is_ascii_uppercase() {
            out.push('!');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_urls_for_all_twelve_ecosystems() {
        assert_eq!(
            registry_url(PkgEcosystem::CratesIo, "serde"),
            "https://crates.io/api/v1/crates/serde"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Npm, "zod"),
            "https://registry.npmjs.org/zod"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Pypi, "httpx"),
            "https://pypi.org/pypi/httpx/json"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Go, "github.com/Azure/azure-sdk"),
            "https://proxy.golang.org/github.com/!azure/azure-sdk/@latest"
        );
        assert!(
            registry_url(PkgEcosystem::MavenCentral, "org.slf4j:slf4j-api").contains("g:org.slf4j")
        );
        assert!(registry_url(PkgEcosystem::NuGet, "Newtonsoft.Json").contains("nuget.org"));
        assert_eq!(
            registry_url(PkgEcosystem::RubyGems, "rails"),
            "https://rubygems.org/api/v1/gems/rails.json"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Packagist, "Symfony/Console"),
            "https://repo.packagist.org/p2/symfony/console.json"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Hex, "phoenix"),
            "https://hex.pm/api/packages/phoenix"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Pub, "http"),
            "https://pub.dev/api/packages/http"
        );
        assert_eq!(
            registry_url(PkgEcosystem::CocoaPods, "Alamofire"),
            "https://trunk.cocoapods.org/api/v1/pods/Alamofire"
        );
        assert_eq!(
            registry_url(PkgEcosystem::Homebrew, "ripgrep"),
            "https://formulae.brew.sh/api/formula/ripgrep.json"
        );
    }
}
