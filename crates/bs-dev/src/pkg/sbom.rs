//! Compact CycloneDX 1.5 and SPDX 2.3 JSON SBOM emitter helpers.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{ManifestDep, PkgEcosystem, PkgInfo};

/// Normalized component entry used to emit CycloneDX or SPDX SBOMs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SbomComponent {
    /// Package ecosystem.
    pub ecosystem: PkgEcosystem,
    /// Package name.
    pub name: String,
    /// Package version when known.
    pub version: Option<String>,
    /// SPDX license expression when known.
    pub license: Option<String>,
    /// Optional explicit Package URL (derived automatically when omitted).
    pub purl: Option<String>,
}

impl From<&ManifestDep> for SbomComponent {
    fn from(dep: &ManifestDep) -> Self {
        Self {
            ecosystem: dep.ecosystem,
            name: dep.name.clone(),
            version: dep.version.clone(),
            license: None,
            purl: None,
        }
    }
}

impl From<&PkgInfo> for SbomComponent {
    fn from(info: &PkgInfo) -> Self {
        Self {
            ecosystem: info.ecosystem,
            name: info.name.clone(),
            version: info.version.clone(),
            license: info.license.clone(),
            purl: None,
        }
    }
}

/// Builds a Package URL (`purl`) string for an ecosystem/name/version tuple.
#[must_use]
pub fn package_purl(ecosystem: PkgEcosystem, name: &str, version: Option<&str>) -> String {
    let purl_type = match ecosystem {
        PkgEcosystem::CratesIo => "cargo",
        PkgEcosystem::Npm => "npm",
        PkgEcosystem::Pypi => "pypi",
        PkgEcosystem::Go => "golang",
        PkgEcosystem::MavenCentral => "maven",
        PkgEcosystem::NuGet => "nuget",
        PkgEcosystem::RubyGems => "gem",
        PkgEcosystem::Packagist => "composer",
        PkgEcosystem::Hex => "hex",
        PkgEcosystem::Pub => "pub",
        PkgEcosystem::CocoaPods => "cocoapods",
        PkgEcosystem::Homebrew => "brew",
    };

    let mut clean_name = name.trim().to_string();
    if ecosystem == PkgEcosystem::MavenCentral
        && let Some((group, artifact)) = clean_name.split_once(':')
    {
        clean_name = format!("{group}/{artifact}");
    }

    let ver_suffix = version
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "*")
        .map(|v| format!("@{v}"))
        .unwrap_or_default();

    format!("pkg:{purl_type}/{clean_name}{ver_suffix}")
}

/// Emits a compact CycloneDX 1.5 JSON [`Value`].
#[must_use]
pub fn emit_cyclonedx_1_5(project_name: &str, components: &[SbomComponent]) -> Value {
    let items: Vec<Value> = components
        .iter()
        .map(|c| {
            let purl = c
                .purl
                .clone()
                .unwrap_or_else(|| package_purl(c.ecosystem, &c.name, c.version.as_deref()));
            let mut obj = json!({
                "type": "library",
                "bom-ref": purl,
                "name": c.name,
                "purl": purl,
            });
            if let Some(ref v) = c.version
                && !v.trim().is_empty()
            {
                obj["version"] = Value::String(v.clone());
            }
            if let Some(ref lic) = c.license
                && !lic.trim().is_empty()
            {
                obj["licenses"] = json!([
                    { "expression": lic.trim() }
                ]);
            }
            obj
        })
        .collect();

    json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "component": {
                "type": "application",
                "name": project_name,
            }
        },
        "components": items,
    })
}

/// Emits a CycloneDX 1.5 JSON string.
#[must_use]
pub fn emit_cyclonedx_1_5_json(project_name: &str, components: &[SbomComponent]) -> String {
    serde_json::to_string_pretty(&emit_cyclonedx_1_5(project_name, components))
        .unwrap_or_else(|_| "{}".to_string())
}

