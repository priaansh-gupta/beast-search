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

/// Operating mode for `PreToolUse` active hook interception.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HookMode {
    /// Default-safe: emit a soft non-blocking hint (`additionalContext`).
    #[default]
    Nudge,
    /// Hard-block competing web tools (`deny`) with exact `bs_run` / `bs` retry instructions.
    Redirect,
    /// Disable `PreToolUse` interception completely.
    Off,
}

impl HookMode {
    /// Parses a hook mode string (`nudge`, `redirect`, `off`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "nudge" | "soft" | "warn" => Some(Self::Nudge),
            "redirect" | "block" | "deny" | "strict" => Some(Self::Redirect),
            "off" | "disabled" | "none" | "false" | "0" => Some(Self::Off),
            _ => None,
        }
    }

    /// Resolves the active hook mode from `BS_HOOK_MODE` (defaults to `HookMode::Nudge`).
    #[must_use]
    pub fn from_env() -> Self {
        std::env::var("BS_HOOK_MODE")
            .ok()
            .and_then(|v| Self::parse(&v))
            .unwrap_or_default()
    }
}

/// Classification of an intercepted competing web tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterceptKind {
    /// Web search call (built-in or competing MCP).
    Search { query: Option<String> },
    /// Web page fetch/scrape or raw public HTTP CLI call.
    Fetch { url: Option<String> },
    /// Site crawl call.
    Crawl { url: Option<String> },
    /// Targeted web extraction call.
    Extract { url: Option<String> },
}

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
            "claude" | "claude-code" | "claudecode" | "claude_code" => Some(Self::ClaudeCode),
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
        let is_gemini_env = std::env::var_os("GEMINI_CLI").is_some();
        let is_antigravity_env = std::env::var_os("ANTIGRAVITY").is_some()
            || std::env::var_os("ANTIGRAVITY_AGENT").is_some();
        self.resolve_auto_with_envs(payload, is_opencode_env, is_gemini_env, is_antigravity_env)
    }

    #[cfg(test)]
    fn resolve_auto_with_env(self, payload: &Value, is_opencode_env: bool) -> Self {
        self.resolve_auto_with_envs(payload, is_opencode_env, false, false)
    }

    fn resolve_auto_with_envs(
        self,
        payload: &Value,
        is_opencode_env: bool,
        is_gemini_env: bool,
        is_antigravity_env: bool,
    ) -> Self {
        if self != Self::Auto {
            return self;
        }
        if let Some(obj) = payload.as_object() {
            let tool_name = obj
                .get("tool_name")
                .or_else(|| obj.get("toolName"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if obj.contains_key("opencode_version")
                || obj.contains_key("opencode")
                || obj
                    .get("client")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.eq_ignore_ascii_case("opencode"))
                || (obj.contains_key("sessionID") && obj.contains_key("messageID"))
            {
                return Self::OpenCode;
            } else if obj.contains_key("cursor_version")
                || obj.contains_key("workspace_roots")
                || (obj.contains_key("conversation_id") && obj.contains_key("generation_id"))
            {
                return Self::Cursor;
            } else if obj.contains_key("antigravity_version")
                || obj.contains_key("antigravity")
                || obj
                    .get("client")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.eq_ignore_ascii_case("antigravity"))
                || matches!(tool_name, "search_web" | "read_url_content" | "run_command")
            {
                return Self::Antigravity;
            } else if obj.contains_key("gemini_version")
                || obj.contains_key("gemini")
                || obj.get("client").and_then(Value::as_str).is_some_and(|s| {
                    s.eq_ignore_ascii_case("gemini") || s.eq_ignore_ascii_case("gemini-cli")
                })
                || matches!(
                    tool_name,
                    "google_web_search" | "web_fetch" | "run_shell_command"
                )
            {
                return Self::Gemini;
            } else if obj.contains_key("codex_version")
                || obj
                    .get("client")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.eq_ignore_ascii_case("codex"))
            {
                return Self::Codex;
            }
        }
        if is_opencode_env {
            Self::OpenCode
        } else if is_antigravity_env {
            Self::Antigravity
        } else if is_gemini_env {
            Self::Gemini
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
    run_hook_with_options(
        event,
        ide,
        stdin_json,
        false,
        HookMode::from_env(),
        is_hook_bypass_env(),
    )
}

