# News & Economic Calendar (`bs news`)

Beast Search (`bs news`) aggregates tech and global headlines across **258 verified RSS/Atom feeds in 33 countries**, plus Hacker News, Lobsters, Product Hunt, Dev.to, Hashnode, Google News RSS, custom feeds, and the Forex Factory economic calendar—with zero API keys.

Back to [Docs Index](README.md) · [Doomscroll](doomscroll.md) · [Intent](intent.md) · [Communities](communities.md)

## Part 1 — Marketing Overview

Keeping up with engineering news, local headlines, and macro events usually means juggling five aggregator sites, an RSS reader, and a financial calendar cluttered with ads. Paid news APIs charge per request for feeds that are already published freely as RSS or JSON.

`bs news` unifies those feeds inside one fast command. Pull top tech stories with a topic query, track your own custom RSS/Atom URLs, grab country-specific Google News headlines, or check high-impact USD and EUR releases from Forex Factory.

Developers, founders, macro analysts, and AI research agents use `bs news` for zero-key headline discovery and clean text or JSON output instead of maintaining bloated news dashboards and fragile feed scripts.

**Who uses `bs news`:**
- **Software engineers & founders** tracking launches, security incidents, and ecosystem releases.
- **Analysts & traders** filtering high-impact Forex Factory macro releases by currency and impact.
- **AI agents & automations** consuming compact, deduplicated news streams without bloated dashboards.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs news / MCP: news"] --> Router["Source Fan-Out"]
    Router --> Tech["HN / Lobsters / Product Hunt<br/>Dev.to / Hashnode"]
    Router --> GN["Google News RSS<br/>(country / topic / --local)"]
    Router --> Catalog["258 Verified RSS/Atom Feeds<br/>(32 countries + global topics)"]
    Router --> Custom["Custom --feed URLs"]
    Router --> FF["Forex Factory Calendar<br/>(--currency / --impact)"]
    Tech --> Norm["Merge, Deduplicate & 429 Retry-After"]
    GN --> Norm
    Catalog --> Norm
    Custom --> Norm
    FF --> Norm
    Norm --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```bash
bs news [QUERY] [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `[QUERY]` | optional | Topic or keywords (optional for `--source forexfactory`, `--topic`, `--feed`, or `--local`). |
| `--source <LIST>` | all default sources | Filter sources (`hn`, `lobsters`, `producthunt`, `devto`, `hashnode`, `google`, `forexfactory`). Repeatable or comma-separated. |
| `--feed <URL>` | none | Additional RSS/Atom feed URL (repeatable). |
| `--country <ISO2>` | none | ISO-2 country code for Google News RSS (for example `US`, `IN`, `GB`, `DE`, `CH`, `NL`, `SE`, `SG`, `KR`). |
| `--topic <TOPIC>` | none | Google News topic (`world`, `nation`, `business`, `technology`, `entertainment`, `sports`, `science`, `health`, `finance`). |
| `--currency <CODE>` | none | Currency filter for Forex Factory economic calendar (for example `USD`, `EUR`). |
| `--impact <LEVEL>` | none | Impact filter for Forex Factory (`High`, `Medium`, `Low`, `Holiday`). |
| `--local` | `false` | Auto-detect country for local Google News RSS headlines. |
| `--limit <N>` | `10` | Maximum items to return. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### `v0.4.0` News Intelligence (`bs-news`)

In `v0.4.0`, `bs news` expands beyond RSS/Atom with zero-key intelligence feeds:

- **global news feeds** — Geopolitical and global situation headline aggregation patterns.
- **real-time headlines** — Real-time multi-source breaking-news feeds.
- **trend detection** — Cross-source trending topic detection and ranking heuristics.
- **GDELT** — Zero-key global event and news tone feed integration.
- **258 live-verified RSS/Atom feeds** across **32 countries** plus global topics (`ai`, `business`, `crypto`, `finance`, `forex`, `health`, `markets`, `science`, `sports`, `technology`, `world`), adding verified coverage for `CH`, `NL`, `SE`, `SG`, `KR`, and forex/central-bank feeds.
- **OPML 2.0 import** lets teams bring existing feed bundles into local workflows.

### Examples

```bash
bs news "rust async" --source hn,lobsters --limit 10
bs news --local --topic technology --limit 8
bs news --source forexfactory --currency USD --impact High --json
bs news --feed https://blog.rust-lang.org/feed.xml --limit 5
```

### MCP Tool

Tool name: `news` (available in `full` — 43 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "news",
  "arguments": {
    "sources": ["forexfactory"],
    "currency": "USD",
    "impact": "High",
    "limit": 10
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Non-Farm Employment Change",
    "source": "forexfactory",
    "currency": "USD",
    "impact": "High",
    "date": "2026-01-09"
  }
]
```

### `config.toml` Toggles (Customizability)

```toml
[features.social]
enabled = true
news = true
```

```bash
bs config set features.social.news false
```

### Caching, Rate Limits & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Article URLs read later via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** RSS/Atom and public aggregator endpoints are queried once per invocation with bounded timeouts; HTTP `429` handling surfaces `Retry-After` hints cleanly.
- **Self-Healing `ErrorEnvelope`:** Mistyped subcommands return fuzzy suggestions and actionable retry hints:

```text
error: unrecognized subcommand 'new'
hint: did you mean 'bs news'?
```

- **BYOK & Auth Notes:** Zero API keys or cookies required.

### Honest Zero-Key Boundaries

- Only public RSS/Atom feeds and open tech/economic endpoints are queried.
- Paywalled article bodies behind subscriber walls are not bypassed.
- `--local` infers country from system locale/region metadata and may fall back to global headlines if unavailable.

### FAQs

**Can I run `bs news` without a search query?**
Yes, when using `--source forexfactory`, `--topic`, `--feed`, or `--local`.

**Does it support custom RSS or Atom feeds?**
Yes. Pass one or more `--feed <URL>` flags to include any public RSS/Atom feed.

**How do I filter economic calendar events to major releases?**
Combine `--source forexfactory` with `--impact High` and an optional `--currency USD`.
