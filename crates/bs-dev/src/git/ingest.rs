//! Repository zipball, local directory, and in-memory digest ingestion.

use std::{
    collections::BTreeSet,
    io::{Cursor, Read},
    path::Path,
};

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use zip::ZipArchive;

use super::{IngestLimits, IngestedFile, RepoDigest, RepoIngestRequest};

const DEFAULT_IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    "__pycache__",
    ".venv",
    "venv",
    ".idea",
    ".vscode",
];

const DEFAULT_BINARY_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "ico", "svg", "woff", "woff2", "ttf", "eot", "otf", "pdf",
    "zip", "tar", "gz", "bz2", "xz", "7z", "exe", "dll", "so", "dylib", "wasm", "bin", "lock",
    "mp3", "mp4", "mov", "avi",
];

/// Formats an estimated token count with human-readable `k` / `M` suffixes.
#[must_use]
pub fn format_token_count(tokens: usize) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}M", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Estimates LLM token count for UTF-8 text using the shared `bs_core::compact::estimate_tokens` estimator.
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    bs_core::compact::estimate_tokens(text)
}

/// Fetches and ingests a remote GitHub repository or local directory.
///
/// Prefers `codeload.github.com` archive downloads (avoiding `api.github.com`
/// unauthenticated 60 req/hr rate limits), falls back to `github.com/.../archive/`,
/// honors optional `GITHUB_TOKEN`/`GH_TOKEN`, retries once on 429/503 with
/// `Retry-After` backoff, checks a short-TTL local archive cache, and falls back
/// to `git clone --depth 1` if HTTP archive downloads fail.
pub async fn ingest_repo(fetcher: &dyn Fetcher, req: &RepoIngestRequest) -> Result<RepoDigest> {
    let local_path = Path::new(&req.target);
    if local_path.exists() && local_path.is_dir() {
        let req_owned = req.clone();
        return tokio::task::spawn_blocking(move || ingest_local_dir(&req_owned))
            .await
            .map_err(|e| BeastError::ExtractionFailed(format!("ingest task panicked: {e}")))?;
    }

    let slug = normalize_repo_slug(&req.target)?;
    let branch_ref = req.branch.as_deref().unwrap_or("HEAD");

    // 1. Short-TTL local archive cache.
    if let Some(cached_bytes) = read_archive_cache(&slug, branch_ref) {
        let req_owned = req.clone();
        if let Ok(digest) =
            tokio::task::spawn_blocking(move || ingest_zip_bytes(&req_owned, &cached_bytes))
                .await
                .unwrap_or_else(|e| {
                    Err(BeastError::ExtractionFailed(format!(
                        "zip ingest task panicked: {e}"
                    )))
                })
        {
            return Ok(digest);
        }
    }

    // 2. Try codeload first, then github.com archive fallback.
    let candidate_urls = github_archive_candidate_urls(&slug, branch_ref);
    let github_token = read_github_token();
    let mut last_err: Option<BeastError> = None;

    for url in &candidate_urls {
        match fetch_zip_with_retry(fetcher, url, github_token.as_deref()).await {
            Ok(bytes) => {
                write_archive_cache(&slug, branch_ref, &bytes);
                let req_owned = req.clone();
                return tokio::task::spawn_blocking(move || ingest_zip_bytes(&req_owned, &bytes))
                    .await
                    .map_err(|e| {
                        BeastError::ExtractionFailed(format!("zip ingest task panicked: {e}"))
                    })?;
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    // 3. Final fallback: shallow `git clone --depth 1`.
    let req_owned = req.clone();
    let slug_owned = slug.clone();
    let branch_owned = req.branch.clone();
    match tokio::task::spawn_blocking(move || {
        clone_and_ingest_shallow(&slug_owned, branch_owned.as_deref(), &req_owned)
    })
    .await
    {
        Ok(Ok(digest)) => Ok(digest),
        Ok(Err(clone_err)) => {
            if let Some(http_err) = last_err {
                Err(BeastError::ExtractionFailed(format!(
                    "archive download failed ({http_err}); git clone fallback failed ({clone_err})"
                )))
            } else {
                Err(clone_err)
            }
        }
        Err(join_err) => {
            if let Some(http_err) = last_err {
                Err(http_err)
            } else {
                Err(BeastError::ExtractionFailed(format!(
                    "git clone fallback task panicked: {join_err}"
                )))
            }
        }
    }
}

const ARCHIVE_CACHE_TTL_SECS: u64 = 300;
const MAX_RETRY_AFTER_SECS: u64 = 5;

fn github_archive_candidate_urls(slug: &str, branch_ref: &str) -> [String; 2] {
    [
        format!("https://codeload.github.com/{slug}/zip/{branch_ref}"),
        format!("https://github.com/{slug}/archive/{branch_ref}.zip"),
    ]
}

fn read_github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN")
        .ok()
        .or_else(|| std::env::var("GH_TOKEN").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_retry_after_secs(headers: &[(String, String)]) -> Option<u64> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
        .and_then(|(_, v)| v.trim().parse::<u64>().ok())
}

fn build_archive_fetch_request(url: &str, github_token: Option<&str>) -> FetchRequest {
    let mut headers = vec![
        (
            "Accept".to_string(),
            "application/zip, */*;q=0.8".to_string(),
        ),
        ("User-Agent".to_string(), "beast-search/0.4".to_string()),
    ];
    if let Some(token) = github_token {
        headers.push(("Authorization".to_string(), format!("Bearer {token}")));
    }
    FetchRequest {
        url: url.to_string(),
        method: HttpMethod::Get,
        allow_fallbacks: false,
        allow_binary: true,
        max_bytes: 64 * 1024 * 1024,
        headers,
        ..Default::default()
    }
}

async fn fetch_zip_with_retry(
    fetcher: &dyn Fetcher,
    url: &str,
    github_token: Option<&str>,
) -> Result<Vec<u8>> {
    let max_attempts = 2usize;
    let mut last_status = None;
    for attempt in 0..max_attempts {
        let req = build_archive_fetch_request(url, github_token);
        let resp = fetcher.fetch(req).await?;
        if resp.status < 400 {
            return Ok(resp.body.to_vec());
        }
        last_status = Some(resp.status);
        let retryable = matches!(resp.status, 429 | 502 | 503 | 504);
        if retryable && attempt + 1 < max_attempts {
            let delay_ms = parse_retry_after_secs(&resp.headers)
                .map(|s| s.min(MAX_RETRY_AFTER_SECS) * 1000)
                .unwrap_or(500);
            tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            continue;
        }
        break;
    }
    Err(BeastError::HttpStatus(last_status.unwrap_or(500)))
}

fn archive_cache_path(slug: &str, branch_ref: &str) -> std::path::PathBuf {
    // Simple deterministic FNV-1a 64-bit hash for cache filename.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in slug.bytes().chain(*b":").chain(branch_ref.bytes()) {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    std::env::temp_dir()
        .join("beast-search-git-cache")
        .join(format!("{hash:016x}.zip"))
}

fn read_archive_cache(slug: &str, branch_ref: &str) -> Option<Vec<u8>> {
    if std::env::var_os("BS_DISABLE_GIT_CACHE").is_some() {
        return None;
    }
    let path = archive_cache_path(slug, branch_ref);
    let meta = std::fs::metadata(&path).ok()?;
    let modified = meta.modified().ok()?;
    let age = std::time::SystemTime::now().duration_since(modified).ok()?;
    if age.as_secs() > ARCHIVE_CACHE_TTL_SECS {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    if bytes.starts_with(b"PK") {
        Some(bytes)
    } else {
        None
    }
}

fn write_archive_cache(slug: &str, branch_ref: &str, bytes: &[u8]) {
    if std::env::var_os("BS_DISABLE_GIT_CACHE").is_some() || !bytes.starts_with(b"PK") {
        return;
    }
    let path = archive_cache_path(slug, branch_ref);
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return;
    }
    let _ = std::fs::write(path, bytes);
}

fn clone_and_ingest_shallow(
    slug: &str,
    branch: Option<&str>,
    req: &RepoIngestRequest,
) -> Result<RepoDigest> {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_dir = std::env::temp_dir().join(format!(
        "beast-search-clone-{}-{unique}",
        std::process::id()
    ));

    let clone_url = format!("https://github.com/{slug}.git");
    let mut cmd = std::process::Command::new("git");
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .arg("clone")
        .arg("--depth")
        .arg("1");
    if let Some(br) = branch
        .map(str::trim)
        .filter(|b| !b.is_empty() && *b != "HEAD")
    {
        cmd.arg("--branch").arg(br);
    }
    cmd.arg("--").arg(&clone_url).arg(&tmp_dir);

    let output = cmd
        .output()
        .map_err(|e| BeastError::ExtractionFailed(format!("failed to spawn git: {e}")))?;
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(BeastError::ExtractionFailed(format!(
            "git clone exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }

    let mut local_req = req.clone();
    local_req.target = tmp_dir.to_string_lossy().into_owned();
    let result = ingest_local_dir(&local_req);
    let _ = std::fs::remove_dir_all(&tmp_dir);

    result.map(|mut digest| {
        digest.repository = req.target.clone();
        digest
    })
}

/// Ingests an in-memory ZIP archive (e.g., GitHub zipball) with bomb caps and `.gitignore` filters.
pub fn ingest_zip_bytes(req: &RepoIngestRequest, zip_bytes: &[u8]) -> Result<RepoDigest> {
    let cursor = Cursor::new(zip_bytes);
    let mut archive = ZipArchive::new(cursor)
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid zip archive: {e}")))?;

    let mut raw_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut gitignore_rules: Vec<String> = Vec::new();
    let mut total_read = 0usize;

    // GitHub zipballs wrap files in a single top-level directory `<owner>-<repo>-<sha>/`.
    let common_prefix = detect_zip_root_prefix(&mut archive);

    for i in 0..archive.len() {
        if raw_entries.len() >= req.limits.max_files {
            break;
        }
        let mut entry = archive
            .by_index(i)
            .map_err(|e| BeastError::ExtractionFailed(format!("zip entry error: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let Ok(name_cow) = entry.name() else {
            continue;
        };
        let raw_name = name_cow.replace('\\', "/");
        let rel_path = match &common_prefix {
            Some(prefix) => raw_name.strip_prefix(prefix).unwrap_or(&raw_name),
            None => &raw_name,
        }
        .trim_start_matches('/')
        .to_string();

        if rel_path.is_empty() {
            continue;
        }

        let declared_size = usize::try_from(entry.size()).unwrap_or(usize::MAX);
        if declared_size > req.limits.max_file_size_bytes {
            continue;
        }
        if total_read.saturating_add(declared_size) > req.limits.max_total_size_bytes {
            break;
        }

        let mut buf = Vec::with_capacity(declared_size.min(1024 * 1024));
        let mut limited = (&mut entry).take((req.limits.max_file_size_bytes + 1) as u64);
        limited
            .read_to_end(&mut buf)
            .map_err(|e| BeastError::ExtractionFailed(format!("zip read error: {e}")))?;
        if buf.len() > req.limits.max_file_size_bytes {
            continue;
        }

        total_read = total_read.saturating_add(buf.len());
        if rel_path == ".gitignore"
            && let Ok(text) = std::str::from_utf8(&buf)
        {
            gitignore_rules.extend(parse_gitignore(text));
        }
        raw_entries.push((rel_path, buf));
    }

    ingest_raw_bytes(req, raw_entries, &gitignore_rules)
}

/// Ingests a local directory tree with `.gitignore` filtering and bomb caps.
pub fn ingest_local_dir(req: &RepoIngestRequest) -> Result<RepoDigest> {
    let root = Path::new(&req.target);
    if !root.is_dir() {
        return Err(BeastError::Config(format!(
            "target is not a directory: {}",
            req.target
        )));
    }

    let mut gitignore_rules = Vec::new();
    let gitignore_path = root.join(".gitignore");
    if gitignore_path.is_file()
        && let Ok(text) = std::fs::read_to_string(&gitignore_path)
    {
        gitignore_rules.extend(parse_gitignore(&text));
    }

    let mut raw_entries = Vec::new();
    let mut total_bytes = 0usize;
    collect_dir_recursive(
        root,
        root,
        0,
        &req.limits,
        &gitignore_rules,
        &req.exclude_patterns,
        &mut total_bytes,
        &mut raw_entries,
    )?;

    ingest_raw_bytes(req, raw_entries, &gitignore_rules)
}

/// Ingests pre-loaded `(path, content)` entries into a [`RepoDigest`].
pub fn ingest_entries(req: &RepoIngestRequest, entries: &[(String, String)]) -> Result<RepoDigest> {
    let raw: Vec<(String, Vec<u8>)> = entries
        .iter()
        .map(|(p, c)| (p.clone(), c.as_bytes().to_vec()))
        .collect();
    ingest_raw_bytes(req, raw, &[])
}

fn ingest_raw_bytes(
    req: &RepoIngestRequest,
    raw_entries: Vec<(String, Vec<u8>)>,
    gitignore_rules: &[String],
) -> Result<RepoDigest> {
    let subpath_prefix = req
        .subpath
        .as_deref()
        .map(|s| s.trim_matches('/'))
        .filter(|s| !s.is_empty());

    let mut files = Vec::new();
    let mut total_bytes = 0usize;
    let mut truncated = false;

    for (path, bytes) in raw_entries {
        let norm_path = path.replace('\\', "/").trim_start_matches('/').to_string();
        if norm_path.is_empty() || is_ignored(&norm_path, gitignore_rules, &req.exclude_patterns) {
            continue;
        }
        if let Some(sub) = subpath_prefix
            && !norm_path.starts_with(sub)
        {
            continue;
        }
        let depth = norm_path.split('/').count();
        if depth > req.limits.max_directory_depth {
            continue;
        }
        if bytes.len() > req.limits.max_file_size_bytes || is_likely_binary(&norm_path, &bytes) {
            continue;
        }
        if files.len() >= req.limits.max_files
            || total_bytes.saturating_add(bytes.len()) > req.limits.max_total_size_bytes
        {
            truncated = true;
            break;
        }

        let Ok(raw_text) = String::from_utf8(bytes) else {
            continue;
        };
        let orig_bytes = raw_text.len();
        let orig_lines = raw_text.lines().count();
        let final_text = if req.compress {
            super::skeleton::skeletonize_source(&norm_path, &raw_text)
        } else {
            raw_text
        };
        let est_tokens = estimate_tokens(&final_text);
        total_bytes = total_bytes.saturating_add(orig_bytes);
        files.push(IngestedFile {
            path: norm_path,
            content: final_text,
            lines: orig_lines,
            bytes: orig_bytes,
            estimated_tokens: est_tokens,
        });
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    let files_analyzed = files.len();
    let estimated_tokens: usize = files.iter().map(|f| f.estimated_tokens).sum();

    let (summary, tree, content) = render_digest_sections(
        &req.target,
        req.branch.as_deref(),
        req.commit.as_deref(),
        req.subpath.as_deref(),
        &files,
        estimated_tokens,
    );

    Ok(RepoDigest {
        repository: req.target.clone(),
        branch: req.branch.clone(),
        commit: req.commit.clone(),
        subpath: req.subpath.clone(),
        files_analyzed,
        total_bytes,
        estimated_tokens,
        truncated,
        summary,
        tree,
        content,
        files,
    })
}

/// Renders the `summary`, `tree`, and `content` sections of a repository digest.
#[must_use]
pub fn render_digest_sections(
    repository: &str,
    branch: Option<&str>,
    commit: Option<&str>,
    subpath: Option<&str>,
    files: &[IngestedFile],
    estimated_tokens: usize,
) -> (String, String, String) {
    let mut summary_lines = vec![format!("Repository: {repository}")];
    if let Some(b) = branch
        && !matches!(b, "main" | "master")
        && !b.is_empty()
    {
        summary_lines.push(format!("Branch: {b}"));
    }
    if let Some(c) = commit
        && !c.is_empty()
    {
        summary_lines.push(format!("Commit: {c}"));
    }
    if let Some(s) = subpath
        && !s.is_empty()
    {
        summary_lines.push(format!("Subpath: {s}"));
    }
    summary_lines.push(format!("Files analyzed: {}", files.len()));
    summary_lines.push(format!(
        "Estimated tokens: {}",
        format_token_count(estimated_tokens)
    ));
    let summary = summary_lines.join("\n");

    let mut dirs = BTreeSet::new();
    let mut tree_lines = Vec::new();
    for file in files {
        let parts: Vec<&str> = file.path.split('/').collect();
        for depth in 1..parts.len() {
            let dir = parts[..depth].join("/");
            if dirs.insert(dir) {
                let indent = "  ".repeat(depth - 1);
                tree_lines.push(format!("{indent}{}/", parts[depth - 1]));
            }
        }
        let indent = "  ".repeat(parts.len().saturating_sub(1));
        tree_lines.push(format!(
            "{indent}{}",
            parts.last().copied().unwrap_or(&file.path)
        ));
    }
    let tree = tree_lines.join("\n");

    let mut content_blocks = Vec::with_capacity(files.len());
    for file in files {
        content_blocks.push(format!(
            "================================================\nFILE: {}\n================================================\n{}",
            file.path, file.content
        ));
    }
    let content = content_blocks.join("\n\n");

    (summary, tree, content)
}

#[allow(clippy::too_many_arguments)]
fn collect_dir_recursive(
    root: &Path,
    dir: &Path,
    depth: usize,
    limits: &IngestLimits,
    gitignore_rules: &[String],
    extra_excludes: &[String],
    total_bytes: &mut usize,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<()> {
    if depth > limits.max_directory_depth || out.len() >= limits.max_files {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(std::result::Result::ok)
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        if out.len() >= limits.max_files {
            break;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if is_ignored(&rel_str, gitignore_rules, extra_excludes) {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        // Skip symlinks explicitly to prevent directory loops and root escapes.
        if ft.is_symlink() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if ft.is_dir() {
            collect_dir_recursive(
                root,
                &path,
                depth + 1,
                limits,
                gitignore_rules,
                extra_excludes,
                total_bytes,
                out,
            )?;
        } else if ft.is_file() {
            let size = usize::try_from(meta.len()).unwrap_or(usize::MAX);
            if size > limits.max_file_size_bytes {
                continue;
            }
            if total_bytes.saturating_add(size) > limits.max_total_size_bytes {
                break;
            }
            if let Ok(file) = std::fs::File::open(&path) {
                use std::io::Read;
                let mut bytes = Vec::new();
                let cap = (limits.max_file_size_bytes as u64).saturating_add(1);
                if file.take(cap).read_to_end(&mut bytes).is_ok()
                    && bytes.len() <= limits.max_file_size_bytes
                    && total_bytes.saturating_add(bytes.len()) <= limits.max_total_size_bytes
                {
                    *total_bytes = total_bytes.saturating_add(bytes.len());
                    out.push((rel_str, bytes));
                }
            }
        }
    }
    Ok(())
}

fn detect_zip_root_prefix(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Option<String> {
    let mut first_root: Option<String> = None;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let Ok(name_cow) = entry.name() else {
            continue;
        };
        let name = name_cow.replace('\\', "/");
        let (root, rest) = name.split_once('/')?;
        if rest.is_empty() && !entry.is_dir() {
            return None;
        }
        match &first_root {
            None => first_root = Some(format!("{root}/")),
            Some(existing) if existing.trim_end_matches('/') != root => return None,
            Some(_) => {}
        }
    }
    first_root
}

fn parse_gitignore(content: &str) -> Vec<String> {
    content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .map(|l| l.trim_start_matches("./").to_string())
        .collect()
}

fn is_ignored(path: &str, gitignore_rules: &[String], extra_excludes: &[String]) -> bool {
    for segment in path.split('/') {
        if DEFAULT_IGNORED_DIRS.contains(&segment) {
            return true;
        }
    }
    for rule in gitignore_rules.iter().chain(extra_excludes.iter()) {
        let clean = rule.trim_matches('/');
        if clean.is_empty() {
            continue;
        }
        if let Some(ext) = clean.strip_prefix("*.") {
            if path.ends_with(&format!(".{ext}")) {
                return true;
            }
        } else if path == clean
            || path.starts_with(&format!("{clean}/"))
            || path.split('/').any(|seg| seg == clean)
        {
            return true;
        }
    }
    false
}

fn is_likely_binary(path: &str, bytes: &[u8]) -> bool {
    if let Some(ext) = path.rsplit('.').next()
        && DEFAULT_BINARY_EXTS.contains(&ext.to_ascii_lowercase().as_str())
    {
        return true;
    }
    bytes.iter().take(4096).any(|&b| b == 0)
}

fn normalize_repo_slug(target: &str) -> Result<String> {
    let trimmed = target.trim().trim_end_matches('/');
    let stripped = trimmed
        .strip_prefix("https://github.com/")
        .or_else(|| trimmed.strip_prefix("http://github.com/"))
        .unwrap_or(trimmed)
        .trim_end_matches(".git");
    let parts: Vec<&str> = stripped.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 && is_safe_git_segment(parts[0]) && is_safe_git_segment(parts[1]) {
        Ok(format!("{}/{}", parts[0], parts[1]))
    } else {
        Err(BeastError::Config(format!(
            "expected GitHub slug `owner/repo` or local directory, got: {target}"
        )))
    }
}

fn is_safe_git_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Builds a GitHub plain-text `.diff` or `.patch` URL for a pull request.
#[must_use]
pub fn github_pr_diff_url(slug: &str, pr_number: u64, patch: bool) -> Option<String> {
    let clean = normalize_repo_slug(slug).ok()?;
    if pr_number == 0 {
        return None;
    }
    let ext = if patch { "patch" } else { "diff" };
    Some(format!("https://github.com/{clean}/pull/{pr_number}.{ext}"))
}

/// Builds a GitHub compare URL supporting cross-fork refs (`foreign:branch...own`)
/// and date refs (`main@{2026-01-01}...main`), optionally requesting `.diff`/`.patch`
/// and ignoring whitespace (`?w=1`) or setting tab width (`?ts=N`).
#[must_use]
pub fn github_compare_url(
    slug: &str,
    base: &str,
    head: &str,
    ext: Option<&str>,
    ignore_whitespace: bool,
    tab_size: Option<u8>,
) -> Option<String> {
    let clean = normalize_repo_slug(slug).ok()?;
    let b = base.trim();
    let h = head.trim();
    if b.is_empty() || h.is_empty() || b.contains("..") || h.contains("..") {
        return None;
    }
    let suffix = match ext.map(str::trim) {
        Some("diff") => ".diff",
        Some("patch") => ".patch",
        _ => "",
    };
    let mut url = format!("https://github.com/{clean}/compare/{b}...{h}{suffix}");
    let mut params = Vec::new();
    if ignore_whitespace {
        params.push("w=1".to_string());
    }
    if let Some(ts) = tab_size.filter(|&t| (1..=16).contains(&t)) {
        params.push(format!("ts={ts}"));
    }
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }
    Some(url)
}

/// Builds a GitHub commit-history URL for a branch optionally filtered by author.
#[must_use]
pub fn github_commits_url(slug: &str, branch: &str, author: Option<&str>) -> Option<String> {
    let clean = normalize_repo_slug(slug).ok()?;
    let br = branch.trim();
    if br.is_empty() || br.contains("..") {
        return None;
    }
    let enc_branch: String = url::form_urlencoded::byte_serialize(br.as_bytes()).collect();
    let mut url = format!("https://github.com/{clean}/commits/{enc_branch}");
    if let Some(a) = author.map(str::trim).filter(|s| !s.is_empty()) {
        let enc_author: String = url::form_urlencoded::byte_serialize(a.as_bytes()).collect();
        url.push_str("?author=");
        url.push_str(&enc_author);
    }
    Some(url)
}

#[cfg(test)]
mod git_url_tests {
    use super::*;

    #[test]
    fn builds_diff_patch_compare_and_commits_urls_safely() {
        assert_eq!(
            github_pr_diff_url("owner/repo", 42, false).as_deref(),
            Some("https://github.com/owner/repo/pull/42.diff")
        );
        assert_eq!(
            github_pr_diff_url("https://github.com/owner/repo.git", 7, true).as_deref(),
            Some("https://github.com/owner/repo/pull/7.patch")
        );
        assert_eq!(github_pr_diff_url("../evil", 1, false), None);
        assert_eq!(
            github_compare_url(
                "owner/repo",
                "main@{2026-01-01}",
                "fork:feat",
                Some("diff"),
                true,
                Some(4)
            )
            .as_deref(),
            Some(
                "https://github.com/owner/repo/compare/main@{2026-01-01}...fork:feat.diff?w=1&ts=4"
            )
        );
        assert_eq!(
            github_commits_url("owner/repo", "main", Some("alice")).as_deref(),
            Some("https://github.com/owner/repo/commits/main?author=alice")
        );
    }

    #[test]
    fn builds_codeload_and_archive_fallback_urls_and_parses_retry_after() {
        let urls = github_archive_candidate_urls("octocat/hello-world", "main");
        assert_eq!(
            urls[0],
            "https://codeload.github.com/octocat/hello-world/zip/main"
        );
        assert_eq!(
            urls[1],
            "https://github.com/octocat/hello-world/archive/main.zip"
        );

        let headers = vec![("Retry-After".to_string(), "3".to_string())];
        assert_eq!(parse_retry_after_secs(&headers), Some(3));
        assert_eq!(parse_retry_after_secs(&[]), None);

        let req_with_tok = build_archive_fetch_request(&urls[0], Some("ghp_test"));
        assert!(
            req_with_tok
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Bearer ghp_test")
        );
        assert!(!req_with_tok.allow_fallbacks);
    }
}