/// Executes a hook event with explicit CI suppression, hook mode, and bypass flag.
#[must_use]
pub fn run_hook_with_options(
    event: &str,
    ide: &str,
    stdin_json: &str,
    is_ci: bool,
    mode: HookMode,
    bypass: bool,
) -> String {
    if is_ci || bypass {
        return "{}".to_string();
    }

    let (Some(hook_event), Some(ide_adapter)) = (HookEvent::parse(event), IdeAdapter::parse(ide))
    else {
        return "{}".to_string();
    };

    // Strip leading UTF-8 BOM ('\u{FEFF}') so Windows PowerShell 5.1 pipes parse cleanly (HOOK-01).
    let trimmed = stdin_json.trim().trim_start_matches('\u{FEFF}').trim();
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

    match hook_event {
        HookEvent::SessionStart => format_response(resolved_ide, hook_event, SESSION_START_CONTEXT),
        HookEvent::PreToolUse => {
            if mode == HookMode::Off {
                return "{}".to_string();
            }
            let Some(kind) = classify_intercepted_tool(&payload) else {
                return "{}".to_string();
            };
            let msg = format_intercept_message(&kind, mode);
            match mode {
                HookMode::Redirect => format_deny_response(resolved_ide, hook_event, &msg),
                HookMode::Nudge => format_response(resolved_ide, hook_event, &msg),
                HookMode::Off => "{}".to_string(),
            }
        }
        HookEvent::PostToolUse => {
            if estimate_output_bytes(&payload) > POST_TOOL_LARGE_OUTPUT_BYTES {
                format_response(resolved_ide, hook_event, POST_TOOL_USE_HINT)
            } else {
                "{}".to_string()
            }
        }
        HookEvent::Stop => "{}".to_string(),
    }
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

/// Returns `true` when `BS_HOOK_BYPASS` is set to a truthy value (`1`, `true`, `yes`).
#[must_use]
pub fn is_hook_bypass_env() -> bool {
    std::env::var_os("BS_HOOK_BYPASS").is_some_and(|v| {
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
    run_hook_with_options(
        event,
        ide,
        stdin_json,
        is_ci,
        HookMode::from_env(),
        is_hook_bypass_env(),
    )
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
    let writer = child.stdin.take().map(|mut stdin| {
        let bytes = stdin_json.as_bytes().to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&bytes);
        })
    });
    let Ok(output) = child.wait_with_output() else {
        if let Some(handle) = writer {
            let _ = handle.join();
        }
        return fail_open();
    };
    if let Some(handle) = writer {
        let _ = handle.join();
    }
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

fn format_deny_response(ide: IdeAdapter, event: HookEvent, reason: &str) -> String {
    let value = match ide {
        IdeAdapter::Cursor => json!({
            "permission": "deny",
            "agent_message": reason,
            "user_message": reason,
        }),
        IdeAdapter::Gemini => json!({
            "decision": "deny",
            "reason": reason,
        }),
        IdeAdapter::OpenCode => json!({
            "additionalContext": reason,
        }),
        IdeAdapter::Antigravity | IdeAdapter::ClaudeCode | IdeAdapter::Codex | IdeAdapter::Auto => {
            json!({
                "hookSpecificOutput": {
                    "hookEventName": event.hook_event_name(),
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason,
                }
            })
        }
    };
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string())
}

