# Startups, Investors & Grants — Sponsors (`bs sponsors`)

Beast Search (`bs sponsors` or `bs startups --mode sponsors`) finds public sponsors, open-source backers, event funders, and foundation grantmakers with zero API keys, logins, or anti-bot bypasses.

Back to [Docs Index](README.md) · [Startups](startups.md) · [Investors](investors.md) · [Free Tiers & Credits](free.md)

## Part 1 — Marketing Overview

Open-source maintainers, conference organizers, and podcast producers spend hours chasing down who actively funds projects in their space. Much of that information is already public — inside OpenCollective ledgers, GitHub Sponsors pages, event JSON-LD metadata, and IRS Form 990 nonprofit filings — just spread across five incompatible sites.

`bs sponsors` gathers those public funding signals in one pass. Supply a topic, an optional project handle, or a public event link to discover documented backers, sponsors, and nonprofit funders—plus ready-made search suggestions when direct hits are sparse.

**Who uses `bs sponsors`:**
- **Open-source maintainers** identifying organizations that actively fund projects in their ecosystem.
- **Conference & community organizers** building credible sponsor shortlists without buying gated contact lists.
- **Researchers & grant seekers** mapping verifiable nonprofit grantmakers from public filings.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs sponsors / MCP: sponsors"] --> Paths["5 Public Zero-Key Signal Paths"]
    Paths --> OC["OpenCollective GraphQL v2 (BACKER / totalDonations)"]
    Paths --> GH["GitHub Sponsors HTML Parser"]
    Paths --> LD["Event / Podcast JSON-LD (Event.sponsor / funder)"]
    Paths --> PP["ProPublica Nonprofit Explorer v2 (IRS Form 990)"]
    Paths --> Dorks["Press / CFP Prospectus Query Builders"]
    OC --> Out["Merge, press_queries[], warnings[] (Text or --json)"]
    GH --> Out
    LD --> Out
    PP --> Out
    Dorks --> Out
```

### Zero-Key Signal Sources

| Source | Endpoint / Method | Notes |
| :--- | :--- | :--- |
| **OpenCollective GraphQL v2** | `POST https://api.opencollective.com/graphql/v2` | Queries zero-key `BACKER` donations and `totalDonations` (skips deprecated `/members/*.json`). |
| **GitHub Sponsors (HTML)** | `https://github.com/sponsors/<handle>` | Public HTML parser only; never calls unauthenticated `api.github.com/graphql`. |
| **Event / Podcast JSON-LD** | Schema.org `Event.sponsor` / `Event.funder` | Inspects supplied event URLs plus `/sponsors` and `/partners` link heuristics. |
| **ProPublica Nonprofit Explorer v2** | `projects.propublica.org/nonprofits/api/v2/search.json` | IRS Form 990 foundation funder search. |
| **Press / CFP Query Builders** | Deterministic search dorks | Emits `"proud sponsor"`, `"sponsored by"`, and `filetype:pdf "sponsorship prospectus"` queries when direct hits are sparse. |

### CLI Syntax & Flags

```bash
bs sponsors "<QUERY>" [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Project, organization, conference, or topic name. |
| `--handle <SLUG>` | none | Optional OpenCollective slug / GitHub Sponsors handle (leading `@` stripped automatically). |
| `--url <URL>` | none | Optional public `https://` event or podcast URL to parse for JSON-LD sponsors. |
| `--limit <N>` | `10` | Maximum sponsor hits returned (`1..=100`). |
| `--json` | `false` | Emit structured JSON output including `press_queries[]` and `warnings[]`. |

You can also delegate via `bs startups "<QUERY>" --mode sponsors`.

### Examples

```bash
bs sponsors "rust foundation" --limit 10
bs sponsors "babel" --handle babel --limit 10 --json
bs sponsors "kubecon" --url https://events.linuxfoundation.org/ --limit 10 --json
bs startups "open source devtools" --mode sponsors --limit 5 --json
```

### MCP Tool

Tool name: `sponsors` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog).

**Request:**

```json
{
  "name": "sponsors",
  "arguments": {
    "query": "babel",
    "handle": "babel",
    "limit": 10
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "query": "babel",
  "sponsors": [
    {
      "name": "Example Sponsor",
      "source": "opencollective",
      "total_donations": 25000
    }
  ],
  "press_queries": ["\"babel\" \"proud sponsor\""],
  "warnings": []
}
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Supplied event URLs pass through `bs-core` SSRF validation and redirect re-validation.
- **Rate Limits:** Public HTML and GraphQL endpoints apply polite limits; if one source fails or throttles, `warnings[]` records the issue while remaining sources still populate output.
- **Self-Healing Errors:** Invalid flags or non-HTTPS `--url` values return an `ErrorEnvelope`:

```json
{
  "error": "invalid --url scheme",
  "did_you_mean": "https://",
  "retry_example": "bs sponsors \"kubecon\" --url https://events.linuxfoundation.org/ --json",
  "hint": "Pass a public https:// event or podcast URL."
}
```

### Honest Zero-Key Boundaries

- Only publicly disclosed sponsor relationships, OpenCollective backer records, event JSON-LD, and IRS Form 990 nonprofit filings are returned.
- Private sponsorship pricing decks, unannounced deals, and gated marketplace contact lists are not collected.
- All event URLs pass through `bs-core` SSRF validation and redirect re-validation.

### FAQs

**Does `bs sponsors` call GitHub's GraphQL API?**
No. It parses public HTML from `github.com/sponsors/<handle>` only, avoiding unauthenticated GraphQL auth errors.

**Can I pass `@babel` to `--handle`?**
Yes. Any leading `@` is stripped automatically.

[Docs Index](README.md)
