#![forbid(unsafe_code)]
//! Native, zero-network, fail-open lifecycle hook handlers for AI coding IDEs.
//!
//! Reads a JSON payload from stdin, emits a JSON directive on stdout, and always
//! exits with status `0` (returning `"{}"` on malformed stdin, unknown event, or
//! unknown IDE). Never accepts tool payloads on `argv`.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Value, json};

/// Byte threshold above which `post-tool-use` emits a compaction hint (32 KiB).
pub const POST_TOOL_LARGE_OUTPUT_BYTES: usize = 32 * 1024;

/// Defensive cap when reading hook payloads from stdin (4 MiB).
const MAX_STDIN_BYTES: u64 = 4 * 1024 * 1024;

/// Compact `SessionStart` context injection (~33 tokens).
const SESSION_START_CONTEXT: &str = "Beast Search (bs): route web search/fetch/research to bs_run or bs <cmd> --json. Batch independent lookups in one DAG; default text_only:true, budget_tokens, wrap_untrusted:true.";

/// Non-blocking `PreToolUse` nudge when raw HTTP CLI tools target a public URL.
const PRE_TOOL_USE_NUDGE: &str = "Tip: prefer `bs fetch <url> --text-only` or `bs_run` over raw HTTP tools for cleaner markdown, token budgeting, and SSRF protection.";

/// One-line `PostToolUse` hint when tool output exceeds 32 KiB.
const POST_TOOL_USE_HINT: &str = "Output exceeded 32 KiB; pass budget_tokens or extract on the next bs_run/bs fetch call to keep context compact.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HookEvent {
    SessionStart,
    PreToolUse,
    PostToolUse,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdeAdapter {
    Antigravity,
    ClaudeCode,
    Cursor,
    Codex,
    Gemini,
    OpenCode,
    Auto,
}

impl HookEvent {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "session-start" | "sessionstart" | "session_start" => Some(Self::SessionStart),
            "pre-tool-use" | "pretooluse" | "pre_tool_use" => Some(Self::PreToolUse),
            "post-tool-use" | "posttooluse" | "post_tool_use" => Some(Self::PostToolUse),
            "stop" => Some(Self::Stop),
            _ => None,
        }
    }

    fn hook_event_name(self) -> &'static str {
        match self {
            Self::SessionStart => "SessionStart",
            Self::PreToolUse => "PreToolUse",
            Self::PostToolUse => "PostToolUse",
            Self::Stop => "Stop",
        }
    }
}

impl IdeAdapter {
    fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "antigravity" => Some(Self::Antigravity),
            "claude-code" | "claudecode" | "claude_code" => Some(Self::ClaudeCode),
            "cursor" => Some(Self::Cursor),
            "codex" => Some(Self::Codex),
            "gemini" => Some(Self::Gemini),
            "opencode" => Some(Self::OpenCode),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }

    fn resolve_auto(self, payload: &Value) -> Self {
        let is_opencode_env =
            std::env::var_os("OPENCODE").is_some() || std::env::var_os("OPENCODE_CLIENT").is_some();
        self.resolve_auto_with_env(payload, is_opencode_env)
    }

    fn resolve_auto_with_env(self, payload: &Value, is_opencode_env: bool) -> Self {
        if self != Self::Auto {
            return self;
        }
        if is_opencode_env {
            return Self::OpenCode;
        }
        let Some(obj) = payload.as_object() else {
            return Self::ClaudeCode;
        };
        if obj.contains_key("opencode_version")
            || obj.contains_key("opencode")
            || obj
                .get("client")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("opencode"))
            || (obj.contains_key("sessionID") && obj.contains_key("messageID"))
        {
            Self::OpenCode
        } else if obj.contains_key("cursor_version")
            || obj.contains_key("workspace_roots")
            || (obj.contains_key("conversation_id") && obj.contains_key("generation_id"))
        {
            Self::Cursor
        } else {
            Self::ClaudeCode
        }
    }
}

