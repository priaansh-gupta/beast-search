//! Per-file commit history for local repositories and public GitHub repos (`--history <file>`).

use std::path::Path;
use std::process::Command;

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod, ImpersonateProfile},
};
use serde::{Deserialize, Serialize};

use super::forges::{GitForge, parse_forge_repo, parse_github_commits};

/// Default maximum commits returned by file history queries.
pub const DEFAULT_HISTORY_LIMIT: usize = 20;

/// Hard maximum commits returned by file history queries.
pub const MAX_HISTORY_LIMIT: usize = 100;

/// Default git ref used for remote GitHub file history queries.
pub const DEFAULT_HISTORY_REF: &str = "main";

const HISTORY_FIELD_SEP: char = '\x1f';
const HISTORY_TIMEOUT_MS: u64 = 10_000;
const HISTORY_MAX_BYTES: usize = 2 * 1024 * 1024;

/// A single structured commit entry touching the requested file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileHistoryCommit {
    /// Full commit SHA hash.
    pub hash: String,
    /// Abbreviated commit SHA hash.
    pub short_hash: String,
    /// Author display name or login.
    pub author: String,
    /// ISO-8601 commit date string.
    pub date: String,
    /// First line of the commit message.
    pub subject: String,
}

/// File commit history report returned by [`get_file_history`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileHistoryReport {
    /// Repository path or `owner/repo` slug.
    pub target: String,
    /// Validated repository-relative POSIX file path.
    pub file_path: String,
    /// Git ref queried (branch, tag, SHA, or `HEAD` for local default).
    pub git_ref: String,
    /// Data source (`"local"` or `"github"`).
    pub source: String,
    /// Commits touching `file_path` in reverse chronological order.
    pub commits: Vec<FileHistoryCommit>,
    /// Optional `https://github.githistory.xyz/<owner>/<repo>/blob/<ref>/<path>` link for GitHub repos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub githistory_url: Option<String>,
}

/// Clamps an optional history commit limit into `1..=MAX_HISTORY_LIMIT` (default `20`).
#[must_use]
pub fn clamp_history_limit(limit: Option<usize>) -> usize {
    limit
        .unwrap_or(DEFAULT_HISTORY_LIMIT)
        .clamp(1, MAX_HISTORY_LIMIT)
}

/// Validates and normalizes a repository-relative file path.
///
/// Rejects empty paths, leading `-` (flag injection), absolute paths, Windows drive
/// prefixes, null/control characters, and `..` traversal segments.
pub fn validate_history_file_path(file_path: &str) -> Result<String> {
    let raw = file_path.trim();
    if raw.is_empty() {
        return Err(BeastError::Config(
            "history file path must not be empty".to_string(),
        ));
    }
    if raw.bytes().any(|b| b == 0 || b < 0x20) {
        return Err(BeastError::Config(
            "history file path contains control characters".to_string(),
        ));
    }
    if raw.starts_with('-') {
        return Err(BeastError::Config(
            "history file path must not start with '-'".to_string(),
        ));
    }

    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || has_windows_drive_prefix(&normalized) {
        return Err(BeastError::Config(
            "history file path must be relative to the repository root".to_string(),
        ));
    }

    let mut clean_segments = Vec::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(BeastError::Config(
                "history file path must not contain '..' traversal segments".to_string(),
            ));
        }
        clean_segments.push(seg);
    }

    if clean_segments.is_empty() {
        return Err(BeastError::Config(
            "history file path must point to a file inside the repository".to_string(),
        ));
    }

    let joined = clean_segments.join("/");
    if joined.starts_with('-') {
        return Err(BeastError::Config(
            "history file path must not start with '-'".to_string(),
        ));
    }
    Ok(joined)
}

/// Validates a git ref name (branch, tag, or commit SHA).
pub fn validate_git_ref(git_ref: &str) -> Result<String> {
    let trimmed = git_ref.trim();
    if trimmed.is_empty() {
        return Ok(DEFAULT_HISTORY_REF.to_string());
    }
    if trimmed.starts_with('-')
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.bytes().any(|b| b <= 0x20)
    {
        return Err(BeastError::Config(format!("invalid git ref: '{trimmed}'")));
    }
    Ok(trimmed.to_string())
}

