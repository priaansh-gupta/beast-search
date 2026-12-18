//! Pure JSON parsers for all 12 zero-key package registry APIs.

use serde_json::Value;

use super::{PkgEcosystem, PkgInfo};

/// Dispatches JSON parsing for any of the 12 supported [`PkgEcosystem`]s.
#[must_use]
pub fn parse_registry_response(
    ecosystem: PkgEcosystem,
    name: &str,
    json: &Value,
) -> Option<PkgInfo> {
    match ecosystem {
        PkgEcosystem::CratesIo => parse_crates(json),
        PkgEcosystem::Npm => parse_npm(json),
        PkgEcosystem::Pypi => parse_pypi(json),
        PkgEcosystem::Go => parse_go(name, json),
        PkgEcosystem::MavenCentral => parse_maven(json),
        PkgEcosystem::NuGet => parse_nuget(json),
        PkgEcosystem::RubyGems => parse_rubygems(json),
        PkgEcosystem::Packagist => parse_packagist(name, json),
        PkgEcosystem::Hex => parse_hex(json),
        PkgEcosystem::Pub => parse_pub(json),
        PkgEcosystem::CocoaPods => parse_cocoapods(json),
        PkgEcosystem::Homebrew => parse_homebrew(json),
    }
}

fn parse_crates(json: &Value) -> Option<PkgInfo> {
    let c = &json["crate"];
    let name = c["name"].as_str()?;
    let ver = c["max_stable_version"]
        .as_str()
        .or_else(|| c["max_version"].as_str())
        .or_else(|| c["newest_version"].as_str())
        .map(ToString::to_string);
    let license = json["versions"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|v| v["license"].as_str())
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::CratesIo,
        name: name.to_string(),
        version: ver,
        license,
        downloads: c["downloads"].as_u64(),
        description: c["description"].as_str().unwrap_or("").to_string(),
        repo_url: c["repository"].as_str().map(ToString::to_string),
        homepage: c["homepage"]
            .as_str()
            .or_else(|| c["documentation"].as_str())
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://crates.io/crates/{name}"))),
        advisories: Vec::new(),
    })
}

fn parse_npm(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let version = json["dist-tags"]["latest"]
        .as_str()
        .map(ToString::to_string);
    let license = json["license"].as_str().map(ToString::to_string);
    let repo_url = json["repository"]["url"]
        .as_str()
        .or_else(|| json["repository"].as_str())
        .map(clean_repo_url);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Npm,
        name: name.to_string(),
        version,
        license,
        downloads: None,
        description: json["description"].as_str().unwrap_or("").to_string(),
        repo_url,
        homepage: json["homepage"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://www.npmjs.com/package/{name}"))),
        advisories: Vec::new(),
    })
}

fn parse_pypi(json: &Value) -> Option<PkgInfo> {
    let info = &json["info"];
    let name = info["name"].as_str()?;
    let license = info["license_expression"]
        .as_str()
        .or_else(|| info["license"].as_str())
        .filter(|s| !s.trim().is_empty() && s.len() < 120)
        .map(ToString::to_string);
    let repo_url = info["project_urls"]["Source"]
        .as_str()
        .or_else(|| info["project_urls"]["Repository"].as_str())
        .or_else(|| info["project_urls"]["GitHub"].as_str())
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Pypi,
        name: name.to_string(),
        version: info["version"].as_str().map(ToString::to_string),
        license,
        downloads: None,
        description: info["summary"].as_str().unwrap_or("").to_string(),
        repo_url,
        homepage: info["home_page"]
            .as_str()
            .or_else(|| info["project_url"].as_str())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://pypi.org/project/{name}/"))),
        advisories: Vec::new(),
    })
}

fn parse_go(module: &str, json: &Value) -> Option<PkgInfo> {
    let version = json["Version"].as_str().map(ToString::to_string)?;
    let repo_url = if module.starts_with("github.com/") || module.starts_with("gitlab.com/") {
        Some(format!("https://{module}"))
    } else {
        json["Origin"]["URL"].as_str().map(ToString::to_string)
    };
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Go,
        name: module.to_string(),
        version: Some(version),
        license: None,
        downloads: None,
        description: String::new(),
        repo_url,
        homepage: Some(format!("https://pkg.go.dev/{module}")),
        advisories: Vec::new(),
    })
}

fn parse_maven(json: &Value) -> Option<PkgInfo> {
    let doc = json["response"]["docs"].as_array()?.first()?;
    let g = doc["g"].as_str()?;
    let a = doc["a"].as_str()?;
    let id = format!("{g}:{a}");
    Some(PkgInfo {
        ecosystem: PkgEcosystem::MavenCentral,
        name: id,
        version: doc["latestVersion"]
            .as_str()
            .or_else(|| doc["v"].as_str())
            .map(ToString::to_string),
        license: None,
        downloads: None,
        description: String::new(),
        repo_url: None,
        homepage: Some(format!("https://central.sonatype.com/artifact/{g}/{a}")),
        advisories: Vec::new(),
    })
}