/// Emits a compact SPDX 2.3 JSON [`Value`].
#[must_use]
pub fn emit_spdx_2_3(document_name: &str, namespace: &str, components: &[SbomComponent]) -> Value {
    let mut packages = Vec::with_capacity(components.len());
    let mut relationships = Vec::with_capacity(components.len());

    for (idx, c) in components.iter().enumerate() {
        let spdx_id = format!("SPDXRef-Package-{}-{}", idx + 1, sanitize_spdx_id(&c.name));
        let purl = c
            .purl
            .clone()
            .unwrap_or_else(|| package_purl(c.ecosystem, &c.name, c.version.as_deref()));
        let license = c
            .license
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .unwrap_or("NOASSERTION");

        let mut pkg = json!({
            "SPDXID": spdx_id,
            "name": c.name,
            "downloadLocation": "NOASSERTION",
            "filesAnalyzed": false,
            "licenseConcluded": license,
            "licenseDeclared": license,
            "externalRefs": [
                {
                    "referenceCategory": "PACKAGE-MANAGER",
                    "referenceType": "purl",
                    "referenceLocator": purl,
                }
            ]
        });
        if let Some(ref v) = c.version
            && !v.trim().is_empty()
        {
            pkg["versionInfo"] = Value::String(v.clone());
        }
        packages.push(pkg);

        relationships.push(json!({
            "spdxElementId": "SPDXRef-DOCUMENT",
            "relationshipType": "DESCRIBES",
            "relatedSpdxElement": spdx_id,
        }));
    }

    json!({
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": document_name,
        "documentNamespace": namespace,
        "creationInfo": {
            "creators": ["Tool: beast-search"]
        },
        "packages": packages,
        "relationships": relationships,
    })
}

/// Emits an SPDX 2.3 JSON string.
#[must_use]
pub fn emit_spdx_2_3_json(
    document_name: &str,
    namespace: &str,
    components: &[SbomComponent],
) -> String {
    serde_json::to_string_pretty(&emit_spdx_2_3(document_name, namespace, components))
        .unwrap_or_else(|_| "{}".to_string())
}

fn sanitize_spdx_id(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_cyclonedx_1_5_and_spdx_2_3_json() {
        let deps = vec![
            SbomComponent {
                ecosystem: PkgEcosystem::CratesIo,
                name: "serde".to_string(),
                version: Some("1.0.210".to_string()),
                license: Some("MIT OR Apache-2.0".to_string()),
                purl: None,
            },
            SbomComponent {
                ecosystem: PkgEcosystem::MavenCentral,
                name: "org.slf4j:slf4j-api".to_string(),
                version: Some("2.0.16".to_string()),
                license: None,
                purl: None,
            },
        ];

        let cdx = emit_cyclonedx_1_5("demo-app", &deps);
        assert_eq!(cdx["bomFormat"], "CycloneDX");
        assert_eq!(cdx["specVersion"], "1.5");
        assert_eq!(cdx["components"].as_array().unwrap().len(), 2);
        assert_eq!(cdx["components"][0]["purl"], "pkg:cargo/serde@1.0.210");
        assert_eq!(
            cdx["components"][1]["purl"],
            "pkg:maven/org.slf4j/slf4j-api@2.0.16"
        );
        assert!(emit_cyclonedx_1_5_json("demo-app", &deps).contains("\"specVersion\": \"1.5\""));

        let spdx = emit_spdx_2_3("demo-app", "https://example.com/spdx/demo-app", &deps);
        assert_eq!(spdx["spdxVersion"], "SPDX-2.3");
        assert_eq!(spdx["dataLicense"], "CC0-1.0");
        assert_eq!(spdx["packages"].as_array().unwrap().len(), 2);
        assert_eq!(spdx["relationships"].as_array().unwrap().len(), 2);
        assert_eq!(spdx["packages"][1]["licenseConcluded"], "NOASSERTION");
        assert!(
            emit_spdx_2_3_json("demo-app", "https://example.com/spdx/demo-app", &deps)
                .contains("\"SPDX-2.3\"")
        );
    }
}