/// Executes a hook event against a JSON payload string and returns a JSON response.
///
/// Always fails open by returning `"{}"` on malformed JSON, non-object JSON,
/// unknown event, unknown IDE, or when no hint applies.
#[must_use]
pub fn run_hook(event: &str, ide: &str, stdin_json: &str) -> String {
    let (Some(hook_event), Some(ide_adapter)) = (HookEvent::parse(event), IdeAdapter::parse(ide))
    else {
        return "{}".to_string();
    };

    let trimmed = stdin_json.trim();
    let payload: Value = if trimmed.is_empty() {
        if hook_event == HookEvent::SessionStart {
            Value::Object(serde_json::Map::new())
        } else {
            return "{}".to_string();
        }
    } else {
        match serde_json::from_str::<Value>(trimmed) {
            Ok(v) if v.is_object() => v,
            _ => return "{}".to_string(),
        }
    };

    let resolved_ide = ide_adapter.resolve_auto(&payload);

    let message = match hook_event {
        HookEvent::SessionStart => Some(SESSION_START_CONTEXT),
        HookEvent::PreToolUse => extract_command(&payload)
            .filter(|cmd| command_uses_raw_http_on_public_url(cmd))
            .map(|_| PRE_TOOL_USE_NUDGE),
        HookEvent::PostToolUse => {
            if estimate_output_bytes(&payload) > POST_TOOL_LARGE_OUTPUT_BYTES {
                Some(POST_TOOL_USE_HINT)
            } else {
                None
            }
        }
        HookEvent::Stop => None,
    };

    let Some(context) = message else {
        return "{}".to_string();
    };

    format_response(resolved_ide, hook_event, context)
}

/// Returns a fail-open process exit code (`0`).
///
/// Uses Rust `1.101.0` `std::os::windows::process::ExitCodeExt::from_raw(0)` on Windows.
pub fn fail_open_exit_code() -> ExitCode {
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitCodeExt;
        ExitCode::from_raw(0)
    }
    #[cfg(not(windows))]
    {
        ExitCode::SUCCESS
    }
}

/// Returns `true` when the `CI` environment variable signals a CI runner.
#[must_use]
pub fn is_ci_env() -> bool {
    std::env::var_os("CI").is_some_and(|v| {
        let s = v.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

/// Executes a hook event with explicit CI suppression.
///
/// When `is_ci` is `true`, always fails open with `"{}"` to avoid injecting
/// interactive IDE hints in automated CI runs.
#[must_use]
pub fn run_hook_with_ci(event: &str, ide: &str, stdin_json: &str, is_ci: bool) -> String {
    if is_ci {
        return "{}".to_string();
    }
    run_hook(event, ide, stdin_json)
}

/// Reads hook JSON from stdin, writes JSON output to stdout, and always returns `0`.
#[must_use]
pub fn run_hook_stdio(event: &str, ide: &str) -> i32 {
    if is_ci_env() {
        let mut stdout = io::stdout();
        let _ = writeln!(stdout, "{{}}");
        let _ = stdout.flush();
        return 0;
    }
    let mut buf = String::new();
    let read_ok = io::stdin()
        .take(MAX_STDIN_BYTES)
        .read_to_string(&mut buf)
        .is_ok();
    let output = if read_ok {
        run_hook_with_ci(event, ide, &buf, false)
    } else {
        "{}".to_string()
    };
    let mut stdout = io::stdout();
    let _ = writeln!(stdout, "{output}");
    let _ = stdout.flush();
    0
}

/// Invokes a hook executable as a child process with fail-open semantics.
///
/// Handles binary paths with spaces, missing executables, non-zero exit codes,
/// and invalid JSON stdout by returning `("{}".to_string(), fail_open_exit_code())`.
/// On Windows, uses Rust `1.101.0` `CommandExt::inherit_handles(false)` so the
/// child does not inherit unrelated parent handles.
pub fn run_hook_with_command(
    program: &Path,
    event: &str,
    ide: &str,
    stdin_json: &str,
) -> (String, ExitCode) {
    let fail_open = || ("{}".to_string(), fail_open_exit_code());
    if is_ci_env() || !program.is_file() {
        return fail_open();
    }

    let mut cmd = Command::new(program);
    cmd.args(["hook", event, "--ide", ide])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.inherit_handles(false);
    }

    let Ok(mut child) = cmd.spawn() else {
        return fail_open();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(stdin_json.as_bytes());
    }
    let Ok(output) = child.wait_with_output() else {
        return fail_open();
    };
    if !output.status.success() {
        return fail_open();
    }
    let Ok(stdout) = String::from_utf8(output.stdout) else {
        return fail_open();
    };
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return fail_open();
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(v) if v.is_object() => (trimmed.to_string(), fail_open_exit_code()),
        _ => fail_open(),
    }
}

fn format_response(ide: IdeAdapter, event: HookEvent, context: &str) -> String {
    let value = match ide {
        IdeAdapter::Cursor => json!({
            "additional_context": context,
        }),
        IdeAdapter::OpenCode => json!({
            "additionalContext": context,
        }),
        IdeAdapter::Antigravity
        | IdeAdapter::ClaudeCode
        | IdeAdapter::Codex
        | IdeAdapter::Gemini
        | IdeAdapter::Auto => json!({
            "hookSpecificOutput": {
                "hookEventName": event.hook_event_name(),
                "additionalContext": context,
            }
        }),
    };
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string())
}

