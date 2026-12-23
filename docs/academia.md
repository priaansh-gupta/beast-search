# Universities & Scholarships (`bs academia`)

Beast Search (`bs academia`) provides zero-key discovery for **global universities (with public/private classification via Wikidata), scholarships (with `.ics` calendar export), entrance exams (with optional live-date checks), exchange programs, regional registries, and 10 official student visa portals** (including live GOV.UK Content API JSON). It pairs cleanly with [`bs papers`](papers.md) and [`bs books`](books.md) for legal open-access `--extract` and `--download` workflows.

Back to [Docs Index](README.md) · [Travel, Visas & Maps](visas.md) · [Papers](papers.md) · [Books](books.md) · [Datasets](dataset.md)

## Part 1 — Marketing Overview

Planning international study or research mobility usually means opening dozens of disconnected tabs: one site for university rankings and public/private status, another for scholarship deadlines that vanish into PDFs, a third for entrance exam calendars, and government portals scattered across different domains. Commercial education aggregators often bury official links behind lead-capture forms or outdated summaries.

Beast Search brings those lookups into one fast, zero-key workflow. You can search universities globally, compare institutions side by side, export scholarship deadlines straight to your calendar, check entrance exams with optional live-date probes, browse exchange programs and regional registries, and jump directly to ten verified official student visa portals.

Who it's for:

- **Prospective students & families** comparing universities, deadlines, and official visa requirements in one place.
- **Academic advisors & counselors** verifying public records and exporting scholarship calendars for cohorts.
- **Researchers & AI assistants** planning fellowships with verifiable official links instead of stale blog lists.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs academia / MCP: academia"] --> Sub{"Subcommand"}
    Sub -->|"uni"| Uni["Global Registries + Wikidata (public/private, --compare)"]
    Sub -->|"scholarships"| Sch["Scholarship Index + Eligibility Scoring"]
    Sch --> ICS["Optional .ics Calendar Export (--ics-out)"]
    Sub -->|"tests"| Tests["Exam Bodies + Optional --live-dates Probe"]
    Sub -->|"visa"| Visa["10 Official Student Visa Portals (GOV.UK JSON for GB)"]
    Sub -->|"exchanges"| Ex["Exchange Programs + Regional Registries (--registries)"]
    Uni --> Out["Text or --json Output"]
    Sch --> Out
    ICS --> Out
    Tests --> Out
    Visa --> Out
    Ex --> Out
```

### CLI Syntax & Flags

```bash
bs academia <SUBCOMMAND> [QUERY] [OPTIONS]
```

| Subcommand | Flags | Purpose |
| :--- | :--- | :--- |
| `uni <QUERY>` | `--country <ISO2>`, `--compare`, `--limit <N>` | Search global universities and classify public/private status via Wikidata. Pass comma-separated names with `--compare` for side-by-side output. |
| `scholarships [QUERY]` | `--country <ISO2>`, `--level <LEVEL>`, `--ics-out <PATH>`, `--limit <N>` | Search scholarships with profile eligibility scoring and optional `.ics` deadline export. |
| `tests [QUERY]` | `--country <ISO2>`, `--live-dates`, `--limit <N>` | Search entrance exams and official exam bodies with optional live-date probe. |
| `visa` | `--country <ISO2>` | Look up official government student visa portals across **10 countries** (omit `--country` to list all; live GOV.UK Content API JSON summary for `GB`). For 8 visa types across **15 jurisdictions**, see [`bs visas`](visas.md). |
| `exchanges [QUERY]` | `--region <NAME>`, `--level <LEVEL>`, `--registries` | Search international student exchange programs or list regional higher-education registries. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--wrap-untrusted`, `--json`) apply across all subcommands.

### Examples

```bash
# Search or compare universities side by side (with Wikidata public/private classification)
bs academia uni "ETH Zurich" --country CH --json
bs academia uni "MIT,Stanford" --compare --json

# Scholarships with .ics deadline calendar export
bs academia scholarships --country DE --level masters --ics-out deadlines.ics

# Entrance exams with optional live-date probe
bs academia tests "GRE" --live-dates --json

# Official student visa portals (10 countries; omit --country to list all)
bs academia visa --country GB --json
bs academia visa --json

# Exchange programs & regional registries
bs academia exchanges "Erasmus" --region europe --json
bs academia exchanges --region europe --registries --json

# Pair with legal open-access papers and books
bs papers "attention is all you need" --extract
bs books "linear algebra done right" --download ./books/
```

### MCP Tool

Tool name: `academia` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog). Supports actions `uni`, `scholarships`, `tests`, `visa`, and `exchanges` (with optional `region`).

**Request:**

```json
{
  "name": "academia",
  "arguments": {
    "action": "visa",
    "country": "GB"
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "country": "GB",
  "portal_name": "GOV.UK Student Visa",
  "official_url": "https://www.gov.uk/student-visa",
  "live_summary": "Official GOV.UK Content API JSON summary attached when reachable."
}
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). GOV.UK Content API JSON fetches deduplicate shared endpoints and respect SSRF guards.
- **Rate Limits:** Live-date checks (`--live-dates`) and Wikidata lookups hit public endpoints politely; narrow queries with `--country` or `--limit` when scripting batches.
- **Self-Healing Errors:** Invalid subcommands or flags return a structured `ErrorEnvelope` with `did_you_mean`, `retry_example`, and `hint`:

```json
{
  "error": "unrecognized subcommand 'university'",
  "did_you_mean": "uni",
  "retry_example": "bs academia uni \"ETH Zurich\" --country CH --json",
  "hint": "Use one of: uni, scholarships, tests, visa, exchanges."
}
```

### Safety, License & Legal Open-Access Boundaries

- Zero API keys or accounts required.
- All student visa URLs are verified official government portals (`is_official_gov_url` anti-spoofing rules). Fees and deadlines change frequently — always verify directly on the returned `official_url`.
- When paired with [`bs papers`](papers.md) and [`bs books`](books.md), `--extract` and `--download` operate strictly on **legal, open-access, and public-domain** sources. Paywalled or unauthorized shadow libraries are never accessed.
- Custom university or exam portals can be added via fail-safe [`sources/`](sources.md) overlays.

### FAQs

**Does `bs academia` hardcode tuition or visa fees?**
No. Because fees and deadlines shift frequently, `bs academia` links to official sources and supports `.ics` export and live GOV.UK JSON checks rather than serving stale numbers.

**How do I check visa types beyond student visas?**
Use [`bs visas`](visas.md), which covers **15 official government portals** and **8 visa types**.

[Docs Index](README.md)
