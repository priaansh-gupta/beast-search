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
| `stop` |: | No-op; returns `{}`. |

### Supported IDE Adapters

| Adapter | Output Shape |
| --- | --- |
| `antigravity`, `claude-code`, `codex`, `gemini` | `{"hookSpecificOutput":{"hookEventName":"<Event>","additionalContext":"..."}}` |
| `cursor` | `{"additional_context":"..."}` |
| `opencode` | `{"additionalContext":"..."}` |
| `auto` (default) | Detects Cursor payloads (`cursor_version`, `workspace_roots`, or `conversation_id` + `generation_id`); otherwise uses the `claude-code` schema. |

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
