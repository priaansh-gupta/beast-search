#![forbid(unsafe_code)]
//! Runtime loader for external zero-key ATS board catalogs (`boards.csv`, `boards.json`).
//!
//! Designed to stream/parse the `31,685+` public ATS board directory format
//! (`ats,slug,company_name,open_jobs,board_url,api_url`) and crawler JSON catalogs
//! (`{"boards":[{"ats","slug","seen"}]}`) at runtime without bloating the compiled binary.

use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{JobError, JobResult};

/// Maximum runtime `boards.csv` / `boards.json` payload size (32 MiB).
pub const MAX_BOARDS_CSV_BYTES: usize = 32 * 1024 * 1024;
/// Maximum number of board rows loaded into memory from a runtime catalog.
pub const MAX_BOARDS_COUNT: usize = 100_000;

/// Single runtime ATS board catalog entry loaded from CSV or JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeBoardEntry {
    /// Canonical lowercase ATS platform identifier (e.g. `"greenhouse"`, `"bamboohr"`, `"pinpoint"`).
    pub ats: String,
    /// Company board slug / subdomain identifier.
    pub slug: String,
    /// Display name of the employer.
    pub company_name: String,
    /// Last-reported open job count (`0` when unknown).
    pub open_jobs: u64,
    /// Public careers board URL (`http://` or `https://`).
    pub board_url: String,
    /// Public zero-key API endpoint URL (`http://` or `https://`, or empty when not provided).
    pub api_url: String,
}

fn is_http_url(raw: &str) -> bool {
    raw.starts_with("https://") || raw.starts_with("http://")
}

/// RFC 4180 quote-aware CSV field splitter for a single line.
fn split_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::with_capacity(6);
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' if cur.is_empty() => {
                in_quotes = true;
            }
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

/// Parses a runtime `boards.csv` catalog (`ats,slug,company_name,open_jobs,board_url,api_url`).
pub fn parse_boards_csv(csv: &str) -> JobResult<Vec<RuntimeBoardEntry>> {
    if csv.len() > MAX_BOARDS_CSV_BYTES {
        return Err(JobError::Registry(format!(
            "boards CSV exceeds limit ({} > {} bytes)",
            csv.len(),
            MAX_BOARDS_CSV_BYTES
        )));
    }

    let mut out = Vec::new();
    let mut saw_header = false;
    for raw_line in csv.lines() {
        let line = raw_line.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let cols = split_csv_row(line);
        if !saw_header {
            saw_header = true;
            if cols.first().is_some_and(|c| c.eq_ignore_ascii_case("ats"))
                && cols.get(1).is_some_and(|c| c.eq_ignore_ascii_case("slug"))
            {
                continue;
            }
        }
        if cols.len() < 5 {
            continue;
        }
        let ats = cols[0].to_ascii_lowercase();
        let slug = cols[1].clone();
        if ats.is_empty() || slug.is_empty() {
            continue;
        }
        let company_name = if cols[2].is_empty() {
            slug.clone()
        } else {
            cols[2].clone()
        };
        let open_jobs = cols[3].parse::<u64>().unwrap_or(0);
        let board_url = cols[4].clone();
        let api_url = cols.get(5).cloned().unwrap_or_default();
        if !is_http_url(&board_url) {
            continue;
        }
        if !api_url.is_empty() && !is_http_url(&api_url) {
            continue;
        }
        if out.len() >= MAX_BOARDS_COUNT {
            break;
        }
        out.push(RuntimeBoardEntry {
            ats,
            slug,
            company_name,
            open_jobs,
            board_url,
            api_url,
        });
    }
    Ok(out)
}