/// Builds the public GitHub REST API commits URL for a single file.
///
/// Omits `&sha=` when `git_ref` is empty so GitHub uses the repository's default branch.
#[must_use]
pub fn github_file_commits_url(
    owner: &str,
    repo: &str,
    file_path: &str,
    git_ref: &str,
    limit: usize,
) -> String {
    let enc_path: String = url::form_urlencoded::byte_serialize(file_path.as_bytes()).collect();
    let per_page = limit.clamp(1, MAX_HISTORY_LIMIT);
    let trimmed_ref = git_ref.trim();
    if trimmed_ref.is_empty() {
        return format!(
            "https://api.github.com/repos/{owner}/{repo}/commits?path={enc_path}&per_page={per_page}"
        );
    }
    let enc_ref: String = url::form_urlencoded::byte_serialize(trimmed_ref.as_bytes()).collect();
    format!(
        "https://api.github.com/repos/{owner}/{repo}/commits?path={enc_path}&sha={enc_ref}&per_page={per_page}"
    )
}

/// Builds the `github.githistory.xyz` viewer URL for a GitHub file.
#[must_use]
pub fn githistory_url_for_repo(owner: &str, repo: &str, git_ref: &str, file_path: &str) -> String {
    let enc_ref = encode_path_segments(git_ref);
    let enc_path = encode_path_segments(file_path);
    format!("https://github.githistory.xyz/{owner}/{repo}/blob/{enc_ref}/{enc_path}")
}

/// Retrieves file history from either a local git repository directory or a public GitHub repo.
pub async fn get_file_history(
    fetcher: &dyn Fetcher,
    target: &str,
    file_path: &str,
    limit: Option<usize>,
    git_ref: Option<&str>,
) -> Result<FileHistoryReport> {
    let local_path = Path::new(target);
    if local_path.exists() && local_path.is_dir() {
        let root = local_path.to_path_buf();
        let file_owned = file_path.to_string();
        let ref_owned = git_ref.map(ToString::to_string);
        return tokio::task::spawn_blocking(move || {
            get_local_file_history(&root, &file_owned, limit, ref_owned.as_deref())
        })
        .await
        .map_err(|e| BeastError::ExtractionFailed(format!("git history task panicked: {e}")))?;
    }

    let forge_repo = parse_forge_repo(target).ok_or_else(|| {
        BeastError::Config(format!(
            "invalid repository target '{target}' for file history (pass a local repo path or GitHub owner/repo)"
        ))
    })?;
    if forge_repo.forge != GitForge::Github {
        return Err(BeastError::Config(format!(
            "remote file history currently supports GitHub repositories only (got {})",
            forge_repo.host
        )));
    }

    get_github_file_history(
        fetcher,
        &forge_repo.owner,
        &forge_repo.name,
        file_path,
        limit,
        git_ref,
    )
    .await
}

