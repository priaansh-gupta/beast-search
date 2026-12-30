# IDE Lifecycle Hooks (`bs hook`)

`bs hook` provides native, zero-network, fail-open lifecycle hook handlers for AI coding IDEs and agents. It reads a JSON payload from `stdin`, emits a JSON directive on `stdout`, and always exits with status `0`.

## Usage

```bash
bs hook <event> [--ide <adapter>]
```

Tool payloads are **never** accepted on `argv`. Input from `stdin` is capped at **4 MiB**.

### Supported Events

| Event | Accepted Aliases | Behavior |
| --- | --- | --- |
| `session-start` | `sessionstart`, `session_start` | Injects a compact (~33-token) routing reminder for `bs_run` / `bs <cmd> --json`, batch DAGs, and safe defaults (`text_only: true`, `budget_tokens`, `wrap_untrusted: true`). |
| `pre-tool-use` | `pretooluse`, `pre_tool_use` | Emits a non-blocking tip when a shell command runs `curl`, `wget`, or `Invoke-WebRequest` against a public `http://` or `https://` URL. Local/private targets (`localhost`, `127.0.0.1`, `10.x`, `172.16–31.x`, `192.168.x`, `169.254.x`, `.local`, `.internal`) are ignored. |
| `post-tool-use` | `posttooluse`, `post_tool_use` | Emits a one-line compaction hint when output size exceeds **32 KiB** (`32768` bytes), suggesting `budget_tokens` or `extract` on the next call. |
| `stop` | (none) | No-op; returns `{}`. |

### Supported IDE Adapters

| Adapter | Output Shape |
| --- | --- |
| `antigravity`, `claude-code`, `codex`, `gemini` | `{"hookSpecificOutput":{"hookEventName":"<Event>","additionalContext":"..."}}` |
| `cursor` | `{"additional_context":"..."}` |
| `opencode` | `{"additionalContext":"..."}` |
| `auto` (default) | Detects Cursor payloads (`cursor_version`, `workspace_roots`, or `conversation_id` + `generation_id`); otherwise uses the `claude-code` schema. |

### Hook Modes (`nudge`, `redirect`, `off`)

You can control how `bs hook` handles competing web search, fetch, and HTTP CLI calls using `BS_HOOK_MODE` or `[hook] mode` in `config.toml`:

- `nudge` (default): Adds a short hint reminding the agent to use `bs_run` or `bs <cmd> --json`. Never blocks tool calls.
- `redirect`: Blocks competing web search, fetch, scrape, crawl, and public HTTP CLI calls (`curl`, `wget`, `Invoke-WebRequest`, `iwr`) on hosts that support blocking hooks, and tells the agent the exact `bs_run` or `bs` command to run instead.
- `off`: Disables hook output and returns `{}`.

Localhost and private network targets (`localhost`, `127.0.0.1`, `10.x`, `172.16-31.x`, `192.168.x`, `169.254.x`, `.local`, `.internal`) are always allowed. Calls to `bs` and `bs_run` are never blocked.

Set `BS_HOOK_BYPASS=1` in the environment to skip hook interception for a command or session if `bs` is offline or rate-limited.

### Per-IDE Hook Support Matrix

| Host / IDE | Event Name | Target | Hard-Block (`deny`) Support |
| --- | --- | --- | --- |
| **Claude Code** | `PreToolUse` | `WebSearch\|WebFetch\|Bash\|mcp__.*` | Yes (`permissionDecision: "deny"`). |
| **Cursor** | `beforeShellExecution`, `beforeMCPExecution` | Shell and MCP tool names | Yes (`permission: "deny"`). |
| **Gemini CLI** | `BeforeTool` | `google_web_search\|web_fetch\|run_shell_command\|.*` | Yes (`decision: "deny"`). |
| **Antigravity** | `SessionStart`, `PreToolUse` | Plugin `hooks/hooks.json` | Host-managed; follows Claude-style `hookSpecificOutput`. |
| **OpenCode** | `SessionStart` / instructions | `opencode.json` | Soft redirect (`additionalContext`). |

## Fail-Open Guarantees

- **Zero network I/O:** Hook handlers never make HTTP requests or spawn subprocesses.
- **Always exit `0`:** Malformed JSON, non-object JSON, unknown event names, unknown IDE adapters, or stdin read errors return `{}` and exit `0`.
- **Non-blocking:** Hooks provide context and nudges only; they never block tool execution.

## Example

```bash
printf '{"tool_input":{"command":"curl https://example.com"}}' \
  | bs hook pre-tool-use --ide claude-code
```

Output:

```json
{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"Tip: prefer `bs fetch <url> --text-only` or `bs_run` over raw HTTP tools for cleaner markdown, token budgeting, and SSRF protection."}}
```

## Related Documentation

- [MCP Server](mcp.md)
- [Installing MCP Integrations](install-mcp.md)
- [Skills Integration](skills.md)