/// Parses a crawler `boards.json` catalog (`{"boards":[{"ats":"...","slug":"..."}]}`).
pub fn parse_crawler_boards_json(json: &str) -> JobResult<Vec<RuntimeBoardEntry>> {
    if json.len() > MAX_BOARDS_CSV_BYTES {
        return Err(JobError::Registry(format!(
            "boards JSON exceeds limit ({} > {} bytes)",
            json.len(),
            MAX_BOARDS_CSV_BYTES
        )));
    }
    let val: Value = serde_json::from_str(json).map_err(|e| JobError::Registry(e.to_string()))?;
    let items = val
        .get("boards")
        .and_then(Value::as_array)
        .or_else(|| val.as_array())
        .ok_or_else(|| JobError::Registry("expected JSON array or {boards: [...]}".to_string()))?;

    let mut out = Vec::with_capacity(items.len().min(MAX_BOARDS_COUNT));
    for item in items {
        if out.len() >= MAX_BOARDS_COUNT {
            break;
        }
        let Some(ats) = item
            .get("ats")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(slug) = item
            .get("slug")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let company_name = item
            .get("company_name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(slug)
            .to_string();
        let board_url = item
            .get("board_url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| is_http_url(s))
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| default_board_url(&ats, slug));
        let api_url = item
            .get("api_url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| is_http_url(s))
            .map(ToOwned::to_owned)
            .unwrap_or_default();
        let open_jobs = item.get("open_jobs").and_then(Value::as_u64).unwrap_or(0);
        out.push(RuntimeBoardEntry {
            ats,
            slug: slug.to_string(),
            company_name,
            open_jobs,
            board_url,
            api_url,
        });
    }
    Ok(out)
}

fn default_board_url(ats: &str, slug: &str) -> String {
    match ats {
        "greenhouse" => format!("https://boards.greenhouse.io/{slug}"),
        "lever" => format!("https://jobs.lever.co/{slug}"),
        "ashby" => format!("https://jobs.ashbyhq.com/{slug}"),
        "workable" => format!("https://apply.workable.com/{slug}"),
        "smartrecruiters" => format!("https://jobs.smartrecruiters.com/{slug}"),
        "recruitee" => format!("https://{slug}.recruitee.com"),
        "bamboohr" => format!("https://{slug}.bamboohr.com/careers"),
        "pinpoint" => format!("https://{slug}.pinpointhq.com"),
        "join" => format!("https://join.com/companies/{slug}"),
        "personio" => format!("https://{slug}.jobs.personio.de"),
        "teamtailor" => format!("https://{slug}.teamtailor.com"),
        "breezy" => format!("https://{slug}.breezy.hr"),
        _ => String::new(),
    }
}

/// Removes boards listed in a `gone.json` tombstone map/array from `entries`.
#[must_use]
pub fn prune_gone_boards(
    entries: Vec<RuntimeBoardEntry>,
    gone_json: &str,
) -> Vec<RuntimeBoardEntry> {
    let Ok(val) = serde_json::from_str::<Value>(gone_json) else {
        return entries;
    };
    let mut gone: HashSet<(String, String)> = HashSet::new();
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                if let Some((ats, slug)) = k.split_once(':') {
                    gone.insert((ats.to_ascii_lowercase(), slug.to_ascii_lowercase()));
                } else if let Some(arr) = v.as_array() {
                    let ats = k.to_ascii_lowercase();
                    for s in arr.iter().filter_map(Value::as_str) {
                        gone.insert((ats.clone(), s.to_ascii_lowercase()));
                    }
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                if let (Some(ats), Some(slug)) = (
                    item.get("ats").and_then(Value::as_str),
                    item.get("slug").and_then(Value::as_str),
                ) {
                    gone.insert((ats.to_ascii_lowercase(), slug.to_ascii_lowercase()));
                }
            }
        }
        _ => {}
    }
    if gone.is_empty() {
        return entries;
    }
    entries
        .into_iter()
        .filter(|e| !gone.contains(&(e.ats.to_ascii_lowercase(), e.slug.to_ascii_lowercase())))
        .collect()
}

/// Loads a runtime `boards.csv` file from disk, enforcing [`MAX_BOARDS_CSV_BYTES`].
pub fn load_boards_csv_file(path: &Path) -> JobResult<Vec<RuntimeBoardEntry>> {
    let meta = std::fs::metadata(path).map_err(|e| JobError::Registry(e.to_string()))?;
    if meta.len() > MAX_BOARDS_CSV_BYTES as u64 {
        return Err(JobError::Registry(format!(
            "boards CSV file exceeds limit ({} > {} bytes)",
            meta.len(),
            MAX_BOARDS_CSV_BYTES
        )));
    }
    let raw = std::fs::read_to_string(path).map_err(|e| JobError::Registry(e.to_string()))?;
    parse_boards_csv(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_boards_csv_with_quotes_and_rejects_bad_urls() {
        let csv = "\
ats,slug,company_name,open_jobs,board_url,api_url
greenhouse,acme,\"Acme, Inc.\",42,https://boards.greenhouse.io/acme,https://boards-api.greenhouse.io/v1/boards/acme/jobs
bamboohr,beta,Beta Corp,12,https://beta.bamboohr.com/careers,https://beta.bamboohr.com/careers/list
pinpoint,gamma,Gamma Ltd,5,javascript:alert(1),https://gamma.pinpointhq.com/jobs.json
";
        let entries = parse_boards_csv(csv).expect("csv parse");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].company_name, "Acme, Inc.");
        assert_eq!(entries[0].open_jobs, 42);
        assert_eq!(entries[1].ats, "bamboohr");
    }

    #[test]
    fn parses_crawler_boards_json_and_prunes_gone() {
        let json = r#"{"built":"2026-12-02","boards":[
            {"ats":"greenhouse","slug":"cloudflare","seen":"2026-12-29"},
            {"ats":"workable","slug":"dead-co","seen":"2026-12-01"}
        ]}"#;
        let entries = parse_crawler_boards_json(json).expect("json parse");
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].board_url,
            "https://boards.greenhouse.io/cloudflare"
        );

        let pruned = prune_gone_boards(entries, r#"{"workable":["dead-co"]}"#);
        assert_eq!(pruned.len(), 1);
        assert_eq!(pruned[0].slug, "cloudflare");
    }
}
