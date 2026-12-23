# Startups, Investors & Grants (`bs startups`)

Beast Search (`bs startups`) searches startup launches, funding intelligence, funded companies, curated launch directories, sponsors, and investor signals with zero API keys. Use `--mode launches|funding|funded|launch|sponsors|investors` to switch workflows from one unified command.

Back to [Docs Index](README.md) · [Investors](investors.md) · [Sponsors](sponsors.md) · [Free Tiers & Credits](free.md)

## Part 1 — Marketing Overview

Tracking early-stage startups normally requires jumping between YC's directory, Hacker News Show HN, Product Hunt, SEC filings, and sponsor pages — or paying steep annual contracts for commercial startup databases.

`bs startups` unifies all of those public signals in one zero-key command. Switch modes to scan public launches, surface funding announcements, check funded companies, browse curated launch directories, discover project sponsors, or look up public investors—and narrow results by cohort when needed.

**Who uses `bs startups`:**
- **Founders** mapping competitors, launch directories, and active funders in their market.
- **Engineers & early adopters** discovering newly launched developer tools and open-source products.
- **Grant seekers & product analysts** tracking funding activity without expensive commercial startup databases.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs startups / MCP: startups"] --> Mode{"--mode"}
    Mode -->|"launches"| FanOut["Concurrent Fan-Out: YC (--batch), Show HN, Product Hunt"]
    Mode -->|"funding / funded"| Fund["Funding & Funded Company Signals"]
    Mode -->|"launch"| Dir["Curated Launch Directories (CC BY 4.0)"]
    Mode -->|"sponsors"| Sp["Delegate to bs sponsors"]
    Mode -->|"investors"| Inv["Delegate to bs investors"]
    FanOut --> Merge["Merge and Normalize"]
    Fund --> Merge
    Dir --> Merge
    Sp --> Merge
    Inv --> Merge
    Merge --> Out["Plain Text or --json Output"]
```

### CLI Syntax & Flags

```bash
bs startups <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Startup name, sector, or keyword. |
| `--mode <MODE>` | `launches` | Mode selector: `launches`, `funding`, `funded`, `launch` (curated launch directories), `sponsors` (delegates to [`bs sponsors`](sponsors.md)), or `investors` (delegates to [`bs investors`](investors.md)). |
| `--batch <CODE>` | none | Optional YC batch filter (for example `W24`). |
| `--limit <N>` | `10` | Maximum results per directory. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`) also apply.

### Examples

```bash
bs startups "developer tools" --mode launches --limit 5
bs startups "ai agent" --batch W24 --json
bs startups "seed round rust" --mode funding --limit 8
bs startups "local-first database" --mode funded --limit 8
bs startups "saas" --mode launch --limit 10
bs startups "open source devtools" --mode sponsors --limit 5 --json
bs startups "fintech" --mode investors --limit 10 --json
```

### MCP Tool

Tool name: `startups` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog).

**Request:**

```json
{
  "name": "startups",
  "arguments": {
    "query": "developer tools",
    "mode": "launches",
    "limit": 8
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "name": "Example DevTool",
    "source": "yc",
    "batch": "W24",
    "description": "Fast local testing infrastructure.",
    "url": "https://www.ycombinator.com/companies/example-devtool"
  }
]
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Startup homepages fetched afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Each directory is queried once per call with bounded concurrency. If one directory throttles, remaining directories still populate results. Delegated `investors` calls obey SEC EDGAR's `>=110ms` pacing and contactable `User-Agent`.
- **Self-Healing Errors:** Misspelled subcommands or invalid `--mode` values return an `ErrorEnvelope` with `did_you_mean`, `retry_example`, and `hint`:

```json
{
  "error": "unrecognized subcommand 'startup'",
  "did_you_mean": "startups",
  "retry_example": "bs startups \"developer tools\" --mode launches --limit 5",
  "hint": "Valid modes: launches, funding, funded, launch, sponsors, investors."
}
```

### Attribution & Zero-Key Boundaries

- **CC BY 4.0 Attribution:** Curated launch directory entries (`--mode launch`) incorporate data attributed under **CC BY 4.0** to `victor-studios/launch-directories` (see [`NOTICE`](../NOTICE)).
- Only public launch, funding announcement, directory, sponsor, and filing listings are returned.
- Private cap tables, confidential investor terms, and revenue figures from paid databases are not included.

### FAQs

**Can I filter by a specific YC batch?**
Yes. Pass `--batch W24` (or another batch code like `S23` or `F24`).

**Do I need a Product Hunt developer token?**
No. All launch directories use zero-key public lookups.

**How does `bs startups` relate to `bs investors`, `bs sponsors`, and `bs free`?**
`--mode sponsors` and `--mode investors` delegate directly to [`bs sponsors`](sponsors.md) and [`bs investors`](investors.md). For startup cloud credits and grants, see [`bs free --category startups`](free.md).

[Docs Index](README.md)