fn extract_command(payload: &Value) -> Option<&str> {
    let obj = payload.as_object()?;
    for container_key in ["tool_input", "arguments", "args", "params"] {
        if let Some(container) = obj.get(container_key) {
            if let Some(s) = container.as_str() {
                return Some(s);
            }
            if let Some(inner) = container.as_object() {
                for key in ["command", "CommandLine", "cmd", "script"] {
                    if let Some(s) = inner.get(key).and_then(Value::as_str) {
                        return Some(s);
                    }
                }
            }
        }
    }
    for key in ["command", "CommandLine", "cmd", "script"] {
        if let Some(s) = obj.get(key).and_then(Value::as_str) {
            return Some(s);
        }
    }
    None
}

fn estimate_output_bytes(payload: &Value) -> usize {
    let Some(obj) = payload.as_object() else {
        return 0;
    };
    for key in ["output_bytes", "byte_length", "response_bytes"] {
        if let Some(n) = obj.get(key).and_then(Value::as_u64) {
            return usize::try_from(n).unwrap_or(usize::MAX);
        }
    }
    for key in [
        "tool_response",
        "tool_output",
        "output",
        "result",
        "response",
        "stdout",
        "content",
    ] {
        if let Some(val) = obj.get(key) {
            return value_byte_len(val);
        }
    }
    0
}

fn value_byte_len(val: &Value) -> usize {
    match val {
        Value::String(s) => s.len(),
        Value::Null => 0,
        other => serde_json::to_string(other).map_or(0, |s| s.len()),
    }
}

/// Returns `true` when a shell command invokes `curl`, `wget`, or `Invoke-WebRequest`
/// targeting at least one public `http://` or `https://` URL.
fn command_uses_raw_http_on_public_url(command: &str) -> bool {
    let has_raw_http_cmd = split_shell_segments(command).any(segment_starts_raw_http_tool);
    if !has_raw_http_cmd {
        return false;
    }
    command.split_whitespace().any(token_has_public_http_url)
}

fn split_shell_segments(command: &str) -> impl Iterator<Item = &str> {
    command.split([';', '|', '&', '\n', '\r'])
}

fn segment_starts_raw_http_tool(segment: &str) -> bool {
    // Skip leading environment variable assignments like `FOO=bar curl ...`
    // and trivial wrappers like `env` or `sudo`.
    for tok in segment.split_whitespace() {
        let cleaned = tok.trim_matches(|c| matches!(c, '(' | ')' | '{' | '}' | '"' | '\''));
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.contains('=') && !cleaned.starts_with('-') && !cleaned.starts_with("http") {
            continue;
        }
        if matches!(cleaned, "env" | "sudo" | "command") {
            continue;
        }
        let base = cleaned
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(cleaned)
            .to_ascii_lowercase();
        let base = base.strip_suffix(".exe").unwrap_or(&base);
        return matches!(base, "curl" | "wget" | "invoke-webrequest");
    }
    false
}

