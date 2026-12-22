# Beast Search `batch`: Concurrent DAG Workflow Runner

`bs batch` runs up to 32 heterogeneous Beast Search tool steps concurrently as a topological directed acyclic graph (DAG). It supports `$prev.<id>` output chaining, per-host rate limiting, dot-path JSON field selection, and partial-failure resilience.

## Part 1 — Marketing Overview

Multi-step research usually devolves into a chain of slow, sequential calls: search for a topic, map a site, fetch three docs pages, and check a package manifest. Running them one turn at a time adds latency and wastes context inside an AI agent loop.

`bs batch` turns a multi-step workflow into a single concurrent DAG runner (up to 32 steps). Independent steps execute in parallel across different hosts while obeying per-host concurrency and spacing limits so you do not overload any single site. If one branch fails, unrelated branches still complete cleanly while downstream dependents are marked skipped.

Automation engineers and AI coding agents use `bs batch` to condense multi-turn web gathering into one predictable command or MCP tool call—with zero workflow server or API keys required.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    SPEC["JSON spec / @file.json (1..=32 steps)"] --> DAG["Topological DAG scheduler"]
    DAG --> RL["HostRateLimiter (max 2/host, 50ms spacing)"]
    RL --> EXEC["Leaf tools (search, fetch, extract, map, ...)"]
    EXEC --> SUB["$prev.<id> substitution & select projection"]
    SUB --> OUT["BatchOutcome (ok / failed / skipped)"]
```

### CLI Syntax & Flags

```bash
bs batch <SPEC_OR_@FILE> [--compact] [--no-fallbacks] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<SPEC>` | required | Inline JSON object (`{"steps":[...]}`) or `@path/to/file.json`. |
| `--compact` | `false` | Emit condensed per-step output (320-char preview per step). |
| `--no-fallbacks` | `false` | Disable link-preview fallback user agents during fetches. |
| `--json` | `false` | Emit structured JSON (`BatchOutcome`). |

### Smart Input Forms

- Inline JSON: `bs batch '{"steps":[{"id":"s1","tool":"search","args":{"query":"rust"}}]}'`
- File reference: `bs batch @workflow.json --compact`
- Step chaining: reference upstream outputs using `$prev.<id>` inside downstream `args` and declare explicit `depends_on` arrays.
- Optional `select`: pass an array or comma-separated string of dot-path fields to keep only needed JSON fields from a step.

### MCP Tool & JSON Example

`batch` is available in `full`, `discover`, and `custom` MCP modes.

```json
{
  "name": "batch",
  "arguments": {
    "compact": true,
    "max_concurrency": 8,
    "steps": [
      {
        "id": "find",
        "tool": "search",
        "args": { "query": "rust redb crate", "limit": 3 }
      },
      {
        "id": "docs_lookup",
        "tool": "docs",
        "args": { "target": "redb", "ecosystem": "docsrs", "query": "Table" },
        "depends_on": ["find"]
      }
    ]
  }
}
```

Sample output (`compact: true`):

```text
[find] search (ok 412ms): 1. redb - Rust https://docs.rs/redb/latest/redb/ ...
[docs_lookup] docs (ok 285ms): # redb Table ...
batch: 2 ok, 0 failed, 0 skipped (698ms)
```

### `config.toml` Toggles

`batch` delegates to each step's underlying tool, so individual feature toggles under `[features.*]` govern what can run.

```toml
[features.search]
enabled = true
batch = true
```

### Caching, Rate Limits & Self-Healing Errors

- Hard cap: `MAX_BATCH_STEPS = 32`.
- Default global concurrency: `DEFAULT_BATCH_CONCURRENCY = 8` (configurable `1..=16` via `max_concurrency` in MCP JSON).
- Per-host guard: `MAX_CONCURRENT_PER_HOST = 2` with `50 ms` minimum spacing between consecutive requests to the same host.
- Partial failures never abort the whole graph: failed steps record `status: "failed"` and their dependents record `status: "skipped"`.

Example self-healing error envelope (`--json`):

```json
{
  "error": "invalid batch spec",
  "why": "steps must contain between 1 and 32 entries.",
  "suggestion": "Pass a valid JSON object with a non-empty `steps` array or `@file.json`.",
  "example": "bs batch '{\"steps\":[{\"id\":\"s1\",\"tool\":\"search\",\"args\":{\"query\":\"rust\"}}]}'"
}
```

### Honest Zero-Key Boundaries

`bs batch` requires no external workflow engine or API keys. Its reliability depends on the underlying tools you invoke; if a public site rate-limits requests despite per-host spacing, that step fails cleanly while unrelated steps complete.

### FAQs

**How many steps can run in one `bs batch` call?**
Up to 32 steps, with up to 16 concurrent steps across distinct hosts (default 8) and at most 2 concurrent requests per host.

**What happens when one step in the DAG fails?**
Its downstream `depends_on` steps are marked `skipped`, while all independent branches still execute and return their output.

**Can I load a batch workflow from disk?**
Yes. Prefix the path with `@`, for example `bs batch @workflow.json --json`.

Back to [Docs Index](README.md).
