# Ready-to-Run Workflow Recipes (`recipes/*.json`)

Back to [Docs Index](README.md) · [Batch](batch.md) · [Safety](safety.md) · [Prospects](prospects.md)

## Part 1 — Marketing Overview

Many real-world questions take four or five lookups in a row — checking recalls and news before buying baby gear, gathering visas and transit info before moving abroad, or scanning pain points, launches, and investors before launching a product. Running those queries one by one wastes time.

Beast Search ships **6 ready-to-run workflow recipes** that bundle multi-step research into single parallel runs. Pick a recipe, customize the query strings if you like, and get a compact, structured briefing back in one command.

**Who uses workflow recipes:**
- **Parents & everyday shoppers** running instant recall and company-trust checks before spending money.
- **Travelers & expats** assembling visa portals, local transit, communities, and advisories in one shot.
- **Founders & event organizers** scanning launch signals, sponsors, venues, and deals together.

---

## Part 2 — Technical Reference

### How to Run Any Recipe

Every recipe in `recipes/*.json` conforms to the `bs_mcp::batch::BatchRequest` schema (`compact: true`, `max_concurrency: 4`, `steps[]`) and runs directly via `bs batch @<file>`:

```bash
bs batch @recipes/parent-recall-check.json
bs batch @recipes/expat-city-brief.json
bs batch @recipes/consumer-vet-company.json
bs batch @recipes/founder-launch-scan.json
bs batch @recipes/travel-brief.json
bs batch @recipes/event-planner.json
```

See [Batch (`bs batch`)](batch.md) for `$prev.<id>` output chaining, concurrency limits, and full schema documentation.

### Preset Catalog (8 Recipes)

| Recipe File | Steps | Tools Used | Purpose |
| :--- | :---: | :--- | :--- |
| [`recipes/parent-recall-check.json`](../recipes/parent-recall-check.json) | 4 | `safety`, `news` | Checks food recalls (`baby formula`), product recalls (`stroller`), drug recalls (`children`), and recent baby product recall news in parallel. |
| [`recipes/expat-city-brief.json`](../recipes/expat-city-brief.json) | 5 | `visas`, `maps`, `communities`, `news`, `reddit` | Builds a city relocation brief: live visa portals (`DE`, `digital-nomad`), transit/POIs (`Berlin`), local communities, housing/visa news, and Reddit cost-of-living threads. |
| [`recipes/consumer-vet-company.json`](../recipes/consumer-vet-company.json) | 5 | `safety`, `osint`, `reddit`, `news` | Vets a company across CFPB financial complaints, CPSC product recalls, domain OSINT pivot, Reddit review threads, and lawsuit/breach/review news. |
| [`recipes/founder-launch-scan.json`](../recipes/founder-launch-scan.json) | 5 | `intent`, `prospects`, `startups`, `investors`, `doomscroll` | Scans a target space (`AI developer tools`): community pain signals, B2B public prospects, startup launches, seed investors, and cross-platform trend radar. |
| [`recipes/travel-brief.json`](../recipes/travel-brief.json) | 5 | `visas`, `shop`, `maps`, `news` | Assembles a travel dossier: live tourist visa info (`JP`), flight & train comparison links (`SFO to NRT`, `Tokyo to Kyoto`), destination POIs, and travel advisories. |
| [`recipes/event-planner.json`](../recipes/event-planner.json) | 5 | `maps`, `sponsors`, `communities`, `deals`, `news` | Plans an event: venue candidates (`San Francisco conference centre`), sponsor signals, target developer communities, travel deals, and local conference buzz. |
| [`recipes/last30days-pulse.json`](../recipes/last30days-pulse.json) | — | `news`, `reddit`, `doomscroll`, `search` | Captures a 30-day multi-source pulse across news, community discussions, and trend signals in parallel. |
| [`recipes/storm-brief.json`](../recipes/storm-brief.json) | — | `research`, `news`, `papers`, `search` | Generates a structured, multi-perspective brief combining cited web research, recent news, and academic sources. |

### Architecture

```mermaid
flowchart LR
    File["recipes/*.json<br/>(BatchRequest)"] --> Batch["bs batch @file<br/>(max_concurrency: 4)"]
    Batch --> Fan["Parallel Tool Steps<br/>(4-5 zero-key tools)"]
    Fan --> Compact["Compact Merged Output<br/>(compact: true)"]
```

### Customizing a Recipe

Copy any file from `recipes/` and edit the `args` object in each step (for example, replace `"Example Corp"` and `"example.com"` in `consumer-vet-company.json`, or change `"Berlin"` in `expat-city-brief.json`). Keep `"compact": true` to protect LLM context windows.

### Safety & Error Handling

- Every recipe uses read-only, zero-key tools (`safety`, `prospects`, `visas`, `maps`, `communities`, `news`, `reddit`, `osint`, `intent`, `startups`, `investors`, `doomscroll`, `shop`, `sponsors`, `deals`).
- Each recipe enforces `max_concurrency: 4` and inherits Beast Search's SSRF guards and ethical policies (no personal email scraping, no LinkedIn scraping, no login/CAPTCHA bypasses).
- If an individual step encounters an upstream error or rate limit, the batch reports that step's diagnostic without discarding results from healthy steps.
