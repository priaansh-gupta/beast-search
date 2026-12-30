//! Package registry metadata lookup (`bs pkg`) across 12 zero-key ecosystems,
//! batch manifest/lockfile scanning (`--manifest`), and OSV advisory checking (`--advisories`).

pub mod actions_lint;
pub mod manifest;
pub mod osv;
pub mod policy;
pub mod registries;
pub mod registry_parsers;
pub mod sbom;
pub mod upgrade;

use std::path::Path;

use bs_core::{Result, traits::Fetcher};
use serde::{Deserialize, Serialize};

pub use crate::docs::references::{
    ReferenceSource, curated_doc_and_pkg_references, lookup_doc_pkg_reference,
};
pub use actions_lint::{LintSeverity, WorkflowFinding, lint_github_workflow};
pub use manifest::{ManifestDep, parse_manifest_by_name, scan_manifest_file};
pub use osv::{OSV_QUERYBATCH_URL, PkgAdvisory, check_advisories};
pub use policy::{
    LicenseCategory, LicenseDecision, LicenseEvaluation, LicensePolicy, TyposquatMatch,
    check_typosquat, damerau_levenshtein, evaluate_license,
};
pub use registries::{fetch_package, registry_url};
pub use sbom::{
    SbomComponent, emit_cyclonedx_1_5, emit_cyclonedx_1_5_json, emit_spdx_2_3, emit_spdx_2_3_json,
    package_purl,
};
pub use upgrade::{
    LatestVersionCheck, UpdateKind, UpgradePlan, build_upgrade_plan, check_latest_packages,
    check_manifest_updates, classify_semver_update, infer_changelog_url,
};

/// All 12 supported zero-key package ecosystems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PkgEcosystem {
    /// Rust (`crates.io`).
    CratesIo,
    /// JavaScript / Node.js (`npm`).
    Npm,
    /// Python (`PyPI`).
    Pypi,
    /// Go modules (`proxy.golang.org` / `pkg.go.dev`).
    Go,
    /// Java / JVM (`Maven Central`).
    MavenCentral,
    /// .NET (`NuGet`).
    NuGet,
    /// Ruby (`RubyGems`).
    RubyGems,
    /// PHP (`Packagist`).
    Packagist,
    /// Elixir / Erlang (`Hex`).
    Hex,
    /// Dart / Flutter (`pub.dev`).
    Pub,
    /// Swift / Objective-C (`CocoaPods`).
    CocoaPods,
    /// macOS / Linux (`Homebrew`).
    Homebrew,
}

impl PkgEcosystem {
    /// All twelve supported ecosystems.
    pub const ALL: [Self; 12] = [
        Self::CratesIo,
        Self::Npm,
        Self::Pypi,
        Self::Go,
        Self::MavenCentral,
        Self::NuGet,
        Self::RubyGems,
        Self::Packagist,
        Self::Hex,
        Self::Pub,
        Self::CocoaPods,
        Self::Homebrew,
    ];

    /// Human-readable ecosystem label.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::CratesIo => "crates.io",
            Self::Npm => "npm",
            Self::Pypi => "PyPI",
            Self::Go => "Go",
            Self::MavenCentral => "Maven Central",
            Self::NuGet => "NuGet",
            Self::RubyGems => "RubyGems",
            Self::Packagist => "Packagist",
            Self::Hex => "Hex",
            Self::Pub => "Pub",
            Self::CocoaPods => "CocoaPods",
            Self::Homebrew => "Homebrew",
        }
    }
}

/// Normalized package metadata across registries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PkgInfo {
    /// Originating ecosystem.
    pub ecosystem: PkgEcosystem,
    /// Canonical package name.
    pub name: String,
    /// Latest stable version when available.
    pub version: Option<String>,
    /// License identifier when available.
    pub license: Option<String>,
    /// Total download count when provided.
    pub downloads: Option<u64>,
    /// Short description or summary.
    pub description: String,
    /// Source repository URL when available.
    pub repo_url: Option<String>,
    /// Homepage or registry URL.
    pub homepage: Option<String>,
    /// Known security advisories/CVEs when `--advisories` is enabled.
    pub advisories: Vec<PkgAdvisory>,
}

/// Result of scanning a manifest/lockfile (`--manifest <path>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestScanResult {
    /// Scanned manifest file path.
    pub path: String,
    /// Parsed dependencies.
    pub dependencies: Vec<ManifestDep>,
    /// Per-dependency advisories aligned with `dependencies` when checked.
    pub advisories: Vec<Vec<PkgAdvisory>>,
}

