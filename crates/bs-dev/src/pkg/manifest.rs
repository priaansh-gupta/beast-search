//! Batch manifest and lockfile scanner supporting:
//! `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`,
//! `requirements.txt`, `pyproject.toml`, `go.mod`, `Gemfile`, `Gemfile.lock`,
//! `composer.json`, `pom.xml`, `pubspec.yaml`, and `*.csproj`.

use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

use bs_core::{BeastError, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PkgEcosystem;

/// Maximum manifest/lockfile bytes read from disk (16 MiB).
const MAX_MANIFEST_BYTES: usize = 16 * 1024 * 1024;

static RE_CARGO_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"version\s*=\s*"([^"]+)""#).expect("cargo version regex"));
static RE_REQUIREMENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Za-z0-9._-]+)(?:\[[^\]]*\])?\s*(?:==|~=|>=|<=|!=|>|<)?\s*([A-Za-z0-9.*+-]*)")
        .expect("requirements regex")
});
static RE_PYPROJECT_DEP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""([A-Za-z0-9._-]+)(?:\[[^\]]*\])?(?:==|~=|>=|<=|>|<)?([^";,]*)""#)
        .expect("pyproject dep regex")
});
static RE_GEMFILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"gem\s+['"]([^'"]+)['"](?:\s*,\s*['"]([^'"]+)['"])?"#).expect("gemfile regex")
});
static RE_GEMFILE_LOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s{4}([A-Za-z0-9._-]+)\s+\(([^)]+)\)").expect("gemfile lock regex")
});
static RE_POM_DEP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<dependency>(.*?)</dependency>").expect("pom dep regex"));
static RE_POM_GROUP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<groupId>\s*([^<\s]+)\s*</groupId>").expect("pom group regex"));
static RE_POM_ARTIFACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<artifactId>\s*([^<\s]+)\s*</artifactId>").expect("pom artifact regex")
});
static RE_POM_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<version>\s*([^<\s]+)\s*</version>").expect("pom version regex"));
static RE_CSPROJ_PKG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<PackageReference\s+[^>]*Include="([^"]+)"(?:\s+Version="([^"]+)")?"#)
        .expect("csproj pkg regex")
});

/// A dependency parsed from a manifest or lockfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestDep {
    /// Detected package ecosystem.
    pub ecosystem: PkgEcosystem,
    /// Package name (or `group:artifact` for Maven).
    pub name: String,
    /// Optional pinned or declared version string.
    pub version: Option<String>,
}

impl ManifestDep {
    /// Creates a new [`ManifestDep`].
    #[must_use]
    pub fn new(ecosystem: PkgEcosystem, name: impl Into<String>, version: Option<&str>) -> Self {
        Self {
            ecosystem,
            name: name.into(),
            version: version.map(ToString::to_string),
        }
    }
}

/// Reads and parses dependencies from a manifest/lockfile at `path`.
pub fn scan_manifest_file(path: &Path) -> Result<Vec<ManifestDep>> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| BeastError::ExtractionFailed("invalid manifest path".to_string()))?;
    let file = std::fs::File::open(path).map_err(|e| {
        BeastError::ExtractionFailed(format!("failed to read manifest {}: {e}", path.display()))
    })?;
    let mut bytes = Vec::new();
    file.take((MAX_MANIFEST_BYTES as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| {
            BeastError::ExtractionFailed(format!("failed to read manifest {}: {e}", path.display()))
        })?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(BeastError::ExtractionFailed(format!(
            "manifest {} exceeds {MAX_MANIFEST_BYTES} byte limit",
            path.display()
        )));
    }
    let content = String::from_utf8(bytes).map_err(|e| {
        BeastError::ExtractionFailed(format!(
            "manifest {} is not valid UTF-8: {e}",
            path.display()
        ))
    })?;
    parse_manifest_by_name(file_name, &content)
}

