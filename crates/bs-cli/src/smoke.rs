#![forbid(unsafe_code)]
//! Live-trial smoke harness (`bs bench --smoke`) executing CLI subcommands
//! against real endpoints and reporting a PASS / WARN / FAIL table.

use std::process::Command;
use std::time::Instant;

use bs_core::error::{BeastError, Result};
use serde::Serialize;

/// Outcome status for a single live smoke probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SmokeStatus {
    /// Exited 0 with non-empty stdout and no fatal errors.
    Pass,
    /// Exited 0 with explicit warning diagnostic (e.g., auth wall or fallback).
    Warn,
    /// Non-zero exit code or silent empty stdout with exit code 0.
    Fail,
}

/// Result row for one CLI smoke test case.
#[derive(Debug, Clone, Serialize)]
pub struct SmokeRow {
    /// Subcommand label.
    pub command: String,
    /// Whether this command is a zero-auth core check.
    pub core: bool,
    /// PASS / WARN / FAIL outcome.
    pub status: SmokeStatus,
    /// Wall-clock latency in milliseconds.
    pub elapsed_ms: u64,
    /// Output line count.
    pub lines: usize,
    /// Short diagnostic note.
    pub note: String,
}

/// Summary report emitted by `bs bench --smoke`.
#[derive(Debug, Clone, Serialize)]
pub struct SmokeReport {
    /// Per-command results.
    pub rows: Vec<SmokeRow>,
    /// Total passed.
    pub passed: usize,
    /// Total warnings.
    pub warned: usize,
    /// Total failed.
    pub failed: usize,
}

fn default_cases() -> Vec<(&'static str, bool, Vec<&'static str>)> {
    vec![
        ("search", true, vec!["search", "rust lang", "--limit", "3"]),
        ("fetch", true, vec!["fetch", "https://example.com"]),
        ("news", true, vec!["news", "rust", "--limit", "3"]),
        ("reddit", false, vec!["reddit", "rust", "--limit", "3"]),
        (
            "youtube",
            true,
            vec!["youtube", "rust lang", "--limit", "3"],
        ),
        (
            "papers",
            true,
            vec!["papers", "transformer", "--limit", "3"],
        ),
        ("media", true, vec!["media", "ocean", "--limit", "3"]),
        ("startups", true, vec!["startups", "ai", "--limit", "3"]),
        ("maps", true, vec!["maps", "San Francisco", "--limit", "3"]),
        ("audit", true, vec!["audit", "https://example.com"]),
        ("design", true, vec!["design", "https://example.com"]),
        ("local", false, vec!["local", "cargo", "--limit", "3"]),
        (
            "doomscroll",
            false,
            vec!["doomscroll", "rust", "--limit", "5"],
        ),
        (
            "intent",
            false,
            vec!["intent", "postgres", "--days", "90", "--limit", "5"],
        ),
        ("x", false, vec!["x", "rustlang", "--limit", "3"]),
        ("linkedin", false, vec!["linkedin", "rust", "--limit", "3"]),
        ("insta", false, vec!["insta", "rust", "--limit", "3"]),
        ("tiktok", false, vec!["tiktok", "rust", "--limit", "3"]),
        (
            "jobs",
            true,
            vec!["jobs", "rust", "--feeds-only", "--limit", "3"],
        ),
        (
            "research",
            true,
            vec!["research", "rust async", "--budget-tokens", "1200"],
        ),
        (
            "docs",
            true,
            vec!["docs", "tokio", "--query", "spawn", "--limit", "2"],
        ),
        ("dataset", true, vec!["dataset", "climate", "--limit", "2"]),
        ("pkg", true, vec!["pkg", "serde", "--ecosystem", "crates"]),
        ("osint", true, vec!["osint", "example.com", "--tech"]),
    ]
}

