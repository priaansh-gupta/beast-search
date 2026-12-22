//! Anti-hallucination latest-version checks, manifest drift auditing, and
//! upgrade plan generation (`bs pkg --latest`, `--check-manifest`, `--upgrade-plan`).

use std::path::Path;

use bs_core::{Result, traits::Fetcher};
use serde::{Deserialize, Serialize};

use super::{
    ManifestDep, PkgAdvisory, PkgEcosystem, check_advisories, fetch_package, scan_manifest_file,
};

/// Semantic magnitude of an available package update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateKind {
    Current,
    Patch,
    Minor,
    Major,
    Unknown,
}

/// Live registry version check for a single dependency or package name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestVersionCheck {
    pub ecosystem: PkgEcosystem,
    pub name: String,
    pub declared_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_kind: UpdateKind,
    pub up_to_date: bool,
    pub changelog_url: Option<String>,
    pub advisories: Vec<PkgAdvisory>,
    pub error: Option<String>,
}

/// Full manifest upgrade plan report (`--check-manifest` / `--upgrade-plan`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpgradePlan {
    pub manifest_path: String,
    pub total_deps: usize,
    pub outdated_count: usize,
    pub major_count: usize,
    pub vulnerable_count: usize,
    pub checks: Vec<LatestVersionCheck>,
    pub markdown_summary: String,
}

/// Looks up the latest live versions across a registry for `names` (`bs pkg --latest <pkg...>`).
pub async fn check_latest_packages(
    fetcher: &dyn Fetcher,
    ecosystem: PkgEcosystem,
    names: &[String],
) -> Vec<LatestVersionCheck> {
    let mut results = Vec::with_capacity(names.len());
    for raw in names {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        match fetch_package(fetcher, ecosystem, name).await {
            Ok(info) => {
                let changelog_url = infer_changelog_url(
                    info.repo_url.as_deref(),
                    ecosystem,
                    &info.name,
                    info.version.as_deref(),
                );
                results.push(LatestVersionCheck {
                    ecosystem,
                    name: info.name,
                    declared_version: None,
                    latest_version: info.version,
                    update_kind: UpdateKind::Unknown,
                    up_to_date: false,
                    changelog_url,
                    advisories: info.advisories,
                    error: None,
                });
            }
            Err(err) => results.push(LatestVersionCheck {
                ecosystem,
                name: name.to_string(),
                declared_version: None,
                latest_version: None,
                update_kind: UpdateKind::Unknown,
                up_to_date: false,
                changelog_url: None,
                advisories: Vec::new(),
                error: Some(err.to_string()),
            }),
        }
    }
    results
}

/// Checks every dependency in a manifest file against live registries and optionally OSV advisories.
pub async fn check_manifest_updates(
    fetcher: &dyn Fetcher,
    path: &Path,
    include_advisories: bool,
) -> Result<UpgradePlan> {
    let deps = scan_manifest_file(path)?;
    build_upgrade_plan(
        fetcher,
        &path.display().to_string(),
        &deps,
        include_advisories,
    )
    .await
}

/// Builds an [`UpgradePlan`] from parsed [`ManifestDep`] items.
pub async fn build_upgrade_plan(
    fetcher: &dyn Fetcher,
    manifest_label: &str,
    deps: &[ManifestDep],
    include_advisories: bool,
) -> Result<UpgradePlan> {
    let advisories_by_dep = if include_advisories && !deps.is_empty() {
        check_advisories(fetcher, deps)
            .await
            .unwrap_or_else(|_| vec![Vec::new(); deps.len()])
    } else {
        vec![Vec::new(); deps.len()]
    };

    let mut checks = Vec::with_capacity(deps.len());
    let mut outdated_count = 0usize;
    let mut major_count = 0usize;
    let mut vulnerable_count = 0usize;

    for (idx, dep) in deps.iter().enumerate() {
        let advs = advisories_by_dep.get(idx).cloned().unwrap_or_default();
        if !advs.is_empty() {
            vulnerable_count += 1;
        }
        match fetch_package(fetcher, dep.ecosystem, &dep.name).await {
            Ok(info) => {
                let kind = classify_semver_update(dep.version.as_deref(), info.version.as_deref());
                let up_to_date = matches!(kind, UpdateKind::Current);
                if matches!(
                    kind,
                    UpdateKind::Patch | UpdateKind::Minor | UpdateKind::Major
                ) {
                    outdated_count += 1;
                }
                if matches!(kind, UpdateKind::Major) {
                    major_count += 1;
                }
                let changelog_url = infer_changelog_url(
                    info.repo_url.as_deref(),
                    dep.ecosystem,
                    &dep.name,
                    info.version.as_deref(),
                );
                checks.push(LatestVersionCheck {
                    ecosystem: dep.ecosystem,
                    name: dep.name.clone(),
                    declared_version: dep.version.clone(),
                    latest_version: info.version,
                    update_kind: kind,
                    up_to_date,
                    changelog_url,
                    advisories: advs,
                    error: None,
                });
            }
            Err(err) => checks.push(LatestVersionCheck {
                ecosystem: dep.ecosystem,
                name: dep.name.clone(),
                declared_version: dep.version.clone(),
                latest_version: None,
                update_kind: UpdateKind::Unknown,
                up_to_date: false,
                changelog_url: None,
                advisories: advs,
                error: Some(err.to_string()),
            }),
        }
    }

    let markdown_summary = render_upgrade_plan_markdown(
        manifest_label,
        deps.len(),
        outdated_count,
        major_count,
        vulnerable_count,
        &checks,
    );

    Ok(UpgradePlan {
        manifest_path: manifest_label.to_string(),
        total_deps: deps.len(),
        outdated_count,
        major_count,
        vulnerable_count,
        checks,
        markdown_summary,
    })
}