fn parse_nuget(json: &Value) -> Option<PkgInfo> {
    let item = json["data"].as_array()?.first()?;
    let id = item["id"].as_str()?;
    Some(PkgInfo {
        ecosystem: PkgEcosystem::NuGet,
        name: id.to_string(),
        version: item["version"].as_str().map(ToString::to_string),
        license: None,
        downloads: item["totalDownloads"].as_u64(),
        description: item["description"].as_str().unwrap_or("").to_string(),
        repo_url: item["projectUrl"].as_str().map(ToString::to_string),
        homepage: Some(format!("https://www.nuget.org/packages/{id}")),
        advisories: Vec::new(),
    })
}

fn parse_rubygems(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let license = json["licenses"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::RubyGems,
        name: name.to_string(),
        version: json["version"].as_str().map(ToString::to_string),
        license,
        downloads: json["downloads"].as_u64(),
        description: json["info"].as_str().unwrap_or("").to_string(),
        repo_url: json["source_code_uri"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        homepage: json["homepage_uri"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://rubygems.org/gems/{name}"))),
        advisories: Vec::new(),
    })
}

fn parse_packagist(name: &str, json: &Value) -> Option<PkgInfo> {
    let key = name.to_ascii_lowercase();
    let pkg = json["packages"][&key]
        .as_array()
        .or_else(|| json["packages"][name].as_array())?
        .first()?;
    let license = pkg["license"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Packagist,
        name: pkg["name"].as_str().unwrap_or(name).to_string(),
        version: pkg["version"].as_str().map(ToString::to_string),
        license,
        downloads: None,
        description: pkg["description"].as_str().unwrap_or("").to_string(),
        repo_url: pkg["source"]["url"].as_str().map(clean_repo_url),
        homepage: pkg["homepage"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://packagist.org/packages/{key}"))),
        advisories: Vec::new(),
    })
}

fn parse_hex(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let meta = &json["meta"];
    let license = meta["licenses"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let repo_url = meta["links"]["GitHub"]
        .as_str()
        .or_else(|| meta["links"]["Source"].as_str())
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Hex,
        name: name.to_string(),
        version: json["latest_stable_version"]
            .as_str()
            .or_else(|| json["latest_version"].as_str())
            .map(ToString::to_string),
        license,
        downloads: json["downloads"]["all"].as_u64(),
        description: meta["description"].as_str().unwrap_or("").to_string(),
        repo_url,
        homepage: json["html_url"]
            .as_str()
            .map(ToString::to_string)
            .or_else(|| Some(format!("https://hex.pm/packages/{name}"))),
        advisories: Vec::new(),
    })
}

fn parse_pub(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let latest = &json["latest"];
    let pubspec = &latest["pubspec"];
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Pub,
        name: name.to_string(),
        version: latest["version"].as_str().map(ToString::to_string),
        license: None,
        downloads: None,
        description: pubspec["description"].as_str().unwrap_or("").to_string(),
        repo_url: pubspec["repository"]
            .as_str()
            .or_else(|| pubspec["homepage"].as_str())
            .map(ToString::to_string),
        homepage: Some(format!("https://pub.dev/packages/{name}")),
        advisories: Vec::new(),
    })
}

fn parse_cocoapods(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let version = json["versions"]
        .as_array()
        .and_then(|arr| arr.last())
        .and_then(|v| v["name"].as_str())
        .map(ToString::to_string);
    Some(PkgInfo {
        ecosystem: PkgEcosystem::CocoaPods,
        name: name.to_string(),
        version,
        license: None,
        downloads: None,
        description: String::new(),
        repo_url: None,
        homepage: Some(format!("https://cocoapods.org/pods/{name}")),
        advisories: Vec::new(),
    })
}

fn parse_homebrew(json: &Value) -> Option<PkgInfo> {
    let name = json["name"].as_str()?;
    let version = json["versions"]["stable"].as_str().map(ToString::to_string);
    let downloads = json["analytics"]["install"]["365d"][name].as_u64();
    Some(PkgInfo {
        ecosystem: PkgEcosystem::Homebrew,
        name: name.to_string(),
        version,
        license: json["license"].as_str().map(ToString::to_string),
        downloads,
        description: json["desc"].as_str().unwrap_or("").to_string(),
        repo_url: json["urls"]["stable"]["url"]
            .as_str()
            .filter(|s| s.contains("github.com") || s.contains("gitlab.com"))
            .map(ToString::to_string),
        homepage: json["homepage"].as_str().map(ToString::to_string),
        advisories: Vec::new(),
    })
}

fn clean_repo_url(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("git+")
        .trim_end_matches(".git")
        .to_string()
}
