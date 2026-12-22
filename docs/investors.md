# Startups, Investors & Grants — Investors (`bs investors`)

Beast Search (`bs investors` or `bs startups --mode investors`) provides zero-key investor discovery powered by **SEC EDGAR `Form D` / `Form C`**, **IARD/SEC AdviserInfo `Form ADV` links**, open investor directories (**OpenVC**, **Colaeb**, **FindFunding.vc**, **FishTank**, **NFX Signal**), and fail-safe `investors` overlays.

Back to [Docs Index](README.md) · [Startups](startups.md) · [Sponsors](sponsors.md) · [Free Tiers & Credits](free.md)

## Part 1 — Marketing Overview

Finding relevant early-stage investors without a commercial CRM subscription usually means combing through spreadsheets, outdated blog lists, and SEC filings one tab at a time.

`bs investors` gives founders and analysts a repeatable, zero-key starting point. It searches public **SEC EDGAR Form D** (exempt private placements) and **Form C** (Regulation Crowdfunding) filings with respectful pacing, surfaces direct **IARD/SEC AdviserInfo Form ADV** lookup links, and ranks five open investor directories alongside filing signals.

Pre-seed and seed founders building an outreach shortlist, researchers tracking capital formation, and AI agents assembling market memos use `bs investors` to rely on primary public filings and open directories rather than opaque contact brokers.

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs investors / MCP: investors"] --> FanOut["Concurrent Zero-Key Sources"]
    FanOut --> ED["SEC EDGAR Form D / Form C EFTS (>=110ms pacing + UA)"]
    FanOut --> ADV["IARD / SEC AdviserInfo Form ADV Link"]
    FanOut --> Dir["Open Directories: OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal"]
    FanOut --> OV["Optional fail-safe investors overlay"]
    ED --> Rank["Normalize & Rank"]
    ADV --> Rank
    Dir --> Rank
    OV --> Rank
    Rank --> Out["Plain Text or --json Output"]
```

### Zero-Key Sources & Fair-Access Policy

| Source | Signal Type | Notes |
| :--- | :--- | :--- |
| **SEC EDGAR `Form D`** | Exempt private placements | Zero-key EFTS search with contactable `User-Agent` and `>=110ms` rate governor (`<= 10 req/s`). |
| **SEC EDGAR `Form C`** | Regulation Crowdfunding | Public crowdfunding filings via EDGAR EFTS (`>=110ms` pacing). |
| **IARD / SEC AdviserInfo (`Form ADV`)** | Registered investment advisers | Direct discovery link (never routed to EDGAR EFTS). |
| **OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal** | Open investor directories | Direct structured discovery links ranked alongside filing signals. |
| **`investors` Overlay** | Custom user entries | Optional fail-safe overlay validated against SSRF guards. |

### CLI Syntax & Flags

```bash
bs investors <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Sector, thesis, company, or investor keyword. |
| `--stage <STAGE>` | none | Optional stage filter (e.g., `seed`, `pre-seed`, `series-a`). |
| `--sector <SECTOR>` | none | Optional sector filter (e.g., `climate`, `fintech`). |
| `--geo <ISO2>` | none | Optional geography filter (e.g., `US`). |
| `--source <SOURCE>` | all | Filter to a specific source (e.g., `sec_form_d`, `sec_form_c`). |
| `--limit <N>` | `10` | Maximum results to return. |
| `--json` | `false` | Emit structured JSON output. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--wrap-untrusted`) apply.

### Examples

```bash
bs investors "ai developer tools" --stage seed --limit 10 --json
bs investors "climate tech" --sector climate --geo US --json
bs investors "robotics" --source sec_form_d --limit 5 --json
bs investors "hardware" --source sec_form_c --limit 5 --json
bs startups "fintech" --mode investors --limit 10 --json
```

### MCP Tool

Tool name: `investors` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "investors",
  "arguments": {
    "query": "ai developer tools",
    "stage": "seed",
    "limit": 10
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "query": "ai developer tools",
  "sources": ["sec_form_d", "form_adv_link", "openvc", "nfx_signal"],
  "results": [
    {
      "name": "Example Seed Fund",
      "source": "sec_form_d",
      "url": "https://www.sec.gov/Archives/edgar/..."
    }
  ]
}
```

### Caching, Rate Limits & Self-Healing Errors

- **SEC EDGAR Fair-Access Governor:** Enforces a contactable `User-Agent` and a minimum `110ms` interval between requests (`<= 10 req/s`).
- **Fail-Safe Overlays:** Missing optional `investors` overlay files under [`sources/`](sources.md) fail safe without breaking filing or directory results.
- **Self-Healing Errors:** Invalid `--source` names or typos return an `ErrorEnvelope` with `did_you_mean`, `retry_example`, and `hint`:

```json
{
  "error": "unknown source 'formd'",
  "did_you_mean": "sec_form_d",
  "retry_example": "bs investors \"robotics\" --source sec_form_d --limit 5 --json",
  "hint": "Use sec_form_d, sec_form_c, or omit --source to search all."
}
```

### Safety & Zero-Key Boundaries

- Zero mandatory API keys or logins.
- Private cap tables, LP lists, and paid CRM exports are never queried.
- Every URL returned from overlays passes through SSRF validation.
- Informational research only; not investment or legal advice.

### FAQs

**Does `bs investors` call EDGAR for Form ADV?**
No. Form ADV is provided as a direct **IARD / SEC AdviserInfo** lookup link, never routed through EDGAR EFTS.

**Can I invoke investors from `bs startups`?**
Yes. Run `bs startups "<query>" --mode investors`.

[Docs Index](README.md)