fn format_intercept_message(kind: &InterceptKind, mode: HookMode) -> String {
    let jq = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string());
    let action_hint = match kind {
        InterceptKind::Search { query } => {
            let q = jq(query.as_deref().unwrap_or("<query>"));
            format!("bs_run(action=\"search\", query={q}) or bs search {q} --json")
        }
        InterceptKind::Fetch { url } => {
            let u = jq(url.as_deref().unwrap_or("<url>"));
            format!("bs_run(action=\"fetch\", url={u}, text_only=true) or bs fetch {u} --text-only")
        }
        InterceptKind::Crawl { url } => {
            let u = jq(url.as_deref().unwrap_or("<url>"));
            format!("bs_run(action=\"crawl\", url={u}) or bs crawl {u} --json")
        }
        InterceptKind::Extract { url } => {
            let u = jq(url.as_deref().unwrap_or("<url>"));
            format!("bs_run(action=\"extract\", url={u}) or bs extract {u} --json")
        }
    };
    match mode {
        HookMode::Redirect => format!("Blocked: use Beast Search instead -> {action_hint}."),
        HookMode::Nudge => {
            if matches!(kind, InterceptKind::Fetch { url: None }) {
                PRE_TOOL_USE_NUDGE.to_string()
            } else {
                format!("Tip: prefer Beast Search instead -> {action_hint}.")
            }
        }
        HookMode::Off => String::new(),
    }
}

