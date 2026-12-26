//! Multi-forge repository URL resolution supporting GitHub, GitLab,
//! Codeberg / Forgejo / Gitea (`api/v1/repos/...`), and SourceHut (`git.sr.ht`).

use serde::{Deserialize, Serialize};
use url::Url;

/// Supported git hosting forge families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitForge {
    /// GitHub (`github.com`).
    Github,
    /// GitLab (`gitlab.com` or self-hosted `gitlab.*`).
    Gitlab,
    /// Codeberg (`codeberg.org`, Forgejo-based).
    Codeberg,
    /// Self-hosted Forgejo instance.
    Forgejo,
    /// Self-hosted Gitea instance.
    Gitea,
    /// SourceHut (`git.sr.ht`).
    SourceHut,
}

/// Parsed repository identity across supported git forges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeRepo {
    /// Detected forge family.
    pub forge: GitForge,
    /// Hostname (e.g. `github.com`, `gitlab.com`, `codeberg.org`, `git.sr.ht`).
    pub host: String,
    /// Owner/user/top-level namespace (for SourceHut, without leading `~`).
    pub owner: String,
    /// Repository name without `.git` suffix.
    pub name: String,
    /// Full namespace path (e.g. `group/subgroup/repo` for GitLab, `owner/repo` otherwise).
    pub namespace: String,
}

impl ForgeRepo {
    /// Canonical web URL for the repository root.
    #[must_use]
    pub fn web_url(&self) -> String {
        match self.forge {
            GitForge::SourceHut => format!("https://{}/~{}/{}", self.host, self.owner, self.name),
            _ => format!("https://{}/{}", self.host, self.namespace),
        }
    }

    /// Canonical REST API URL for repository metadata.
    #[must_use]
    pub fn api_repo_url(&self) -> String {
        match self.forge {
            GitForge::Github => {
                format!("https://api.github.com/repos/{}/{}", self.owner, self.name)
            }
            GitForge::Gitlab => {
                let enc: String =
                    url::form_urlencoded::byte_serialize(self.namespace.as_bytes()).collect();
                format!("https://{}/api/v4/projects/{enc}", self.host)
            }
            GitForge::Codeberg | GitForge::Forgejo | GitForge::Gitea => {
                format!("https://{}/api/v1/repos/{}", self.host, self.namespace)
            }
            GitForge::SourceHut => format!("https://{}/~{}/{}", self.host, self.owner, self.name),
        }
    }

    /// Canonical source archive download URL for `git_ref` (branch, tag, or commit SHA).
    #[must_use]
    pub fn archive_url(&self, git_ref: &str) -> String {
        let r = git_ref.trim();
        let resolved =
            if self.forge == GitForge::Github && (r.is_empty() || r.eq_ignore_ascii_case("HEAD")) {
                "main"
            } else {
                r
            };
        let enc_ref: String = url::form_urlencoded::byte_serialize(resolved.as_bytes()).collect();
        match self.forge {
            GitForge::Github => {
                format!(
                    "https://codeload.github.com/{}/{}/zip/{enc_ref}",
                    self.owner, self.name
                )
            }
            GitForge::Gitlab => {
                let enc_ns: String =
                    url::form_urlencoded::byte_serialize(self.namespace.as_bytes()).collect();
                format!(
                    "https://{}/api/v4/projects/{enc_ns}/repository/archive.zip?sha={enc_ref}",
                    self.host
                )
            }
            GitForge::Codeberg | GitForge::Forgejo | GitForge::Gitea => {
                format!(
                    "https://{}/api/v1/repos/{}/archive/{enc_ref}.zip",
                    self.host, self.namespace
                )
            }
            GitForge::SourceHut => {
                format!(
                    "https://{}/~{}/{}/archive/{enc_ref}.tar.gz",
                    self.host, self.owner, self.name
                )
            }
        }
    }

