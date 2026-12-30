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

/// GitHub user object embedded in release and commit API payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubAuthor {
    /// GitHub username/login.
    pub login: String,
    /// Numeric GitHub user ID when available.
    #[serde(default)]
    pub id: Option<u64>,
    /// Profile URL when available.
    #[serde(default)]
    pub html_url: Option<String>,
}

/// Defensive model for GitHub release JSON payloads.
///
/// `author` is `Option<GithubAuthor>` because GitHub emits `"author": null`
/// when the publishing account has been deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubRelease {
    /// Git tag associated with the release.
    pub tag_name: String,
    /// Optional release title.
    #[serde(default)]
    pub name: Option<String>,
    /// Optional Markdown release notes.
    #[serde(default)]
    pub body: Option<String>,
    /// Whether the release is a draft.
    #[serde(default)]
    pub draft: bool,
    /// Whether the release is marked as a prerelease.
    #[serde(default)]
    pub prerelease: bool,
    /// ISO-8601 publication timestamp when published.
    #[serde(default)]
    pub published_at: Option<String>,
    /// Publishing user, or `None` when the account is deleted (`"author": null`).
    #[serde(default)]
    pub author: Option<GithubAuthor>,
    /// Canonical web URL for the release.
    #[serde(default)]
    pub html_url: Option<String>,
}

/// Git author metadata nested inside a GitHub commit payload (`commit.author`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubCommitAuthorInfo {
    /// Author display name from git commit metadata.
    #[serde(default)]
    pub name: Option<String>,
    /// Author email from git commit metadata.
    #[serde(default)]
    pub email: Option<String>,
    /// ISO-8601 commit date string.
    #[serde(default)]
    pub date: Option<String>,
}

/// Nested `commit` object inside a GitHub REST API commit entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubCommitPayload {
    /// Commit message subject and body.
    pub message: String,
    /// Git commit author metadata when present.
    #[serde(default)]
    pub author: Option<GithubCommitAuthorInfo>,
}

/// Defensive model for GitHub REST API commit payloads.
///
/// `author` is `Option<GithubAuthor>` because GitHub emits `"author": null`
/// when the commit email is unlinked or the account has been deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubCommit {
    /// Full commit SHA.
    pub sha: String,
    /// Git commit details.
    pub commit: GithubCommitPayload,
    /// Linked GitHub account, or `None` when unlinked/deleted (`"author": null`).
    #[serde(default)]
    pub author: Option<GithubAuthor>,
    /// Canonical web URL for the commit.
    #[serde(default)]
    pub html_url: Option<String>,
}

/// Parses a single GitHub release JSON object defensively (tolerating `author: null`).
pub fn parse_github_release(json: &str) -> Result<GithubRelease, serde_json::Error> {
    serde_json::from_str(json)
}

/// Parses a JSON array of GitHub releases defensively (tolerating `author: null`).
pub fn parse_github_releases(json: &str) -> Result<Vec<GithubRelease>, serde_json::Error> {
    serde_json::from_str(json)
}

/// Parses a JSON array of GitHub commits defensively (tolerating `author: null`).
pub fn parse_github_commits(json: &str) -> Result<Vec<GithubCommit>, serde_json::Error> {
    serde_json::from_str(json)
}

/// Normalized commit summary used for Gitql-style filtering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitSummary {
    /// Commit SHA (short or full).
    pub sha: String,
    /// Commit message (subject or full message).
    pub message: String,
    /// Author name or login when known.
    #[serde(default)]
    pub author: Option<String>,
    /// ISO-8601 date or timestamp (e.g. `2026-04-01` or `2026-04-01T12:00:00Z`).
    #[serde(default)]
    pub date: Option<String>,
    /// Repository-relative file paths touched by the commit.
    #[serde(default)]
    pub paths: Vec<String>,
}

/// Gitql-style filter matching `--since`, `--author`, and `--path` over commit summaries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitFilter {
    /// Inclusive lower-bound ISO-8601 date or timestamp (`--since`).
    #[serde(default)]
    pub since: Option<String>,
    /// Case-insensitive substring match on commit author (`--author`).
    #[serde(default)]
    pub author: Option<String>,
    /// POSIX-normalized path prefix or substring match (`--path`).
    #[serde(default)]
    pub path: Option<String>,
}

impl CommitFilter {
    /// Returns `true` when `commit` satisfies all configured filter predicates.
    #[must_use]
    pub fn matches(&self, commit: &CommitSummary) -> bool {
        if let Some(since_raw) = self
            .since
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let Some(date_raw) = commit
                .date
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return false;
            };
            if date_raw < since_raw {
                return false;
            }
        }

        if let Some(author_raw) = self
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let needle = author_raw.to_ascii_lowercase();
            let Some(commit_author) = commit
                .author
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return false;
            };
            if !commit_author.to_ascii_lowercase().contains(&needle) {
                return false;
            }
        }

        if let Some(path_raw) = self
            .path
            .as_deref()
            .map(normalize_filter_path)
            .filter(|s| !s.is_empty())
        {
            let path_matched = commit.paths.iter().any(|p| {
                let norm = normalize_filter_path(p);
                norm == path_raw
                    || norm.starts_with(&format!("{path_raw}/"))
                    || norm.contains(&path_raw)
            });
            if !path_matched {
                return false;
            }
        }

        true
    }

    /// Returns references to all commits matching this filter, preserving input order.
    #[must_use]
    pub fn filter_commits<'a>(&self, commits: &'a [CommitSummary]) -> Vec<&'a CommitSummary> {
        commits.iter().filter(|c| self.matches(c)).collect()
    }
}

