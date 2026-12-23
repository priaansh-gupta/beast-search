# Patent Search (`bs patents`)

Beast Search (`bs patents`) queries zero-key public Google Patents results by keyword, assignee, or inventor directly from the CLI. It outputs structured patent titles, identifiers, snippets, and direct links without requiring a commercial IP database subscription.

Back to [Docs Index](README.md) · [Papers](papers.md) · [Datasets](dataset.md)

## Part 1 — Marketing Overview

Prior-art checks and competitive IP tracking are tedious inside browser UIs and expensive through enterprise patent platforms. For solo inventors, hardware startups, and product engineers, paying thousands of dollars a year for an IP research seat just to scan published filings is overkill.

`bs patents` gives you a fast command-line lookup over public Google Patents data. Type a technology keyword, an inventor's name, or a company assignee and get structured records you can read immediately or pipe into JSON scripts.

It replaces repetitive browser searches and lightweight custom scrapers when you need quick prior-art scans, landscape checks, or patent links to attach to a technical spec.

**Who uses `bs patents`:**
- **Solo inventors & hardware startups** running fast prior-art checks without costly enterprise IP seats.
- **Product & R&D engineers** scanning published filings by technology keyword, company assignee, or inventor.
- **Analysts & research assistants** attaching structured patent links directly to technical specs and briefs.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs patents"] --> Query["Query Builder (keyword, assignee:, inventor:)"]
    Query --> GP["Google Patents Public Endpoint (SSRF-safe)"]
    GP --> Parse["HTML / Metadata Parser"]
    Parse --> Out["Plain Text or --json Output"]
```

### CLI Syntax & Flags

```bash
bs patents <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Patent search query (keyword, `assignee:`, or `inventor:`). |
| `--limit <N>` | `10` | Maximum results to return. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`) also apply.

### Examples

```bash
bs patents "solid state battery electrolyte" --limit 10
bs patents "assignee:NVIDIA ray tracing" --json
bs patents "inventor:Nakamoto peer-to-peer" --limit 5
```

### MCP Tool

There is currently no dedicated `patents` tool registered in `bs mcp`. From an MCP client in `lean`, `full`, or `discover` mode, you can either run `bs patents` via shell or call the `search` tool scoped to `patents.google.com` followed by `fetch` on the returned patent URL.

```json
{
  "name": "search",
  "arguments": {
    "query": "solid state battery electrolyte",
    "scope": "patents.google.com",
    "limit": 8
  }
}
```

### `config.toml` Toggles

`bs patents` has no dedicated sub-toggle in `config.toml`. Standard output preferences apply:

```toml
[output]
json = false
lean = true
ansi = true
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** Patent pages fetched afterward via MCP `fetch` are cached in `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Keep `--limit` modest when scripting repeated queries so Google Patents does not rate-limit your IP.
- **Self-Healing Errors:** Running `bs patent "lidar"` returns an `ErrorEnvelope`:

```json
{
  "error": "unrecognized subcommand 'patent'",
  "did_you_mean": "patents",
  "retry_example": "bs patents \"lidar\" --limit 10",
  "hint": "Use bs patents for public Google Patents search."
}
```

### Legal Open-Access & Zero-Key Boundaries

- Only legal, publicly published Google Patents listings and metadata are queried — zero paywalled or unauthorized sources.
- Proprietary legal-status analytics, family valuation scores, and litigation dockets from paid IP suites are not included.
- Full claims text requires fetching the individual public patent URL returned in the results.

### FAQs

**Do I need a Google Cloud API key for `bs patents`?**
No. It uses zero-key public Google Patents lookup.

**Can I filter by assignee or inventor?**
Yes. Standard Google Patents query operators such as `assignee:` and `inventor:` can be placed inside the quoted query string.

[Docs Index](README.md)
