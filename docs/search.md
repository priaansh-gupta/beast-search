# Beast Search `search` and `search-batch`: Zero-Key Web Meta-Search

`bs search` runs a concurrent meta-search query across public search engines and returns deduplicated titles, URLs, and snippets with no API keys required. `bs search-batch` runs up to five queries in sequence and returns per-query deduplicated results in one call.

## Part 1 — Marketing Overview

Finding reliable web links from a terminal or inside an AI assistant usually means registering for a paid search API key, tracking monthly quotas, and rotating credentials. When a single engine throttles a request or returns thin results, scripts break and agent workflows stall.

`bs search` is an open-source web search MCP server and CLI built around zero API key access in a single Rust binary (`26.647 MiB`, `54.16 ms` warm startup). You ask a question once, and Beast Search queries multiple public engines concurrently, deduplicates overlapping URLs, and returns compact text or structured JSON. In live `v0.2.0` benchmarks (`bs bench --search`), it reached **`29 / 30` (`96.67%`)** authoritative-domain accuracy at `0.7565 s` median latency and `20.57 MiB` RSS.

Developers, researchers, and AI agents use `bs search` to ground answers in current web pages before fetching full content with `bs fetch`. When you need to explore several related angles at once, `bs search-batch` runs up to five queries in a single command to save round trips. It replaces single-provider search wrappers for everyday technical lookups, documentation discovery, and lightweight automation under `AGPL-3.0-only` (with commercial dual licensing available via `CLA.md`).

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    Q["Query / Queries (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["MCP tool: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (concurrent engines)"]
    MCP --> ENG
    ENG --> COOLDOWN["Per-engine cooldown & retry guard"]
    COOLDOWN --> DEDUP["Deduplicate & RRF/rank hits"]
    DEDUP --> FMT["Text (500-char snippets) or JSON"]
```

### CLI Syntax & Flags

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<QUERY>` | required | Search query string. |
| `--limit <N>` | `8` | Maximum number of results (`1..=20`). |
| `--json` | `false` | Emit structured JSON instead of plain-text output. |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<QUERIES>` | required | One to five search queries (`1..=5`). |
| `--limit <N>` | `8` | Maximum number of results per query (`1..=20`). |
| `--json` | `false` | Emit structured JSON instead of plain-text output. |

Global compaction flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply to plain-text output.

### Input Forms

- Standard keywords: `bs search "tokio select cancel safety"`
- Domain scoping via standard search syntax: `bs search "async trait site:docs.rs"`
- MCP `scope` parameter: when `scope` looks like a hostname (for example `docs.rs`), Beast Search automatically appends `site:docs.rs` to the query.
- Unsupported bang syntax (`!!`) is rejected early with a clear error rather than sending broken queries upstream.

### MCP Tools & JSON Examples

`search` is enabled in every MCP mode (`lean`, `discover`, `full`, `custom`). `search_batch` is available in `full` mode, `discover`, or when listed in `custom` mode.

Call `search`:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

Sample output (plain text returned by the MCP tool):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

Call `search_batch`:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### `config.toml` Toggles

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

Update via CLI:

```bash
bs config set features.search.safe_search true
```

### Caching, Rate Limits & Self-Healing Errors

- Search queries are bounded to `1..=20` results (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`), and `search_batch` accepts at most `5` queries per call (`MAX_BATCH_QUERIES = 5`).
- Snippets are collapsed and truncated to `500` characters (`MAX_SNIPPET = 500`) to keep outputs predictable for AI context windows.
- If an upstream engine fails, other engines continue; if every engine returns nothing, Beast Search reports which engines failed and why.

Example self-healing error envelope (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### Honest Zero-Key Boundaries

Because `bs search` queries public search endpoints without API keys, individual engines can occasionally rate-limit shared IPs or return zero hits for overly narrow queries. Use `bs search-batch` sparingly (up to 5 queries) and pair it with `bs fetch` to read authoritative pages directly.

### FAQs

**Does `bs search` need a Google, Bing, or Brave API key?**
No. It queries public engines concurrently with zero API keys or signup steps.

**How many queries can I run in `bs search-batch`?**
Up to 5 queries per command, with 1 to 20 results returned per query.

**How do I restrict results to one website?**
Use `site:example.com` in your CLI query, or pass `"scope": "example.com"` in the MCP `search` tool.

Back to [Docs Index](README.md).