/// Parses manifest content using the file name to select the right parser.
pub fn parse_manifest_by_name(file_name: &str, content: &str) -> Result<Vec<ManifestDep>> {
    let lower = file_name.to_ascii_lowercase();
    let deps = match lower.as_str() {
        "cargo.toml" => parse_cargo_toml(content),
        "cargo.lock" => parse_cargo_lock(content),
        "package.json" => parse_package_json(content),
        "package-lock.json" => parse_package_lock_json(content),
        "requirements.txt" => parse_requirements_txt(content),
        "pyproject.toml" => parse_pyproject_toml(content),
        "go.mod" => parse_go_mod(content),
        "gemfile" => parse_gemfile(content),
        "gemfile.lock" => parse_gemfile_lock(content),
        "composer.json" => parse_composer_json(content),
        "pom.xml" => parse_pom_xml(content),
        "pubspec.yaml" | "pubspec.yml" => parse_pubspec_yaml(content),
        _ if lower.ends_with(".csproj") => parse_csproj(content),
        _ => {
            return Err(BeastError::ExtractionFailed(format!(
                "unsupported manifest format: {file_name}"
            )));
        }
    };
    Ok(deps)
}

fn parse_cargo_toml(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    let ver_re = Some(&*RE_CARGO_VERSION);
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_deps = matches!(
                section,
                "dependencies"
                    | "dev-dependencies"
                    | "build-dependencies"
                    | "workspace.dependencies"
            ) || section.ends_with(".dependencies");
            continue;
        }
        if !in_deps {
            continue;
        }
        let Some((name, val)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let val = val.trim();
        let version = if val.starts_with('"') {
            extract_quoted(val)
        } else if val.contains("version") {
            ver_re
                .as_ref()
                .and_then(|re| re.captures(val).map(|c| c[1].to_string()))
        } else {
            None
        };
        if !name.is_empty() {
            deps.push(ManifestDep {
                ecosystem: PkgEcosystem::CratesIo,
                name: name.to_string(),
                version,
            });
        }
    }
    deps
}

fn parse_cargo_lock(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut cur_name: Option<String> = None;
    let mut cur_ver: Option<String> = None;
    for raw in content.lines() {
        let line = raw.trim();
        if line == "[[package]]" {
            if let Some(n) = cur_name.take() {
                deps.push(ManifestDep {
                    ecosystem: PkgEcosystem::CratesIo,
                    name: n,
                    version: cur_ver.take(),
                });
            }
            cur_ver = None;
        } else if let Some(rest) = line.strip_prefix("name =") {
            cur_name = extract_quoted(rest.trim());
        } else if let Some(rest) = line.strip_prefix("version =") {
            cur_ver = extract_quoted(rest.trim());
        }
    }
    if let Some(n) = cur_name {
        deps.push(ManifestDep {
            ecosystem: PkgEcosystem::CratesIo,
            name: n,
            version: cur_ver,
        });
    }
    deps
}

fn parse_package_json(content: &str) -> Vec<ManifestDep> {
    let Ok(json) = serde_json::from_str::<Value>(content) else {
        return Vec::new();
    };
    let mut deps = Vec::new();
    for key in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        if let Some(obj) = json[key].as_object() {
            for (name, val) in obj {
                deps.push(ManifestDep {
                    ecosystem: PkgEcosystem::Npm,
                    name: name.clone(),
                    version: val.as_str().map(ToString::to_string),
                });
            }
        }
    }
    deps
}

fn parse_package_lock_json(content: &str) -> Vec<ManifestDep> {
    let Ok(json) = serde_json::from_str::<Value>(content) else {
        return Vec::new();
    };
    let mut deps = Vec::new();
    if let Some(pkgs) = json["packages"].as_object() {
        for (path, info) in pkgs {
            if path.is_empty() {
                continue;
            }
            let name = path.rsplit("node_modules/").next().unwrap_or(path);
            if !name.is_empty() {
                deps.push(ManifestDep {
                    ecosystem: PkgEcosystem::Npm,
                    name: name.to_string(),
                    version: info["version"].as_str().map(ToString::to_string),
                });
            }
        }
    } else if let Some(d) = json["dependencies"].as_object() {
        for (name, info) in d {
            deps.push(ManifestDep {
                ecosystem: PkgEcosystem::Npm,
                name: name.clone(),
                version: info["version"].as_str().map(ToString::to_string),
            });
        }
    }
    deps
}

fn parse_requirements_txt(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('-') {
            continue;
        }
        if let Some(cap) = RE_REQUIREMENTS.captures(line) {
            let ver = cap.get(2).map(|m| m.as_str()).filter(|s| !s.is_empty());
            deps.push(ManifestDep::new(PkgEcosystem::Pypi, &cap[1], ver));
        }
    }
    deps
}

