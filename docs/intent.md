# Community Intent & Pain-Point Discovery (`bs intent`)

Beast Search (`bs intent`) finds user pain points, product alternatives, how-to questions, and comparisons across public communities within a configurable recency window. It helps product teams and founders hear real objections without paying for market-research SaaS.

Back to [Docs Index](README.md) · [Doomscroll](doomscroll.md) · [Communities](communities.md) · [Reddit](reddit.md)

## Part 1 — Marketing Overview

Before building a feature or launching a product, you want to know what people actually complain about, what alternatives they switch to, and where existing guides fall short. Doing that by hand means guessing dozens of search queries and filtering out stale threads from years ago.

Beast Search structures those lookups by user intent—pain points, alternatives, how-to questions, or comparisons—and focuses on recent community discussions so you spot real, current demand in seconds.

Who it's for:

- **Indie hackers & founders** validating product ideas from real, recent user complaints.
- **Product managers** spotting switching triggers and recurring friction across public forums.
- **Technical writers & growth teams** uncovering high-signal questions without pricey research suites.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs intent / MCP: intent"] --> Expand["Intent Query Builder<br/>(alternative | pain | howto | comparison)"]
    Expand --> Days["Recency Window (--days, default 90)"]
    Days --> Sources["Public Community & Web Sources<br/>(HN, Reddit, Forums, Web)"]
    Sources --> Filter["Deduplicate, Filter & Summarize"]
    Filter --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```bash
bs intent <TOPIC> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<TOPIC>` | required | Product, technology, or problem domain. |
| `--kind <KIND>` | all kinds | Intent kind (`alternative`, `pain`, `howto`, `comparison`). |
| `--days <N>` | `90` | Preferred recency window in days. |
| `--limit <N>` | `20` | Maximum results. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs intent "notion" --kind alternative --days 60 --limit 10
bs intent "kubernetes networking" --kind pain --json
bs intent "postgres vs sqlite" --kind comparison --days 180
```

### MCP Tool

Tool name: `intent` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "intent",
  "arguments": {
    "topic": "notion",
    "limit": 10
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Switching from Notion to local-first Markdown apps",
    "kind": "alternative",
    "url": "https://example.com/thread/123",
    "snippet": "Looking for a fast offline alternative with plain files."
  }
]
```

### `config.toml` Toggles (Customizability)

```toml
[features.social]
enabled = true
intent = true
```

```bash
bs config set features.social.intent false
```

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Thread pages fetched afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Community queries run under bounded concurrency to respect upstream search and forum limits. If an upstream source emits `auth_required` (such as anonymous Reddit throttling), remaining public sources still return hits.
- **Self-Healing `ErrorEnvelope`:** Typo suggestions use Damerau-Levenshtein matching:

```text
error: unrecognized subcommand 'intnt'
hint: did you mean 'bs intent'?
```

- **BYOK & Auth Notes:** Zero API keys, cookies, or personal browser profiles required.

### Honest Zero-Key Boundaries

- Only public community threads and indexed web discussions are queried.
- Private Slack/Discord communities, closed support tickets, and gated review exports are not accessed.
- `--days` is a preferred recency window; results depend on whether upstream sources expose publish timestamps.

### FAQs

**What values does `--kind` accept?**
`alternative`, `pain`, `howto`, or `comparison`. Omit it to cast a wider net.

**Does `bs intent` require any API keys?**
No. It runs entirely zero-key.

**How recent are the default results?**
It defaults to `--days 90`. Lower it (for example `--days 30`) for faster-moving topics.