/// Retrieves file commit history from a local git repository using safe argument arrays.
pub fn get_local_file_history(
    repo_root: &Path,
    file_path: &str,
    limit: Option<usize>,
    git_ref: Option<&str>,
) -> Result<FileHistoryReport> {
    let safe_path = validate_history_file_path(file_path)?;
    let max_count = clamp_history_limit(limit);
    let resolved_ref = match git_ref.map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => validate_git_ref(r)?,
        None => "HEAD".to_string(),
    };

    let canonical_root = std::fs::canonicalize(repo_root).map_err(|e| {
        BeastError::Config(format!(
            "unable to access local repository '{}': {e}",
            repo_root.display()
        ))
    })?;
    let candidate = canonical_root.join(&safe_path);
    if candidate.exists() {
        let canonical_candidate = std::fs::canonicalize(&candidate).map_err(|e| {
            BeastError::Config(format!("unable to resolve file path '{safe_path}': {e}"))
        })?;
        if !canonical_candidate.starts_with(&canonical_root) {
            return Err(BeastError::Config(
                "history file path escapes the repository root".to_string(),
            ));
        }
    }

    let format_arg = "--format=%H%x1f%h%x1f%an%x1f%aI%x1f%s";
    let max_count_arg = format!("--max-count={max_count}");
    let output = Command::new("git")
        .arg("-C")
        .arg(&canonical_root)
        .arg("log")
        .arg("--follow")
        .arg(&max_count_arg)
        .arg(format_arg)
        .arg(&resolved_ref)
        .arg("--")
        .arg(&safe_path)
        .output()
        .map_err(|e| BeastError::ExtractionFailed(format!("failed to invoke git log: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(BeastError::ExtractionFailed(format!(
            "git log failed: {}",
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let commits = parse_git_log_output(&stdout);

    Ok(FileHistoryReport {
        target: repo_root.display().to_string(),
        file_path: safe_path,
        git_ref: resolved_ref,
        source: "local".to_string(),
        commits,
        githistory_url: None,
    })
}

/// Retrieves public read-only file commit history from the GitHub REST API.
pub async fn get_github_file_history(
    fetcher: &dyn Fetcher,
    owner: &str,
    repo: &str,
    file_path: &str,
    limit: Option<usize>,
    git_ref: Option<&str>,
) -> Result<FileHistoryReport> {
    let safe_path = validate_history_file_path(file_path)?;
    let max_count = clamp_history_limit(limit);
    let explicit_ref = match git_ref.map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => Some(validate_git_ref(r)?),
        None => None,
    };
    let url = github_file_commits_url(
        owner,
        repo,
        &safe_path,
        explicit_ref.as_deref().unwrap_or(""),
        max_count,
    );

    let mut headers = vec![
        (
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        ),
        ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
    ];
    if let Some(token) = std::env::var("GITHUB_TOKEN")
        .ok()
        .or_else(|| std::env::var("GH_TOKEN").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        headers.push(("Authorization".to_string(), format!("Bearer {token}")));
    }

    let req = FetchRequest {
        url,
        method: HttpMethod::Get,
        impersonate: ImpersonateProfile::None,
        stealthy_headers: false,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: HISTORY_MAX_BYTES,
        timeout_ms: HISTORY_TIMEOUT_MS,
        headers,
        ..Default::default()
    };

    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }

    let body = String::from_utf8_lossy(&resp.body);
    let raw_commits = parse_github_commits(&body).map_err(|e| {
        BeastError::ExtractionFailed(format!("failed to parse GitHub commits payload: {e}"))
    })?;

    let commits = raw_commits
        .into_iter()
        .take(max_count)
        .map(|c| {
            let short_hash: String = c.sha.chars().take(7).collect();
            let author = c
                .commit
                .author
                .as_ref()
                .and_then(|a| a.name.clone())
                .or_else(|| c.author.as_ref().map(|a| a.login.clone()))
                .unwrap_or_default();
            let date = c
                .commit
                .author
                .as_ref()
                .and_then(|a| a.date.clone())
                .unwrap_or_default();
            let subject = c.commit.message.lines().next().unwrap_or("").to_string();
            FileHistoryCommit {
                hash: c.sha,
                short_hash,
                author,
                date,
                subject,
            }
        })
        .collect();

    let report_ref = explicit_ref.unwrap_or_else(|| "HEAD".to_string());
    let githistory_ref = if report_ref == "HEAD" {
        DEFAULT_HISTORY_REF
    } else {
        report_ref.as_str()
    };
    Ok(FileHistoryReport {
        target: format!("{owner}/{repo}"),
        file_path: safe_path.clone(),
        git_ref: report_ref.clone(),
        source: "github".to_string(),
        commits,
        githistory_url: Some(githistory_url_for_repo(
            owner,
            repo,
            githistory_ref,
            &safe_path,
        )),
    })
}

fn parse_git_log_output(stdout: &str) -> Vec<FileHistoryCommit> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_end_matches('\r');
            if trimmed.is_empty() {
                return None;
            }
            let mut parts = trimmed.splitn(5, HISTORY_FIELD_SEP);
            let hash = parts.next()?.to_string();
            let short_hash = parts.next()?.to_string();
            let author = parts.next()?.to_string();
            let date = parts.next()?.to_string();
            let subject = parts.next().unwrap_or("").to_string();
            Some(FileHistoryCommit {
                hash,
                short_hash,
                author,
                date,
                subject,
            })
        })
        .collect()
}