/// Classifies the semver delta between a declared constraint and a live latest version.
#[must_use]
pub fn classify_semver_update(declared: Option<&str>, latest: Option<&str>) -> UpdateKind {
    let (Some(dec_raw), Some(lat_raw)) = (declared, latest) else {
        return UpdateKind::Unknown;
    };
    let (Some(d), Some(l)) = (parse_semver_triple(dec_raw), parse_semver_triple(lat_raw)) else {
        return UpdateKind::Unknown;
    };
    if l.0 > d.0 {
        UpdateKind::Major
    } else if l.0 == d.0 && l.1 > d.1 {
        UpdateKind::Minor
    } else if l.0 == d.0 && l.1 == d.1 && l.2 > d.2 {
        UpdateKind::Patch
    } else {
        UpdateKind::Current
    }
}

fn parse_semver_triple(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw
        .trim()
        .trim_start_matches(['^', '~', '=', '>', '<', 'v', ' '])
        .split(['-', '+', ' ', ','])
        .next()?;
    let mut parts = cleaned.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    Some((major, minor, patch))
}

/// Infers a changelog or release notes URL for a package.
#[must_use]
pub fn infer_changelog_url(
    repo_url: Option<&str>,
    ecosystem: PkgEcosystem,
    name: &str,
    latest: Option<&str>,
) -> Option<String> {
    if let Some(repo) = repo_url {
        let trimmed = repo.trim().trim_end_matches('/').trim_end_matches(".git");
        if trimmed.contains("github.com/") {
            if let Some(ver) = latest.filter(|v| !v.trim().is_empty()) {
                return Some(format!("{trimmed}/releases/tag/{ver}"));
            }
            return Some(format!("{trimmed}/releases"));
        }
    }
    match ecosystem {
        PkgEcosystem::CratesIo => Some(format!("https://crates.io/crates/{name}/versions")),
        PkgEcosystem::Npm => Some(format!(
            "https://www.npmjs.com/package/{name}?activeTab=versions"
        )),
        PkgEcosystem::Pypi => Some(format!("https://pypi.org/project/{name}/#history")),
        _ => None,
    }
}

fn render_upgrade_plan_markdown(
    manifest_path: &str,
    total: usize,
    outdated: usize,
    major: usize,
    vulnerable: usize,
    checks: &[LatestVersionCheck],
) -> String {
    let mut out = format!(
        "# Upgrade Plan: `{manifest_path}`\n\n- Total dependencies: {total}\n- Outdated: {outdated} (Major: {major})\n- Vulnerable (OSV): {vulnerable}\n\n| Package | Ecosystem | Declared | Latest | Delta | Advisories | Notes |\n|---|---|---|---|---|---|---|\n"
    );
    for c in checks {
        let dec = c.declared_version.as_deref().unwrap_or("-");
        let lat = c.latest_version.as_deref().unwrap_or("?");
        let adv = if c.advisories.is_empty() {
            "0".to_string()
        } else {
            format!("**{}**", c.advisories.len())
        };
        let note = if let Some(ref e) = c.error {
            format!("error: {e}")
        } else if let Some(ref url) = c.changelog_url {
            format!("[changelog]({url})")
        } else {
            String::new()
        };
        out.push_str(&format!(
            "| `{}` | {} | `{dec}` | `{lat}` | {:?} | {adv} | {note} |\n",
            c.name,
            c.ecosystem.display_name(),
            c.update_kind
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_semver_deltas_and_changelogs() {
        assert_eq!(
            classify_semver_update(Some("^1.2.3"), Some("1.2.9")),
            UpdateKind::Patch
        );
        assert_eq!(
            classify_semver_update(Some("1.2.3"), Some("1.5.0")),
            UpdateKind::Minor
        );
        assert_eq!(
            classify_semver_update(Some("1.2.3"), Some("2.0.0")),
            UpdateKind::Major
        );
        assert_eq!(
            classify_semver_update(Some("1.2.3"), Some("1.2.3")),
            UpdateKind::Current
        );

        let url = infer_changelog_url(
            Some("https://github.com/serde-rs/serde.git"),
            PkgEcosystem::CratesIo,
            "serde",
            Some("v1.0.210"),
        )
        .unwrap();
        assert_eq!(
            url,
            "https://github.com/serde-rs/serde/releases/tag/v1.0.210"
        );
    }
}