    /// Builds a plain-text `.diff` or `.patch` URL for a pull/merge request when supported.
    #[must_use]
    pub fn change_diff_url(&self, number: u64, patch: bool) -> Option<String> {
        if number == 0 {
            return None;
        }
        let ext = if patch { "patch" } else { "diff" };
        match self.forge {
            GitForge::Github => Some(format!(
                "https://github.com/{}/{}/pull/{number}.{ext}",
                self.owner, self.name
            )),
            GitForge::Gitlab => Some(format!(
                "https://{}/{}/-/merge_requests/{number}.{ext}",
                self.host, self.namespace
            )),
            GitForge::Codeberg | GitForge::Forgejo | GitForge::Gitea => Some(format!(
                "https://{}/{}/pulls/{number}.{ext}",
                self.host, self.namespace
            )),
            GitForge::SourceHut => None,
        }
    }
}

/// Parses a repository URL or GitHub slug (`owner/repo`) across GitHub, GitLab,
/// Codeberg / Forgejo / Gitea, and SourceHut (`git.sr.ht`).
#[must_use]
pub fn parse_forge_repo(target: &str) -> Option<ForgeRepo> {
    let trimmed = target.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let parsed = Url::parse(trimmed).ok()?;
        let host = parsed.host_str()?.to_ascii_lowercase();
        let raw_segments: Vec<&str> = parsed.path_segments()?.filter(|s| !s.is_empty()).collect();
        return build_from_host_and_segments(&host, &raw_segments);
    }

    // Support explicit scheme-less known forge hosts such as `gitlab.com/group/repo`
    // or `git.sr.ht/~alice/project`.
    if let Some((first, rest)) = trimmed.split_once('/') {
        let lower_first = first.to_ascii_lowercase();
        if lower_first.contains('.') && !is_github_slug_host_collision(&lower_first) {
            let segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
            return build_from_host_and_segments(&lower_first, &segments);
        }
    }

    // Default bare `owner/repo` slug to GitHub.
    let stripped = trimmed.strip_suffix(".git").unwrap_or(trimmed);
    let parts: Vec<&str> = stripped.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() == 2 && is_safe_segment(parts[0]) && is_safe_segment(parts[1]) {
        return Some(ForgeRepo {
            forge: GitForge::Github,
            host: "github.com".to_string(),
            owner: parts[0].to_string(),
            name: parts[1].to_string(),
            namespace: format!("{}/{}", parts[0], parts[1]),
        });
    }
    None
}

fn is_github_slug_host_collision(_first: &str) -> bool {
    false
}

fn build_from_host_and_segments(host: &str, raw_segments: &[&str]) -> Option<ForgeRepo> {
    if raw_segments.len() < 2 {
        return None;
    }

    let forge = detect_forge_from_host(host)?;

    if forge == GitForge::SourceHut {
        let owner_raw = raw_segments[0];
        let owner = owner_raw.strip_prefix('~').unwrap_or(owner_raw);
        let name = raw_segments[1]
            .strip_suffix(".git")
            .unwrap_or(raw_segments[1]);
        if !is_safe_segment(owner) || !is_safe_segment(name) {
            return None;
        }
        return Some(ForgeRepo {
            forge,
            host: host.to_string(),
            owner: owner.to_string(),
            name: name.to_string(),
            namespace: format!("~{owner}/{name}"),
        });
    }

    // GitLab supports nested groups before optional `/-/` routes.
    let mut path_parts: Vec<&str> = Vec::new();
    for &seg in raw_segments {
        if forge == GitForge::Gitlab && seg == "-" {
            break;
        }
        path_parts.push(seg);
        if forge != GitForge::Gitlab && path_parts.len() == 2 {
            break;
        }
    }

    if path_parts.len() < 2 {
        return None;
    }
    let last_idx = path_parts.len() - 1;
    let clean_name = path_parts[last_idx]
        .strip_suffix(".git")
        .unwrap_or(path_parts[last_idx]);
    path_parts[last_idx] = clean_name;

    if !path_parts.iter().all(|s| is_safe_segment(s)) {
        return None;
    }

    let owner = path_parts[0].to_string();
    let name = clean_name.to_string();
    let namespace = path_parts.join("/");

    Some(ForgeRepo {
        forge,
        host: host.to_string(),
        owner,
        name,
        namespace,
    })
}

