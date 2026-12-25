# Job Search (`bs jobs`)

Beast Search (`bs jobs`) queries public Applicant Tracking System (ATS) APIs, free remote job feeds, and regional job boards from a single zero-key CLI command and MCP tool. It returns structured listings with role titles, locations, and direct application links without requiring a LinkedIn account or paid aggregator API.

Back to [Docs Index](README.md) · [Hunter](hunter.md) · [Communities](communities.md) · [APIs](apis.md)

## Part 1 — Marketing Overview

Job hunting and recruiting research usually mean jumping between dozens of company career pages, noisy aggregator sites, and login walls. Commercial job APIs often charge monthly subscriptions just to return listings that companies already publish publicly on their own sites.

Beast Search skips the middlemen. Search by role or company to pull fresh openings directly from public hiring systems, free remote feeds, and regional job boards—with direct application links, zero accounts, and zero aggregator repost noise.

Who it's for:

- **Engineers & job seekers** finding direct, fresh openings without login walls or expired reposts.
- **Founders** benchmarking competitor hiring velocity and open roles across public boards.
- **Recruiting & research teams** building structured shortlists with zero subscription API bills.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs jobs / MCP: jobs"] --> Gate{"config.toml<br/>features.jobs"}
    Gate --> Router["3-Tier Job Router"]
    Router -->|"ats = true"| T1["Tier 1: 10 Public ATS APIs<br/>(Greenhouse, Lever, Ashby, ...)"]
    Router -->|"feeds = true"| T2["Tier 2: 7 Free Remote Feeds"]
    Router -->|"regional = true"| T3["Tier 3: 100+ Regional Boards"]
    T1 --> Merge["Deduplicate, Filter & Limit"]
    T2 --> Merge
    T3 --> Merge
    Merge --> Comp["Output Compaction<br/>(--text-only / --max-chars / --budget-tokens)"]
    Comp --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```bash
bs jobs [QUERY] [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `[QUERY]` | optional | Role or keyword query (optional when `--company` is set). |
| `--company <VALUE>` | none | Target a specific company name or careers URL (Tier 1 ATS lookup). |
| `--country <CODE>` | none | Country code filter (for example `US`, `IN`, `UK`, `DE`). |
| `--region <REGION>` | none | Region filter (`global`, `india`, `europe`, `apac`, `americas`, `mena`, `africa`). |
| `--remote` | `false` | Filter to remote positions only. |
| `--ats-only` | `false` | Query Tier 1 direct ATS APIs only. |
| `--feeds-only` | `false` | Query Tier 2 free remote feeds only. |
| `--limit <N>` | `15` | Maximum job listings to return. |
| `--json` | `false` | Emit structured JSON output. |

Global output compaction flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs jobs "rust engineer" --remote --limit 10
bs jobs --company "stripe" --json
bs jobs "backend" --region europe --ats-only
```

When `--company` is provided, `bs jobs` accepts either a plain company name (slug lookup across supported ATS platforms) or a full careers URL pointing at a company board.

### Jobs `v2` Capabilities (`v0.4.0`)

- **120 Dedicated Pure-Rust ATS Parsers:** Covers major hiring systems directly alongside **399 cataloged zero-key multi-board specs** and a universal `schema.org/JobPosting` JSON-LD extractor.
- **Zero-LLM JD/Resume Match Scorer:** Deterministic keyword and facet overlap scoring with zero LLM API calls.
- **RFC 4180 CSV Export:** Clean spreadsheet-ready CSV serialization for shortlists and analytics.
- **curated tech job feed JSON Feed:** Zero-key tech internship and new-grad listings.
- **Deterministic Facets & `bs jobs --analyze`:** Structured role, seniority, location, and skill breakdowns without hallucinated fields.

### MCP Tool

Tool name: `jobs` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "jobs",
  "arguments": {
    "query": "rust engineer",
    "region": "global",
    "remote": true,
    "limit": 10
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Senior Rust Engineer",
    "company": "Example Corp",
    "location": "Remote",
    "remote": true,
    "source": "greenhouse",
    "url": "https://boards.greenhouse.io/example/jobs/123456"
  }
]
```

### `config.toml` Toggles

All `jobs` toggles default to `true`:

```toml
[features.jobs]
enabled = true
ats = true
feeds = true
regional = true
```

Update them from the CLI:

```bash
bs config set features.jobs.regional false
```

### Rate Limits, Caching & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP executions share the server `WorkLimiter` semaphore (4 concurrent calls). Pages read later via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Public ATS APIs and free feeds are queried with bounded concurrency and per-host politeness to reduce upstream HTTP `429` responses.
- **Self-Healing Errors:** Typo suggestions use Damerau-Levenshtein matching, and structured MCP/CLI failures return an `ErrorEnvelope` with `did_you_mean`, `retry_example`, and `hint`:

```text
error: unrecognized subcommand 'job'
hint: did you mean 'bs jobs'?
```

- **BYOK & Auth Notes:** No API keys, cookies, or personal browser profiles are used.

### Honest Zero-Key Boundaries

- `bs jobs` only reads public ATS endpoints, open remote feeds, and accessible regional boards.
- Closed platforms behind mandatory logins (such as private recruiter portals) are not scraped.
- Salary bands and applicant counts are included only when the upstream public feed provides them.

### FAQs

**Does `bs jobs` require API keys?**
No. All three tiers use public zero-key ATS APIs, free feeds, and open regional job boards.

**Can I search only one company's open roles?**
Yes. Pass `--company <name-or-url>` (optionally with `--ats-only`) to query Tier 1 ATS endpoints directly.

**How do I keep results small for an AI agent?**
Pass `--limit 5` with `--text-only` or `--budget-tokens 1500` to trim redundant formatting.
