# Free Tiers, Student & Startup Credits Directory (`bs free`)

`bs free` searches an embedded offline catalog of 80+ curated free tiers and developer, student, and startup credit programs across five audiences: `dev`, `students`, `startups`, `opensource`, and `designers`. It includes `--stack` zero-cost starter recommendations and `--compare` Markdown tables with zero network requests and zero API keys.

Back to [Docs Index](README.md) · [Startups](startups.md) · [Sponsors](sponsors.md)

## Part 1 — Marketing Overview

Cloud bills add up quickly when you are learning, shipping a side project, or maintaining an open-source library. Many hosting, database, email, and design platforms offer generous free tiers or student and startup credits, but their terms sit buried on pricing pages or scattered across outdated community threads.

Beast Search makes those programs searchable in seconds. Filter by audience or category, generate a ready-to-launch zero-cost starter stack, or compare providers side by side before ever entering a credit card.

Who it's for:

- **Students & learners** finding verified free credits and developer packs for coursework and projects.
- **Indie developers & open-source maintainers** picking sustainable zero-cost hosting, databases, and tooling.
- **Early-stage founders & designers** comparing startup perks without wading through sponsored roundup sites.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs free / MCP: free"] --> Filter["Category / Subcategory Filter (offline)"]
    Filter --> Index["80+ Embedded Free Tiers & Startup Credits (CC BY 4.0)"]
    Index --> Mode{"Output Mode"}
    Mode -->|"--stack"| Stack["Zero-Cost Starter Stack Recommender"]
    Mode -->|"--compare"| Cmp["Markdown Comparison Table"]
    Mode -->|"default"| List["Limit Cap (--limit, max 100)"]
    Stack --> Out["Text or --json Output"]
    Cmp --> Out
    List --> Out
```

### CLI Syntax & Flags

```text
bs free [query] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[query]` | none | Free-text search query. |
| `--category <cat>` | none | Audience filter: `dev`, `students`, `startups`, `opensource`, or `designers`. |
| `--subcategory <subcat>` | none | Optional subcategory filter. |
| `--stack` | `false` | Recommend a zero-cost starter stack across free-tier slots. |
| `--compare` | `false` | Render a Markdown comparison table across matching free-tier offerings. |
| `--limit <n>` | `25` | Maximum results (clamped to `1..=100`). |
| `--json` | `false` | Emit structured JSON output. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`) apply.

### Examples

```bash
bs free hosting --category dev --limit 5
bs free --category startups --limit 15 --json
bs free --stack
bs free database --compare
```

### MCP Tool

Tool name: `free` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog). Runs offline (`openWorldHint: false`).

**Request:**

```json
{
  "name": "free",
  "arguments": {
    "query": "hosting",
    "category": "dev",
    "limit": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "items": [
    {
      "category": "dev",
      "subcategory": "hosting",
      "name": "Cloudflare Pages",
      "description": "Static and edge web hosting",
      "limits": "Unlimited bandwidth, 500 builds/month",
      "url": "https://pages.cloudflare.com/"
    }
  ]
}
```

### `config.toml` Toggles

```toml
[features.design]
enabled = true
free = true
```

### Caching, Rate Limits & Self-Healing Errors

- All entries are embedded directly in the `bs` binary, so queries run offline with zero rate limits.
- Passing an unrecognized `--category` returns a structured `ErrorEnvelope` listing the five valid values (`dev`, `students`, `startups`, `opensource`, `designers`).

### Attribution & Zero-Key Boundaries

- **CC BY 4.0 Attribution:** Startup credits catalog entries (`--category startups`) incorporate curated data attributed under **CC BY 4.0** to `startupcredits.fyi` (see [`NOTICE`](../NOTICE)).
- Completely offline and zero-key.
- Free-tier quotas, credits, and eligibility rules change over time; always confirm current limits on the vendor's official page before relying on them in production.

### FAQs

**Which audience categories are supported?**
`dev`, `students`, `startups`, `opensource`, and `designers`.

**Does `bs free` require an internet connection?**
No. The catalog is embedded directly in `bs`.

[Docs Index](README.md)
