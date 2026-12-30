#![forbid(unsafe_code)]
//! Offline tests for native IDE hooks (`bs_cli::hook`) and Clack-style TUI helpers (`bs_cli::tui`).

use bs_cli::hook::{POST_TOOL_LARGE_OUTPUT_BYTES, run_hook};
use bs_cli::tui::{
    ASCII_GLYPHS, RUST_GOLD, RUST_OCHRE, RUST_PRIMARY, RUST_SAGE, UNICODE_GLYPHS,
    format_rail_intro_with_style, format_rail_line_with_style, format_rail_outro_with_style,
    format_rail_step_with_style, glyphs,
};
use serde_json::Value;

#[test]
fn session_start_supports_all_ides_and_stays_compact() {
    let ides = [
        "antigravity",
        "claude-code",
        "cursor",
        "codex",
        "gemini",
        "opencode",
        "auto",
    ];
    for ide in ides {
        for event in ["session-start", "SessionStart"] {
            let out = run_hook(event, ide, "{}");
            let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
            let ctx = match ide {
                "cursor" => parsed["additional_context"].as_str(),
                "opencode" => parsed["additionalContext"].as_str(),
                _ => {
                    assert_eq!(
                        parsed["hookSpecificOutput"]["hookEventName"],
                        "SessionStart"
                    );
                    parsed["hookSpecificOutput"]["additionalContext"].as_str()
                }
            }
            .expect("context string present");
            assert!(ctx.contains("bs"), "expected bs mention in {ctx}");
            assert!(
                ctx.len() <= 260,
                "expected compact ~25-40 token context, got {} bytes",
                ctx.len()
            );
        }
    }
}

#[test]
fn session_start_allows_empty_stdin_for_auto_ide() {
    let out = run_hook("session-start", "auto", "");
    let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(
        parsed["hookSpecificOutput"]["hookEventName"],
        "SessionStart"
    );
}

#[test]
fn pre_tool_use_nudges_raw_http_on_public_urls_non_blocking() {
    let commands = [
        "curl https://example.com/data.json",
        "wget http://docs.rs/serde/latest",
        "Invoke-WebRequest https://api.github.com/repos/foo/bar",
        "FOO=1 curl -sS https://example.org",
    ];
    for cmd in commands {
        let payload = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": { "command": cmd }
        })
        .to_string();
        let out = run_hook("pre-tool-use", "claude-code", &payload);
        let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
        let hso = &parsed["hookSpecificOutput"];
        assert_eq!(hso["hookEventName"], "PreToolUse");
        assert!(hso.get("permissionDecision").is_none());
        let ctx = hso["additionalContext"].as_str().expect("nudge present");
        assert!(ctx.contains("bs fetch"));
    }

    // Cursor auto-detection emits cursor shape without blocking permission.
    let cursor_payload = serde_json::json!({
        "cursor_version": "1.0",
        "command": "curl https://example.com"
    })
    .to_string();
    let cursor_out = run_hook("PreToolUse", "auto", &cursor_payload);
    let parsed: Value = serde_json::from_str(&cursor_out).expect("valid JSON");
    assert!(parsed["additional_context"].as_str().is_some());
    assert!(parsed.get("permission").is_none());
}

#[test]
fn pre_tool_use_ignores_private_hosts_and_safe_commands() {
    let commands = [
        "curl http://localhost:8080/health",
        "curl http://127.0.0.1:3000/api",
        "curl http://[::1]:4000/ping",
        "curl http://192.168.1.10/status",
        "curl http://10.0.0.5/internal",
        "curl http://172.16.0.1/metrics",
        "curl http://service.local/ready",
        "curl http://metadata.google.internal/computeMetadata/v1/",
        "bs fetch https://example.com --text-only",
        "echo https://example.com",
    ];
    for cmd in commands {
        let payload = serde_json::json!({
            "tool_input": { "command": cmd }
        })
        .to_string();
        assert_eq!(
            run_hook("pre-tool-use", "auto", &payload),
            "{}",
            "unexpected nudge for: {cmd}"
        );
    }
}