/// Filters `commits` using `filter` (`--since`, `--author`, `--path`).
#[must_use]
pub fn filter_commits<'a>(
    commits: &'a [CommitSummary],
    filter: &CommitFilter,
) -> Vec<&'a CommitSummary> {
    filter.filter_commits(commits)
}

fn normalize_filter_path(raw: &str) -> String {
    raw.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_start_matches('/')
        .trim_end_matches('/')
        .to_string()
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

    #[test]
    fn parses_github_release_and_commit_with_null_author() {
        let releases_json = r#"[
            {
                "tag_name": "v1.0.0",
                "name": "Initial Release",
                "body": "Notes",
                "draft": false,
                "prerelease": false,
                "published_at": "2026-01-10T00:00:00Z",
                "author": null,
                "html_url": "https://github.com/org/repo/releases/tag/v1.0.0"
            },
            {
                "tag_name": "v1.1.0",
                "name": "Patch",
                "author": { "login": "octocat", "id": 1 }
            }
        ]"#;
        let releases = parse_github_releases(releases_json).expect("releases with null author");
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].tag_name, "v1.0.0");
        assert!(releases[0].author.is_none());
        assert_eq!(
            releases[1].author.as_ref().map(|a| a.login.as_str()),
            Some("octocat")
        );

        let commits_json = r#"[
            {
                "sha": "abc123",
                "commit": {
                    "message": "ghost commit",
                    "author": { "name": "Former Dev", "date": "2026-02-01T12:00:00Z" }
                },
                "author": null
            }
        ]"#;
        let commits = parse_github_commits(commits_json).expect("commits with null author");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].sha, "abc123");
        assert!(commits[0].author.is_none());
        assert_eq!(
            commits[0]
                .commit
                .author
                .as_ref()
                .and_then(|a| a.name.as_deref()),
            Some("Former Dev")
        );
    }

    #[test]
    fn filters_commit_summaries_by_since_author_and_path() {
        let commits = vec![
            CommitSummary {
                sha: "1".to_string(),
                message: "init".to_string(),
                author: Some("Alice".to_string()),
                date: Some("2026-01-15T10:00:00Z".to_string()),
                paths: vec!["README.md".to_string()],
            },
            CommitSummary {
                sha: "2".to_string(),
                message: "feat: parser".to_string(),
                author: Some("Alice Dev".to_string()),
                date: Some("2026-04-02T09:30:00Z".to_string()),
                paths: vec!["crates/bs-dev/src/git/forges.rs".to_string()],
            },
            CommitSummary {
                sha: "3".to_string(),
                message: "chore: docs".to_string(),
                author: Some("Bob".to_string()),
                date: Some("2026-04-05T14:00:00Z".to_string()),
                paths: vec!["crates/bs-dev/src/git/anatomy.rs".to_string()],
            },
        ];

        let filter = CommitFilter {
            since: Some("2026-04-01".to_string()),
            author: Some("alice".to_string()),
            path: Some("crates/bs-dev".to_string()),
        };
        let matched = filter_commits(&commits, &filter);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].sha, "2");

        let empty_filter = CommitFilter::default();
        assert_eq!(filter_commits(&commits, &empty_filter).len(), 3);
    }

    #[test]
    fn handles_missing_author_draft_release_and_windows_filter_paths() {
        let single_null = r#"{
            "tag_name": "v2.0.0-rc1",
            "name": null,
            "body": null,
            "draft": true,
            "prerelease": true,
            "published_at": null,
            "author": null
        }"#;
        let rel = parse_github_release(single_null).expect("single release with nulls");
        assert_eq!(rel.tag_name, "v2.0.0-rc1");
        assert!(rel.draft);
        assert!(rel.published_at.is_none());
        assert!(rel.author.is_none());

        let missing_author = r#"{ "tag_name": "v2.0.1" }"#;
        let rel2 = parse_github_release(missing_author).expect("release omitting author");
        assert!(rel2.author.is_none());

        let commits = vec![
            CommitSummary {
                sha: "a".to_string(),
                message: "ghost".to_string(),
                author: None,
                date: Some("2026-05-01T00:00:00Z".to_string()),
                paths: vec![r".\crates\bs-dev\src\git\forges.rs".to_string()],
            },
            CommitSummary {
                sha: "b".to_string(),
                message: "no date".to_string(),
                author: Some("Alice".to_string()),
                date: None,
                paths: vec!["crates/bs-dev/src/git/forges.rs".to_string()],
            },
            CommitSummary {
                sha: "c".to_string(),
                message: "match".to_string(),
                author: Some("Alice".to_string()),
                date: Some("2026-05-02T00:00:00Z".to_string()),
                paths: vec![r"crates\bs-dev\src\git\forges.rs".to_string()],
            },
        ];

        assert_eq!(
            filter_commits(
                &commits,
                &CommitFilter {
                    author: Some("alice".to_string()),
                    ..Default::default()
                }
            )
            .iter()
            .map(|c| c.sha.as_str())
            .collect::<Vec<_>>(),
            vec!["b", "c"]
        );

        assert_eq!(
            filter_commits(
                &commits,
                &CommitFilter {
                    since: Some("2026-05-01".to_string()),
                    path: Some("./crates/bs-dev/".to_string()),
                    ..Default::default()
                }
            )
            .iter()
            .map(|c| c.sha.as_str())
            .collect::<Vec<_>>(),
            vec!["a", "c"]
        );
    }
}