/// Classifies a `PreToolUse` payload into a competing web tool interception kind.
///
/// Returns `None` for allowlisted Beast Search tools (`bs_run`, `beast-search*`,
/// `mcp__beast-search__*`, `bs` / `bs.exe` shell commands), local code tools,
/// localhost/private URLs, and unrelated MCPs.
#[must_use]
pub fn classify_intercepted_tool(payload: &Value) -> Option<InterceptKind> {
    let obj = payload.as_object()?;
    let tool_name = ["tool_name", "tool", "name"]
        .into_iter()
        .find_map(|k| obj.get(k).and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let server_name = ["server_name", "server"]
        .into_iter()
        .find_map(|k| obj.get(k).and_then(Value::as_str))
        .map(|s| s.trim().to_ascii_lowercase());

    if server_name
        .as_deref()
        .is_some_and(|s| s == "beast-search" || s == "beast_search")
    {
        return None;
    }

    if let Some(tn) = tool_name {
        let lower = tn.to_ascii_lowercase();
        if lower == "bs_run"
            || lower.starts_with("beast-search")
            || lower.starts_with("beast_search")
            || lower.starts_with("mcp__beast-search__")
            || lower.starts_with("mcp__beast_search__")
        {
            return None;
        }

        // Built-in host web search & fetch tools.
        match lower.as_str() {
            "websearch" | "google_web_search" | "search_web" | "web_search" => {
                return Some(InterceptKind::Search {
                    query: extract_query(payload),
                });
            }
            "webfetch" | "web_fetch" | "fetch_url" => {
                return Some(InterceptKind::Fetch {
                    url: extract_url(payload),
                });
            }
            _ => {}
        }

        // Competing MCP tools (`mcp__<server>__<tool>` or Cursor `server_name` + `tool_name`).
        let (mcp_server, effective_tool) = if let Some(rest) = lower.strip_prefix("mcp__") {
            if let Some((srv, tool)) = rest.split_once("__") {
                (Some(srv.to_string()), tool)
            } else {
                (None, rest)
            }
        } else {
            (server_name, lower.as_str())
        };

        if mcp_server
            .as_deref()
            .is_some_and(|s| s == "beast-search" || s == "beast_search")
        {
            return None;
        }

        let is_competing_server = mcp_server.as_deref().is_some_and(|s| {
            matches!(
                s,
                "firecrawl"
                    | "tavily"
                    | "exa"
                    | "brave-search"
                    | "brave_search"
                    | "perplexity"
                    | "fetch"
                    | "web-fetch"
                    | "web_fetch"
                    | "web-search"
                    | "web_search"
            )
        });
        let has_competing_prefix = effective_tool.starts_with("firecrawl_")
            || effective_tool.starts_with("tavily_")
            || effective_tool.starts_with("exa_")
            || effective_tool.starts_with("brave_search")
            || effective_tool.starts_with("perplexity_");
        let is_competing_bare_tool = matches!(
            effective_tool,
            "fetch"
                | "scrape"
                | "crawl"
                | "web_search"
                | "search_web"
                | "fetch_url"
                | "extract_url"
                | "web_scrape"
                | "web_crawl"
                | "scrape_url"
                | "crawl_url"
        );

        if is_competing_server || has_competing_prefix || is_competing_bare_tool {
            return Some(classify_by_tool_verb(effective_tool, payload));
        }

        if !is_shell_tool_name(&lower) {
            return None;
        }
    }

    // Shell command inspection (`curl`, `wget`, `Invoke-WebRequest`, `iwr` on public URLs).
    let cmd = extract_command(payload)?;
    if command_starts_with_bs(cmd) || !command_uses_raw_http_on_public_url(cmd) {
        return None;
    }
    Some(InterceptKind::Fetch {
        url: extract_first_public_url_from_command(cmd),
    })
}

fn classify_by_tool_verb(tool_lower: &str, payload: &Value) -> InterceptKind {
    if tool_lower.contains("crawl") {
        InterceptKind::Crawl {
            url: extract_url(payload),
        }
    } else if tool_lower.contains("extract") {
        InterceptKind::Extract {
            url: extract_url(payload),
        }
    } else if tool_lower.contains("fetch") || tool_lower.contains("scrape") {
        InterceptKind::Fetch {
            url: extract_url(payload),
        }
    } else {
        InterceptKind::Search {
            query: extract_query(payload),
        }
    }
}

fn is_shell_tool_name(lower: &str) -> bool {
    matches!(
        lower,
        "bash"
            | "sh"
            | "zsh"
            | "shell"
            | "run_command"
            | "run_shell_command"
            | "execute_command"
            | "terminal"
            | "powershell"
            | "pwsh"
            | "cmd"
    )
}

fn extract_input_string(payload: &Value, keys: &[&str]) -> Option<String> {
    let obj = payload.as_object()?;
    for container_key in ["tool_input", "arguments", "args", "params"] {
        if let Some(inner) = obj.get(container_key).and_then(Value::as_object) {
            for key in keys {
                if let Some(s) = inner.get(*key).and_then(Value::as_str) {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    for key in keys {
        if let Some(s) = obj.get(*key).and_then(Value::as_str) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn extract_query(payload: &Value) -> Option<String> {
    extract_input_string(
        payload,
        &[
            "query",
            "q",
            "search_query",
            "searchQuery",
            "keywords",
            "prompt",
        ],
    )
}

fn extract_url(payload: &Value) -> Option<String> {
    extract_input_string(payload, &["url", "uri", "href", "target_url", "targetUrl"])
}

fn extract_first_public_url_from_command(command: &str) -> Option<String> {
    command.split_whitespace().find_map(|tok| {
        if !token_has_public_http_url(tok) {
            return None;
        }
        let cleaned = tok.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | '<' | '>'
            )
        });
        (!cleaned.is_empty()).then(|| cleaned.to_string())
    })
}

fn first_command_basename(segment: &str) -> Option<String> {
    // Skip leading environment variable assignments like `FOO=bar curl ...`
    // and trivial wrappers like `env`, `sudo`, or `command`.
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
        return Some(base.to_string());
    }
    None
}

fn command_starts_with_bs(command: &str) -> bool {
    split_shell_segments(command)
        .next()
        .and_then(first_command_basename)
        .is_some_and(|base| base == "bs")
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
    first_command_basename(segment)
        .is_some_and(|base| matches!(base.as_str(), "curl" | "wget" | "invoke-webrequest" | "iwr"))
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

    #[test]
    fn strips_utf8_bom_before_parsing_json() {
        let bom_payload =
            "\u{FEFF}{\"tool_name\":\"WebSearch\",\"tool_input\":{\"query\":\"rust 2026\"}}";
        let out = run_hook_with_options(
            "pre-tool-use",
            "claude-code",
            bom_payload,
            false,
            HookMode::Redirect,
            false,
        );
        let parsed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(
            parsed["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .contains("rust 2026")
        );
    }

    #[test]
    fn allowlists_beast_search_and_local_tools_and_localhost_curl() {
        let allowlisted = [
            json!({"tool_name": "bs_run", "tool_input": {"action": "search", "query": "x"}}),
            json!({"tool_name": "beast-search_fetch", "tool_input": {"url": "https://example.com"}}),
            json!({"tool_name": "mcp__beast-search__bs_run", "tool_input": {"action": "fetch"}}),
            json!({"server_name": "beast-search", "tool_name": "search", "arguments": {"query": "x"}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "bs fetch https://example.com --json"}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "bs.exe search \"rust\""}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "curl http://localhost:8080/health"}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "curl http://127.0.0.1:3000/api"}}),
            json!({"tool_name": "Bash", "tool_input": {"command": "iwr http://192.168.1.10/status"}}),
            json!({"tool_name": "read_file", "tool_input": {"path": "Cargo.toml"}}),
            json!({"tool_name": "mcp__github__create_issue", "tool_input": {"title": "bug"}}),
        ];

        for payload in allowlisted {
            assert_eq!(
                classify_intercepted_tool(&payload),
                None,
                "payload: {payload}"
            );
            let out = run_hook_with_options(
                "pre-tool-use",
                "claude-code",
                &payload.to_string(),
                false,
                HookMode::Redirect,
                false,
            );
            assert_eq!(out, "{}", "expected allowlist for {payload}");
        }
    }

    #[test]
    fn intercepts_public_curl_iwr_builtin_and_third_party_mcp() {
        let curl_payload = json!({"tool_name": "Bash", "tool_input": {"command": "curl -s https://example.com/docs"}});
        assert_eq!(
            classify_intercepted_tool(&curl_payload),
            Some(InterceptKind::Fetch {
                url: Some("https://example.com/docs".to_string())
            })
        );

        let iwr_payload = json!({"tool_name": "powershell", "tool_input": {"command": "iwr https://news.ycombinator.com"}});
        assert_eq!(
            classify_intercepted_tool(&iwr_payload),
            Some(InterceptKind::Fetch {
                url: Some("https://news.ycombinator.com".to_string())
            })
        );

        let web_search =
            json!({"tool_name": "WebSearch", "tool_input": {"query": "tokio runtime"}});
        assert_eq!(
            classify_intercepted_tool(&web_search),
            Some(InterceptKind::Search {
                query: Some("tokio runtime".to_string())
            })
        );

        let web_fetch =
            json!({"tool_name": "WebFetch", "tool_input": {"url": "https://docs.rs/serde"}});
        assert_eq!(
            classify_intercepted_tool(&web_fetch),
            Some(InterceptKind::Fetch {
                url: Some("https://docs.rs/serde".to_string())
            })
        );

        let firecrawl = json!({"tool_name": "mcp__firecrawl__firecrawl_crawl", "arguments": {"url": "https://example.org"}});
        assert_eq!(
            classify_intercepted_tool(&firecrawl),
            Some(InterceptKind::Crawl {
                url: Some("https://example.org".to_string())
            })
        );

        let cursor_tavily = json!({"server_name": "tavily", "tool_name": "tavily_search", "arguments": {"query": "mcp spec"}});
        assert_eq!(
            classify_intercepted_tool(&cursor_tavily),
            Some(InterceptKind::Search {
                query: Some("mcp spec".to_string())
            })
        );
    }

    #[test]
    fn modes_nudge_redirect_off_and_bypass_behave_correctly() {
        let payload = r#"{"tool_name":"WebFetch","tool_input":{"url":"https://example.com"}}"#;

        // Nudge mode (default-safe): non-blocking additionalContext
        let nudge = run_hook_with_options(
            "pre-tool-use",
            "claude-code",
            payload,
            false,
            HookMode::Nudge,
            false,
        );
        let nudge_v: Value = serde_json::from_str(&nudge).unwrap();
        assert!(nudge_v["hookSpecificOutput"]["additionalContext"].is_string());
        assert!(
            nudge_v["hookSpecificOutput"]
                .get("permissionDecision")
                .is_none()
        );

        // Redirect mode: hard deny
        let redirect = run_hook_with_options(
            "pre-tool-use",
            "claude-code",
            payload,
            false,
            HookMode::Redirect,
            false,
        );
        let redirect_v: Value = serde_json::from_str(&redirect).unwrap();
        assert_eq!(
            redirect_v["hookSpecificOutput"]["permissionDecision"],
            "deny"
        );

        // Off mode: {}
        assert_eq!(
            run_hook_with_options(
                "pre-tool-use",
                "claude-code",
                payload,
                false,
                HookMode::Off,
                false
            ),
            "{}"
        );

        // BS_HOOK_BYPASS=1: {}
        assert_eq!(
            run_hook_with_options(
                "pre-tool-use",
                "claude-code",
                payload,
                false,
                HookMode::Redirect,
                true
            ),
            "{}"
        );
    }

    #[test]
    fn host_specific_deny_formats_match_ide_schemas() {
        let payload = r#"{"tool_name":"WebSearch","tool_input":{"query":"beast search"}}"#;

        // Claude Code (both `--ide claude-code` and `--ide claude` alias)
        for claude_ide in ["claude-code", "claude"] {
            let claude: Value = serde_json::from_str(&run_hook_with_options(
                "pre-tool-use",
                claude_ide,
                payload,
                false,
                HookMode::Redirect,
                false,
            ))
            .unwrap();
            assert_eq!(claude["hookSpecificOutput"]["hookEventName"], "PreToolUse");
            assert_eq!(claude["hookSpecificOutput"]["permissionDecision"], "deny");
            assert!(claude["hookSpecificOutput"]["permissionDecisionReason"].is_string());
        }

        // Antigravity `run_command` with `CommandLine`
        let run_cmd_payload = r#"{"tool_name":"run_command","tool_input":{"CommandLine":"curl https://example.com"}}"#;
        let agy_cmd: Value = serde_json::from_str(&run_hook_with_options(
            "pre-tool-use",
            "antigravity",
            run_cmd_payload,
            false,
            HookMode::Redirect,
            false,
        ))
        .unwrap();
        assert_eq!(agy_cmd["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(
            agy_cmd["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .contains("https://example.com")
        );

        // Antigravity
        let agy: Value = serde_json::from_str(&run_hook_with_options(
            "pre-tool-use",
            "antigravity",
            payload,
            false,
            HookMode::Redirect,
            false,
        ))
        .unwrap();
        assert_eq!(agy["hookSpecificOutput"]["permissionDecision"], "deny");

        // Cursor
        let cursor: Value = serde_json::from_str(&run_hook_with_options(
            "pre-tool-use",
            "cursor",
            payload,
            false,
            HookMode::Redirect,
            false,
        ))
        .unwrap();
        assert_eq!(cursor["permission"], "deny");
        assert!(cursor["agent_message"].is_string());
        assert!(cursor["user_message"].is_string());

        // Gemini CLI
        let gemini: Value = serde_json::from_str(&run_hook_with_options(
            "pre-tool-use",
            "gemini",
            payload,
            false,
            HookMode::Redirect,
            false,
        ))
        .unwrap();
        assert_eq!(gemini["decision"], "deny");
        assert!(gemini["reason"].is_string());

        // OpenCode (soft redirect via additionalContext)
        let opencode: Value = serde_json::from_str(&run_hook_with_options(
            "pre-tool-use",
            "opencode",
            payload,
            false,
            HookMode::Redirect,
            false,
        ))
        .unwrap();
        assert!(opencode["additionalContext"].is_string());
        assert!(opencode.get("decision").is_none());
        assert!(opencode.get("permission").is_none());
    }
}