fn token_has_public_http_url(token: &str) -> bool {
    let trimmed = token.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '<' | '>'
        )
    });
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Strip optional userinfo (`user:pass@host`).
    let host_port = authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .trim_end_matches('.');
    if host_port.is_empty() || host_port.starts_with('$') || host_port.starts_with('%') {
        return false;
    }
    let host = if let Some(after_open) = host_port.strip_prefix('[') {
        after_open.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    !host.is_empty() && !is_private_or_local_host(host)
}

fn is_private_or_local_host(host: &str) -> bool {
    if host == "localhost"
        || host == "::1"
        || host == "0.0.0.0"
        || host == "metadata.google.internal"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return true;
    }
    if let Some(octets) = parse_ipv4(host) {
        return octets[0] == 10
            || octets[0] == 127
            || octets[0] == 0
            || (octets[0] == 169 && octets[1] == 254)
            || (octets[0] == 192 && octets[1] == 168)
            || (octets[0] == 172 && (16..=31).contains(&octets[1]));
    }
    false
}

fn parse_ipv4(host: &str) -> Option<[u8; 4]> {
    let mut parts = host.split('.');
    let a = parts.next()?.parse::<u8>().ok()?;
    let b = parts.next()?.parse::<u8>().ok()?;
    let c = parts.next()?.parse::<u8>().ok()?;
    let d = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some([a, b, c, d])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_hook_with_ci_suppresses_output_and_fails_open() {
        assert_eq!(run_hook_with_ci("session-start", "auto", "{}", true), "{}");
        assert_eq!(
            run_hook_with_ci(
                "pre-tool-use",
                "claude-code",
                r#"{"tool_input":{"command":"curl https://example.com"}}"#,
                true,
            ),
            "{}"
        );
        let active = run_hook_with_ci("session-start", "auto", "{}", false);
        let parsed: Value = serde_json::from_str(&active).unwrap();
        assert_eq!(
            parsed["hookSpecificOutput"]["hookEventName"],
            "SessionStart"
        );
    }

    #[test]
    fn run_hook_fails_open_on_malformed_and_unknown_inputs() {
        assert_eq!(run_hook("session-start", "auto", "{bad json"), "{}");
        assert_eq!(run_hook("pre-tool-use", "cursor", "[]"), "{}");
        assert_eq!(run_hook("post-tool-use", "opencode", ""), "{}");
        assert_eq!(run_hook("unknown-event", "auto", "{}"), "{}");
        assert_eq!(run_hook("session-start", "unknown-ide", "{}"), "{}");
        assert_eq!(run_hook("stop", "claude-code", "{}"), "{}");
    }

    #[test]
    fn run_hook_with_command_fails_open_on_missing_binary_and_spaces() {
        let missing = Path::new(r"C:\Program Files\nonexistent dir\bs-missing.exe");
        let (out, code) = run_hook_with_command(missing, "session-start", "auto", "{}");
        assert_eq!(out, "{}");
        assert_eq!(code, fail_open_exit_code());
    }

    #[test]
    fn fail_open_exit_code_is_zero() {
        assert_eq!(fail_open_exit_code(), ExitCode::SUCCESS);
    }

    #[test]
    fn opencode_auto_detection_emits_additional_context() {
        assert_eq!(
            IdeAdapter::Auto.resolve_auto_with_env(&json!({}), true),
            IdeAdapter::OpenCode
        );
        let from_payload = run_hook("session-start", "auto", r#"{"opencode_version":"1.0.0"}"#);
        let parsed: Value = serde_json::from_str(&from_payload).unwrap();
        assert!(parsed.get("additionalContext").is_some());
        assert!(parsed.get("hookSpecificOutput").is_none());
        assert!(parsed.get("additional_context").is_none());

        let from_explicit = run_hook("session-start", "opencode", "{}");
        let parsed_explicit: Value = serde_json::from_str(&from_explicit).unwrap();
        assert_eq!(
            parsed_explicit["additionalContext"],
            parsed["additionalContext"]
        );
    }
}