fn detect_forge_from_host(host: &str) -> Option<GitForge> {
    if host == "github.com" {
        Some(GitForge::Github)
    } else if host == "gitlab.com" || host.starts_with("gitlab.") {
        Some(GitForge::Gitlab)
    } else if host == "codeberg.org" {
        Some(GitForge::Codeberg)
    } else if host.contains("forgejo") {
        Some(GitForge::Forgejo)
    } else if host.contains("gitea") {
        Some(GitForge::Gitea)
    } else if host == "git.sr.ht" || host.ends_with(".sr.ht") {
        Some(GitForge::SourceHut)
    } else {
        None
    }
}

fn is_safe_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_gitlab_codeberg_forgejo_gitea_and_sourcehut() {
        let gl = parse_forge_repo("https://gitlab.com/group/sub/project.git").unwrap();
        assert_eq!(gl.forge, GitForge::Gitlab);
        assert_eq!(gl.namespace, "group/sub/project");
        assert_eq!(
            gl.api_repo_url(),
            "https://gitlab.com/api/v4/projects/group%2Fsub%2Fproject"
        );
        assert_eq!(
            gl.archive_url("main"),
            "https://gitlab.com/api/v4/projects/group%2Fsub%2Fproject/repository/archive.zip?sha=main"
        );
        assert_eq!(
            gl.change_diff_url(12, false).as_deref(),
            Some("https://gitlab.com/group/sub/project/-/merge_requests/12.diff")
        );

        let cb = parse_forge_repo("https://codeberg.org/alice/tool").unwrap();
        assert_eq!(cb.forge, GitForge::Codeberg);
        assert_eq!(
            cb.api_repo_url(),
            "https://codeberg.org/api/v1/repos/alice/tool"
        );
        assert_eq!(
            cb.archive_url("v1.0.0"),
            "https://codeberg.org/api/v1/repos/alice/tool/archive/v1.0.0.zip"
        );

        let gitea = parse_forge_repo("https://gitea.example.org/team/app").unwrap();
        assert_eq!(gitea.forge, GitForge::Gitea);
        assert_eq!(
            gitea.api_repo_url(),
            "https://gitea.example.org/api/v1/repos/team/app"
        );

        let fj = parse_forge_repo("https://forgejo.example.org/team/svc").unwrap();
        assert_eq!(fj.forge, GitForge::Forgejo);
        assert_eq!(
            fj.api_repo_url(),
            "https://forgejo.example.org/api/v1/repos/team/svc"
        );

        let srht = parse_forge_repo("https://git.sr.ht/~alice/demo").unwrap();
        assert_eq!(srht.forge, GitForge::SourceHut);
        assert_eq!(srht.owner, "alice");
        assert_eq!(srht.web_url(), "https://git.sr.ht/~alice/demo");
        assert_eq!(
            srht.archive_url("main"),
            "https://git.sr.ht/~alice/demo/archive/main.tar.gz"
        );
        assert_eq!(srht.change_diff_url(1, false), None);
    }

    #[test]
    fn resolves_github_slug_and_rejects_traversal() {
        let gh = parse_forge_repo("owner/repo").unwrap();
        assert_eq!(gh.forge, GitForge::Github);
        assert_eq!(gh.api_repo_url(), "https://api.github.com/repos/owner/repo");
        assert_eq!(
            gh.archive_url("HEAD"),
            "https://codeload.github.com/owner/repo/zip/main"
        );
        assert_eq!(
            gh.archive_url(""),
            "https://codeload.github.com/owner/repo/zip/main"
        );
        assert!(parse_forge_repo("../evil/repo").is_none());
        assert!(parse_forge_repo("https://codeberg.org/..").is_none());
    }
}