fn has_windows_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn encode_path_segments(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            let mut out = String::new();
            for b in seg.bytes() {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    out.push(b as char);
                } else {
                    out.push('%');
                    out.push(hex_upper(b >> 4));
                    out.push(hex_upper(b & 0x0f));
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn hex_upper(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;

    struct MockFetcher {
        status: u16,
        body: String,
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch(&self, _req: FetchRequest) -> Result<FetchResponse> {
            Ok(FetchResponse {
                url: _req.url,
                status: self.status,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from(self.body.clone()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[test]
    fn validates_and_rejects_unsafe_file_paths() {
        assert_eq!(
            validate_history_file_path("./src\\main.rs").unwrap(),
            "src/main.rs"
        );
        assert!(validate_history_file_path("").is_err());
        assert!(validate_history_file_path("-exec").is_err());
        assert!(validate_history_file_path("--format=full").is_err());
        assert!(validate_history_file_path("../secret.txt").is_err());
        assert!(validate_history_file_path("src/../../secret.txt").is_err());
        assert!(validate_history_file_path("/etc/passwd").is_err());
        assert!(validate_history_file_path("C:\\Windows\\System32\\cmd.exe").is_err());
        assert!(validate_history_file_path("src/file\0.rs").is_err());
    }

    #[test]
    fn clamps_limit_and_validates_refs() {
        assert_eq!(clamp_history_limit(None), 20);
        assert_eq!(clamp_history_limit(Some(0)), 1);
        assert_eq!(clamp_history_limit(Some(500)), 100);
        assert_eq!(validate_git_ref("").unwrap(), "main");
        assert!(validate_git_ref("--all").is_err());
        assert!(validate_git_ref("main..dev").is_err());
    }

    #[test]
    fn parses_git_log_output_records() {
        let sample =
            "abc1234567890\x1fabc1234\x1fAda Lovelace\x1f2026-01-15T10:20:30Z\x1ffeat: init\n";
        let commits = parse_git_log_output(sample);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].hash, "abc1234567890");
        assert_eq!(commits[0].short_hash, "abc1234");
        assert_eq!(commits[0].author, "Ada Lovelace");
        assert_eq!(commits[0].date, "2026-01-15T10:20:30Z");
        assert_eq!(commits[0].subject, "feat: init");
    }

    #[test]
    fn builds_github_and_githistory_urls() {
        assert_eq!(
            github_file_commits_url("octocat", "hello", "src/lib.rs", "main", 250),
            "https://api.github.com/repos/octocat/hello/commits?path=src%2Flib.rs&sha=main&per_page=100"
        );
        assert_eq!(
            github_file_commits_url("octocat", "hello", "src/lib.rs", "", 5),
            "https://api.github.com/repos/octocat/hello/commits?path=src%2Flib.rs&per_page=5"
        );
        assert_eq!(
            githistory_url_for_repo("octocat", "hello", "main", "src/lib.rs"),
            "https://github.githistory.xyz/octocat/hello/blob/main/src/lib.rs"
        );
    }

    #[tokio::test]
    async fn fetches_github_file_history_and_handles_null_author() {
        let payload = r#"[
            {
                "sha": "1234567890abcdef1234567890abcdef12345678",
                "commit": {
                    "message": "fix: handle empty input\n\nMore details.",
                    "author": {
                        "name": "Grace Hopper",
                        "date": "2026-02-01T12:00:00Z"
                    }
                },
                "author": null
            }
        ]"#;
        let fetcher = MockFetcher {
            status: 200,
            body: payload.to_string(),
        };
        let report = get_file_history(&fetcher, "octocat/hello", "src/main.rs", Some(5), None)
            .await
            .unwrap();
        assert_eq!(report.source, "github");
        assert_eq!(report.git_ref, "HEAD");
        assert_eq!(
            report.githistory_url.as_deref(),
            Some("https://github.githistory.xyz/octocat/hello/blob/main/src/main.rs")
        );
        assert_eq!(report.commits.len(), 1);
        assert_eq!(report.commits[0].short_hash, "1234567");
        assert_eq!(report.commits[0].author, "Grace Hopper");
        assert_eq!(report.commits[0].subject, "fix: handle empty input");
    }

    #[test]
    fn reads_local_git_history_with_follow() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let git_ok = Command::new("git").arg("--version").output().is_ok();
        if !git_ok {
            return;
        }
        let run = |args: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(args)
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?} failed");
        };
        run(&["init", "-b", "main"]);
        run(&["config", "user.email", "test@example.com"]);
        run(&["config", "user.name", "Test User"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-m", "initial file"]);
        run(&["mv", "a.txt", "b.txt"]);
        run(&["commit", "-m", "rename to b"]);

        let report = get_local_file_history(root, "b.txt", Some(10), None).unwrap();
        assert_eq!(report.source, "local");
        assert!(report.githistory_url.is_none());
        assert_eq!(report.commits.len(), 2);
        assert_eq!(report.commits[0].subject, "rename to b");
        assert_eq!(report.commits[1].subject, "initial file");
    }
}