/// Looks up a single package and optionally attaches OSV advisories (`include_advisories`).
pub async fn lookup_package(
    fetcher: &dyn Fetcher,
    ecosystem: PkgEcosystem,
    name: &str,
    include_advisories: bool,
) -> Result<PkgInfo> {
    let mut info = fetch_package(fetcher, ecosystem, name).await?;
    if include_advisories {
        let dep = ManifestDep::new(ecosystem, &info.name, info.version.as_deref());
        if let Ok(mut advs) = check_advisories(fetcher, &[dep]).await
            && let Some(first) = advs.pop()
        {
            info.advisories = first;
        }
    }
    Ok(info)
}

/// Scans a manifest/lockfile on disk and optionally queries OSV batch advisories.
pub async fn scan_manifest(
    fetcher: &dyn Fetcher,
    path: &Path,
    include_advisories: bool,
) -> Result<ManifestScanResult> {
    let dependencies = scan_manifest_file(path)?;
    let advisories = if include_advisories && !dependencies.is_empty() {
        check_advisories(fetcher, &dependencies).await?
    } else {
        Vec::new()
    };
    Ok(ManifestScanResult {
        path: path.display().to_string(),
        dependencies,
        advisories,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_supported_manifest_formats() {
        let cargo_toml =
            "[dependencies]\nserde = \"1.0\"\ntokio = { version = \"1\", features = [\"full\"] }\n";
        let d = parse_manifest_by_name("Cargo.toml", cargo_toml).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].name, "tokio");
        assert_eq!(d[1].version.as_deref(), Some("1"));

        let cargo_lock = "[[package]]\nname = \"serde\"\nversion = \"1.0.200\"\n";
        assert_eq!(
            parse_manifest_by_name("Cargo.lock", cargo_lock)
                .unwrap()
                .len(),
            1
        );

        let pkg_json = r#"{"dependencies":{"zod":"^3.23.8"}}"#;
        assert_eq!(
            parse_manifest_by_name("package.json", pkg_json)
                .unwrap()
                .len(),
            1
        );

        let pkg_lock =
            r#"{"packages":{"":{"name":"app"},"node_modules/zod":{"version":"3.23.8"}}}"#;
        let d = parse_manifest_by_name("package-lock.json", pkg_lock).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name, "zod");

        let reqs = "# comment\nrequests==2.32.3\nhttpx>=0.27\n";
        assert_eq!(
            parse_manifest_by_name("requirements.txt", reqs)
                .unwrap()
                .len(),
            2
        );

        let pyproj = "[project]\ndependencies = [\n  \"fastapi>=0.115.0\",\n]\n";
        assert_eq!(
            parse_manifest_by_name("pyproject.toml", pyproj)
                .unwrap()
                .len(),
            1
        );

        let gomod = "module example.com/app\n\nrequire (\n  github.com/gin-gonic/gin v1.10.0\n)\n";
        assert_eq!(parse_manifest_by_name("go.mod", gomod).unwrap().len(), 1);

        let gemfile = "gem 'rails', '~> 7.2'\n";
        assert_eq!(parse_manifest_by_name("Gemfile", gemfile).unwrap().len(), 1);

        let gemlock = "GEM\n  specs:\n    rails (7.2.1)\n";
        assert_eq!(
            parse_manifest_by_name("Gemfile.lock", gemlock)
                .unwrap()
                .len(),
            1
        );

        let composer = r#"{"require":{"php":">=8.2","symfony/console":"^7.0"}}"#;
        assert_eq!(
            parse_manifest_by_name("composer.json", composer)
                .unwrap()
                .len(),
            1
        );

        let pom = "<dependencies><dependency><groupId>org.slf4j</groupId><artifactId>slf4j-api</artifactId><version>2.0.16</version></dependency></dependencies>";
        let d = parse_manifest_by_name("pom.xml", pom).unwrap();
        assert_eq!(d[0].name, "org.slf4j:slf4j-api");

        let pubspec = "dependencies:\n  http: ^1.2.2\n  flutter:\n    sdk: flutter\n";
        assert_eq!(
            parse_manifest_by_name("pubspec.yaml", pubspec)
                .unwrap()
                .len(),
            1
        );

        let csproj = r#"<ItemGroup><PackageReference Include="Newtonsoft.Json" Version="13.0.3" /></ItemGroup>"#;
        assert_eq!(
            parse_manifest_by_name("App.csproj", csproj).unwrap().len(),
            1
        );
    }

    #[test]
    fn scans_manifest_from_tempfile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(&path, "[dependencies]\nserde = \"1.0\"\n").unwrap();
        let deps = scan_manifest_file(&path).unwrap();
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].ecosystem, PkgEcosystem::CratesIo);
    }
}
