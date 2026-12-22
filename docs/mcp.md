# Beast Search MCP Server (`bs mcp`)

`bs mcp` exposes Beast Search as a Model Context Protocol (MCP) server over `stdio` (default) or Streamable HTTP (`/mcp`). It supports four exposure modes (`lean`, `discover`, `full`, and `custom`) across **39 tools** so coding assistants stay within tight context budgets while keeping every web, developer, research, and local capability reachable.

## Part 1 — Marketing Overview

MCP tool bloat is one of the fastest ways to burn an AI assistant's context window: dumping dozens of verbose JSON schemas into every turn costs thousands of tokens before the user even asks a question. Teams end up disabling helpful tools just to leave room for code.

`bs mcp` solves context-window bloat with four clean exposure tiers inside one `26.647 MiB` Rust binary (`54.16 ms` warm startup, `0` `unsafe` blocks, `0` CVEs):

- **`discover` (2 router tools — `search_tools` + `call_tool`):** `1,022` RPC chars (`941` tools JSON, `~235` tokens) — **`-96.3%`** vs `full`. Dynamic tool discovery meta-router over all 39 tools.
- **`lean` (2 core tools — `search` + `fetch`):** `1,033` RPC chars (`989` tools JSON, `~247` tokens).
- **`full --compact-schemas` (39 tools):** `12,952` RPC chars (`12,871` tools JSON, `~3,218` tokens) — **`-49.7%`** vs `full`.
- **`full` (39 tools):** `25,680` RPC chars (`25,599` tools JSON, `~6,400` tokens baseline).

For developers, teams, and self-hosted agent runners, it replaces multi-container cloud API bridges with a single local MCP server featuring self-healing `ErrorEnvelope` responses and automatic spill-file truncation for oversized outputs.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["MCP Host (IDE / Agent)"] --> B{"Transport"}
    B -- "stdio (default)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 exposure modes)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 tools, 25,680 / 12,952 compact)" --> I["All 39 tools"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["Tool crates + spill-file guard (<=8 MiB/file)"]
    L --> M["ErrorEnvelope self-healing on error"]
```

### Exact CLI Syntax & Flags

```text
bs mcp [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `--http` | `false` | Serve over Streamable HTTP (`POST /mcp`) instead of `stdio`. |
| `--host <HOST>` | `127.0.0.1` | Bind host for `--http`. |
| `--port <PORT>` | `8080` | Bind port for `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | Shared Bearer token for `--http`. |
| `--allowed-host <HOST>` | none | Allowed `Host` header values for DNS-rebinding protection (repeatable). |
| `--no-auth` | `false` | Allow unauthenticated `--http` on non-loopback interfaces. |
| `--mode <MODE>` | `lean` | Tool profile: `lean`, `discover`, `full`, or `custom`. |
| `--compact-schemas` | `false` | Strip verbose prose and annotations from `tools/list` and lazy discovery schemas. |
| `--tools <LIST>` | none | Comma-separated enabled MCP tools (used with `--mode custom`). |
| `--extended-params` | `false` | Expose `format` and `css_selector` on `fetch` in `lean` mode. |
| `--wrap-untrusted` | `false` | Wrap external untrusted tool responses in explicit prompt-injection boundary tags. |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents when blocked. |
| `--cdp-url <WS_URL>` | none | Optional external Chromium WebSocket CDP endpoint (`ws://...`). |

Global compaction flags also apply to `bs mcp`: `--text-only`, `--max-chars <N>`, and `--budget-tokens <N>`.

Common examples:

```bash
# Default stdio server in lean mode (search + fetch)
bs mcp

# 2-tool progressive-discovery router with compact schemas
bs mcp --mode discover --compact-schemas

# Custom subset over stdio
bs mcp --mode custom --tools search,fetch,docs,pkg,research

# Streamable HTTP with Bearer auth and Host allowlist
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### MCP Modes & Copy-Paste JSON

In `discover` mode, `tools/list` exposes only `call_tool` and `search_tools`.

Example `search_tools` request:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

Example `call_tool` request:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

Standard manual `mcpServers` config snippet:

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### `config.toml` Toggles

When `--mode custom` is run without `--tools`, `bs mcp` loads `enabled_tools` from `config.toml`. It also reads `allow_local_roots` for the `local` tool.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### Caching, Rate Limits & Safety Rules

- **PageCache (`bs-mcp`):** In-memory LRU cache keyed by `(url, format, outline, prune, no_links, max_chars)`. Retains up to `16` pages (`KEPT_PAGES`), max `4 MiB` total (`MAX_CACHE_BYTES`), with a `5 minute` TTL (`PAGE_TTL = 300s`).
- **Fetch chunking:** Returns up to `40,000` characters per `fetch` chunk (`PAGE_CHARACTERS`). Pass `offset` to paginate.
- **Work concurrency:** Bounded to `4` concurrent tool invocations (`WORK_CONCURRENCY`).
- **HTTP transport limits (`--http`):** `POST /mcp` caps request bodies at `1 MiB` (`MAX_BODY`), enforces a sliding-window rate limiter of `120` requests per `60` seconds per client IP, validates `Origin` and `Host` headers against DNS rebinding, and enforces Bearer auth on non-loopback interfaces unless `--no-auth` is explicitly passed.
- **Prompt-injection boundary:** Pass `--wrap-untrusted` to delimit external content returned to the model.
- **Self-healing error example:** Passing an invalid CDP URL fails before starting the server with an explicit validation error, and calling an unknown tool in `discover` mode prompts you to check `search_tools`.

### Honest Zero-Key Boundaries

- Zero API keys or external headless browsers are required for core `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis`, and `free`.
- Gated social sources (such as X, LinkedIn, Instagram, TikTok, or rate-limited Reddit endpoints) return explicit warnings rather than silently succeeding with empty output.
- `--cdp-url` is optional and only connects to an already-running browser if you choose to supply one.

### FAQ

**Which MCP mode should I start with?**
Use `lean` if you only need web search and fetching with minimal context cost, or `discover` if you want all domains reachable through just two router tools (`search_tools` and `call_tool`).

**Does `--http` require authentication?**
Loopback bindings (`127.0.0.1`) work for local clients. For non-loopback bindings, set `--auth-token` (or `BEAST_MCP_AUTH_TOKEN`); unauthenticated remote binding is rejected unless you pass `--no-auth`.

**How do I reduce token usage from tool definitions?**
Combine `--mode discover` with `--compact-schemas`, which keeps `name`, `inputSchema.type`, `required`, `enum`, and nested property types while stripping verbose prose and annotations.

## `v0.2.0` Verified Schema Tiers & Self-Healing

| MCP Mode | Tools | RPC Chars | Tools JSON | Est. Tokens | Savings vs `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (under `1,100`-char cap) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | baseline |

- **Spill-file truncation guard:** Oversized tool outputs are compacted in place and saved to a local spill file (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) with the hint `[Truncated — Full output saved: <path>]`.
- **Self-healing `ErrorEnvelope`:** Tool errors emit structured diagnostics (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) with `did_you_mean`, `retry_example`, and `hint` fields so agents can self-correct in one turn.
- **Non-blocking onboarding hint:** When `first_run_seen == false` and `remind_after_sessions` is unset, `mcp` exposes a compact 4-option hint (default zero-key Lean, customize mode/features, optional social-only BYOK note, remind later) without blocking `stdio` or requesting keys/OTPs in chat.

[Docs Index](README.md)