/// Runs the live CLI smoke matrix against the current `bs` executable.
pub async fn run_smoke(limit: Option<usize>, as_json: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    let mut cases = default_cases();
    if let Some(cap) = limit {
        cases.truncate(cap);
    }

    let report = tokio::task::spawn_blocking(move || execute_cases(&exe, &cases))
        .await
        .map_err(|e| BeastError::ExtractionFailed(format!("smoke runner panicked: {e}")))?;

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        println!(
            "{:<12} {:<6} {:>7} {:>6}  NOTE",
            "COMMAND", "STATUS", "MS", "LINES"
        );
        for row in &report.rows {
            let st = match row.status {
                SmokeStatus::Pass => "PASS",
                SmokeStatus::Warn => "WARN",
                SmokeStatus::Fail => "FAIL",
            };
            println!(
                "{:<12} {:<6} {:>7} {:>6}  {}",
                row.command, st, row.elapsed_ms, row.lines, row.note
            );
        }
        println!(
            "\nSummary: {} PASS, {} WARN, {} FAIL",
            report.passed, report.warned, report.failed
        );
    }

    let core_failed = report
        .rows
        .iter()
        .any(|r| r.core && r.status == SmokeStatus::Fail);
    if core_failed {
        return Err(BeastError::ExtractionFailed(
            "one or more core zero-auth smoke checks failed".to_string(),
        ));
    }
    Ok(())
}

fn execute_cases(exe: &std::path::Path, cases: &[(&str, bool, Vec<&str>)]) -> SmokeReport {
    let mut rows = Vec::with_capacity(cases.len());
    let mut passed = 0usize;
    let mut warned = 0usize;
    let mut failed = 0usize;

    for (name, core, args) in cases {
        let started = Instant::now();
        let output = Command::new(exe).args(args).output();
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

        let row = match output {
            Err(e) => SmokeRow {
                command: (*name).to_string(),
                core: *core,
                status: SmokeStatus::Fail,
                elapsed_ms,
                lines: 0,
                note: format!("spawn error: {e}"),
            },
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                let trimmed_out = stdout.trim();
                let trimmed_err = stderr.trim();
                let lines = trimmed_out.lines().count();
                let has_warn = trimmed_out.contains("warn [") || trimmed_err.contains("warn [");

                if !out.status.success() {
                    SmokeRow {
                        command: (*name).to_string(),
                        core: *core,
                        status: SmokeStatus::Fail,
                        elapsed_ms,
                        lines,
                        note: first_line(trimmed_err)
                            .unwrap_or_else(|| format!("exit {:?}", out.status.code())),
                    }
                } else if trimmed_out.is_empty() && trimmed_err.is_empty() {
                    SmokeRow {
                        command: (*name).to_string(),
                        core: *core,
                        status: SmokeStatus::Fail,
                        elapsed_ms,
                        lines: 0,
                        note: "silent empty output with RC=0".to_string(),
                    }
                } else if has_warn {
                    SmokeRow {
                        command: (*name).to_string(),
                        core: *core,
                        status: SmokeStatus::Warn,
                        elapsed_ms,
                        lines,
                        note: first_line(trimmed_err)
                            .or_else(|| first_line(trimmed_out))
                            .unwrap_or_default(),
                    }
                } else {
                    SmokeRow {
                        command: (*name).to_string(),
                        core: *core,
                        status: SmokeStatus::Pass,
                        elapsed_ms,
                        lines,
                        note: "ok".to_string(),
                    }
                }
            }
        };

        match row.status {
            SmokeStatus::Pass => passed += 1,
            SmokeStatus::Warn => warned += 1,
            SmokeStatus::Fail => failed += 1,
        }
        rows.push(row);
    }

    SmokeReport {
        rows,
        passed,
        warned,
        failed,
    }
}

fn first_line(text: &str) -> Option<String> {
    let line = text.lines().find(|l| !l.trim().is_empty())?.trim();
    if line.chars().count() > 72 {
        Some(format!("{}...", line.chars().take(72).collect::<String>()))
    } else {
        Some(line.to_string())
    }
}