fn parse_pyproject_toml(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with("dependencies") && line.contains('[') {
            in_deps = true;
        }
        if in_deps {
            for cap in RE_PYPROJECT_DEP.captures_iter(line) {
                let ver = cap
                    .get(2)
                    .map(|m| m.as_str().trim())
                    .filter(|s| !s.is_empty());
                deps.push(ManifestDep::new(PkgEcosystem::Pypi, &cap[1], ver));
            }
            if line.contains(']') {
                in_deps = false;
            }
        }
    }
    deps
}

fn parse_go_mod(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut in_block = false;
    for raw in content.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("require (") || line == "require(" {
            in_block = true;
            continue;
        }
        if in_block && line == ")" {
            in_block = false;
            continue;
        }
        let target = if in_block {
            Some(line)
        } else {
            line.strip_prefix("require ").map(str::trim)
        };
        if let Some(entry) = target {
            let mut parts = entry.split_whitespace();
            if let Some(mod_path) = parts.next() {
                let ver = parts.next();
                deps.push(ManifestDep::new(PkgEcosystem::Go, mod_path, ver));
            }
        }
    }
    deps
}

fn parse_gemfile(content: &str) -> Vec<ManifestDep> {
    RE_GEMFILE
        .captures_iter(content)
        .map(|cap| {
            ManifestDep::new(
                PkgEcosystem::RubyGems,
                &cap[1],
                cap.get(2).map(|m| m.as_str()),
            )
        })
        .collect()
}

fn parse_gemfile_lock(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut in_specs = false;
    for line in content.lines() {
        if line.trim() == "specs:" {
            in_specs = true;
            continue;
        }
        if in_specs && !line.starts_with(' ') && !line.trim().is_empty() {
            in_specs = false;
        }
        if in_specs && let Some(cap) = RE_GEMFILE_LOCK.captures(line) {
            deps.push(ManifestDep::new(
                PkgEcosystem::RubyGems,
                &cap[1],
                Some(&cap[2]),
            ));
        }
    }
    deps
}

fn parse_composer_json(content: &str) -> Vec<ManifestDep> {
    let Ok(json) = serde_json::from_str::<Value>(content) else {
        return Vec::new();
    };
    let mut deps = Vec::new();
    for key in ["require", "require-dev"] {
        if let Some(obj) = json[key].as_object() {
            for (name, val) in obj {
                if name == "php" || name.starts_with("ext-") {
                    continue;
                }
                deps.push(ManifestDep {
                    ecosystem: PkgEcosystem::Packagist,
                    name: name.clone(),
                    version: val.as_str().map(ToString::to_string),
                });
            }
        }
    }
    deps
}

fn parse_pom_xml(content: &str) -> Vec<ManifestDep> {
    RE_POM_DEP
        .captures_iter(content)
        .filter_map(|cap| {
            let block = &cap[1];
            let g = RE_POM_GROUP.captures(block)?[1].to_string();
            let a = RE_POM_ARTIFACT.captures(block)?[1].to_string();
            let v = RE_POM_VERSION.captures(block).map(|c| c[1].to_string());
            Some(ManifestDep {
                ecosystem: PkgEcosystem::MavenCentral,
                name: format!("{g}:{a}"),
                version: v,
            })
        })
        .collect()
}

fn parse_pubspec_yaml(content: &str) -> Vec<ManifestDep> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for raw in content.lines() {
        let line = raw.split('#').next().unwrap_or("");
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            let key = line.trim().trim_end_matches(':');
            in_deps = matches!(key, "dependencies" | "dev_dependencies");
            continue;
        }
        if in_deps && line.starts_with("  ") && !line.starts_with("    ") {
            let Some((name, ver)) = line.trim().split_once(':') else {
                continue;
            };
            let ver = ver.trim().trim_matches(['"', '\'']);
            if !name.is_empty() && name != "flutter" && name != "sdk" {
                let v = if ver.is_empty() { None } else { Some(ver) };
                deps.push(ManifestDep::new(PkgEcosystem::Pub, name.trim(), v));
            }
        }
    }
    deps
}

fn parse_csproj(content: &str) -> Vec<ManifestDep> {
    RE_CSPROJ_PKG
        .captures_iter(content)
        .map(|cap| ManifestDep::new(PkgEcosystem::NuGet, &cap[1], cap.get(2).map(|m| m.as_str())))
        .collect()
}

fn extract_quoted(s: &str) -> Option<String> {
    let stripped = s.strip_prefix('"')?;
    let end = stripped.find('"')?;
    Some(stripped[..end].to_string())
}