#[test]
fn post_tool_use_hints_only_past_32kib() {
    let at_limit = serde_json::json!({
        "tool_response": "a".repeat(POST_TOOL_LARGE_OUTPUT_BYTES)
    })
    .to_string();
    assert_eq!(run_hook("post-tool-use", "claude-code", &at_limit), "{}");

    let over_limit = serde_json::json!({
        "tool_response": "a".repeat(POST_TOOL_LARGE_OUTPUT_BYTES + 1)
    })
    .to_string();
    let out = run_hook("PostToolUse", "claude-code", &over_limit);
    let parsed: Value = serde_json::from_str(&out).expect("valid JSON");
    let ctx = parsed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .expect("hint present");
    assert!(ctx.contains("budget_tokens"));
    assert!(ctx.contains("extract"));
    assert!(!ctx.contains('\n'));
}

#[test]
fn stop_malformed_and_unknown_inputs_fail_open() {
    assert_eq!(run_hook("stop", "auto", "{}"), "{}");
    assert_eq!(run_hook("Stop", "claude-code", "{}"), "{}");
    assert_eq!(run_hook("session-start", "auto", "{not json"), "{}");
    assert_eq!(run_hook("pre-tool-use", "auto", "[1,2,3]"), "{}");
    assert_eq!(run_hook("unknown-event", "auto", "{}"), "{}");
    assert_eq!(run_hook("session-start", "unknown-ide", "{}"), "{}");
}

#[test]
fn clack_rails_render_unicode_and_rusty_theme() {
    assert_eq!(RUST_OCHRE, RUST_GOLD);
    assert!(RUST_PRIMARY.contains("199;77;51"));
    assert!(RUST_OCHRE.contains("199;150;77"));
    assert!(RUST_SAGE.contains("131;151;148"));

    let g = glyphs(false);
    assert_eq!(g, UNICODE_GLYPHS);
    assert_eq!(g.rail, "│");
    assert_eq!(g.diamond_open, "◇");
    assert_eq!(g.diamond_filled, "◆");
    assert_eq!(g.corner, "└");

    let intro = format_rail_intro_with_style("Beast Search", true, false);
    let step = format_rail_step_with_style("Clients", true, false);
    let line = format_rail_line_with_style("antigravity", true, false);
    let outro = format_rail_outro_with_style("Done", true, false);

    assert!(intro.contains('◆') && intro.contains("199;77;51") && intro.contains("199;150;77"));
    assert!(step.contains('◇') && step.contains("199;150;77"));
    assert!(line.contains('│') && line.contains("131;151;148"));
    assert!(outro.contains('└') && outro.contains("131;151;148"));
}

#[test]
fn clack_rails_ascii_fallback_omits_ansi_and_unicode() {
    let g = glyphs(true);
    assert_eq!(g, ASCII_GLYPHS);
    assert_eq!(g.rail, "|");
    assert_eq!(g.diamond_open, "o");
    assert_eq!(g.diamond_filled, "*");
    assert_eq!(g.corner, "\\");

    let lines = [
        format_rail_intro_with_style("Beast Search", false, true),
        format_rail_step_with_style("Clients", false, true),
        format_rail_line_with_style("antigravity", false, true),
        format_rail_outro_with_style("Done", false, true),
    ];
    for line in &lines {
        assert!(!line.contains("\x1b["), "unexpected ANSI in: {line}");
        assert!(!line.contains('│'));
        assert!(!line.contains('◇'));
        assert!(!line.contains('◆'));
        assert!(!line.contains('└'));
    }
    assert!(lines[0].starts_with("*  Beast Search"));
    assert!(lines[1].starts_with("o  Clients"));
    assert!(lines[2].starts_with("|  antigravity"));
    assert!(lines[3].starts_with("\\  Done"));
}
