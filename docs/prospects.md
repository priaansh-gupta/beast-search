# Ethical Public-Signal Prospect Discovery (`bs prospects`)

Back to [Docs Index](README.md) · [Intent](intent.md) · [Communities](communities.md) · [Startups](startups.md)

## Part 1 — Marketing Overview

Finding organizations that actually need what you build shouldn't mean buying stale contact lists, scraping private profiles, or spamming strangers with cold emails. Most outreach tools treat every person like a row to harvest rather than listening to public signals that teams share openly.

`bs prospects` listens strictly to **public company and community signals** — open hiring boards, public launch threads, developer discussions, corporate filings, local business listings, and public app reviews — to surface organizations showing real, verifiable intent. Every result links back to the public page where the signal appeared.

**Who uses `bs prospects`:**
- **Founders & indie builders** discovering public discussions where teams describe problems their product solves.
- **B2B sales & partnership teams** spotting companies actively hiring for relevant stacks or filing public growth disclosures.
- **Product researchers** scanning public app reviews and community forums to identify unmet consumer needs.

---

## Part 2 — Technical Reference

### Strict Ethical Safety Policy

`bs prospects` enforces a hard, non-negotiable policy (`SAFETY_POLICY`):

- **Strictly public company and community signals only.**
- **NO personal email scraping** — incidental email addresses in fetched snippets are automatically redacted by `sanitize_public_text`.
- **NO SMTP probing or email-finder services.**
- **NO LinkedIn scraping, NO login/auth-wall scraping, and NO CAPTCHA bypasses.**
- Blocked URL patterns (`linkedin.com`, `mailto:`, `smtp:`, email finders, auth walls) are rejected by `is_safe_public_signal_url`.

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs prospects / MCP: prospects"] --> Mode{"--mode b2b | b2c"}
    Mode --> Overlay["sources/leads.toml Overlay<br/>(10 zero-key public sources)"]
    Overlay --> B2B["B2B: HN, Reddit, Dev.to, Stack Exchange,<br/>ATS Jobs, SEC EDGAR, GLEIF, OSM"]
    Overlay --> B2C["B2C: HN, Reddit, OSM Business,<br/>Apple App Store RSS Reviews"]
    B2B --> Guard["is_safe_public_signal_url +<br/>sanitize_public_text (redact emails)"]
    B2C --> Guard
    Guard --> Rank["dedup_and_rank_signals"]
    Rank --> Out["Plain Text or --json (ProspectsReport)"]
```

### CLI Syntax & Flags

```bash
bs prospects <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Keyword, category, industry, or product topic. |
| `--mode <MODE>` | `b2b` | Discovery mode: `b2b` or `b2c`. |
| `--source <NAME>` | mode defaults | Filter sources (repeatable or comma-separated): `hacker_news`, `reddit`, `dev_to`, `stack_exchange`, `ats_jobs`, `osm_business`, `sec_edgar`, `gleif`, `app_store_reviews`. |
| `--ats <SLUG>` | none | Optional public ATS board slug (Greenhouse / Lever; repeatable). |
| `--app-id <ID>` | none | Optional Apple App Store numeric app ID for B2C review signals. |
| `--country <CODE>` | `us` | Country code for App Store reviews. |
| `--limit <N>` | `25` | Maximum deduplicated signals returned (clamped `1..=100`). |
| `--json` | `false` | Emit structured JSON (`ProspectsReport`). |

### Data Sources (`sources/leads.toml`)

All 10 default sources are zero-key public endpoints configured via the fail-safe overlay [`sources/leads.toml`](../sources/leads.toml) (precedence: embedded defaults < `<sources_dir>/leads.json` < `<sources_dir>/leads.toml`):

| ID | Source | Mode | Scope | Endpoint |
| :--- | :--- | :--- | :--- | :--- |
| `hn_algolia` | Hacker News Algolia Search | `both` | `public_community` | `https://hn.algolia.com/api/v1/search` |
| `reddit_public` | Reddit Public JSON Search | `both` | `public_community` | `https://www.reddit.com/search.json` |
| `devto_articles` | Dev.to Public Articles API | `b2b` | `public_community` | `https://dev.to/api/articles` |
| `stackexchange_search` | Stack Exchange Public Search | `b2b` | `public_community` | `https://api.stackexchange.com/2.3/search/advanced` |
| `ats_greenhouse` | Greenhouse Public Job Boards | `b2b` | `public_company` | `https://boards-api.greenhouse.io/v1/boards` |
| `ats_lever` | Lever Public Job Postings | `b2b` | `public_company` | `https://api.lever.co/v0/postings` |
| `osm_overpass` | OpenStreetMap Overpass Businesses | `both` | `public_company` | `https://overpass-api.de/api/interpreter` |
| `sec_edgar_efts` | SEC EDGAR Full-Text Search | `b2b` | `public_company` | `https://efts.sec.gov/LATEST/search-index` |
| `gleif_lei` | GLEIF Legal Entity Identifier API | `b2b` | `public_company` | `https://api.gleif.org/api/v1/lei-records` |
| `appstore_reviews` | Apple iTunes Public App Store Reviews | `b2c` | `public_community` | `https://itunes.apple.com/us/rss/customerreviews` |

### Examples

```bash
# B2B public signals for developer tools
bs prospects "AI developer tools" --mode b2b --limit 15

# B2B hiring signals from specific public ATS boards
bs prospects "rust engineer" --mode b2b --source ats_jobs --ats cloudflare --json

# B2C consumer app review signals
bs prospects "budgeting app" --mode b2c --app-id 123456789 --country us --json
```

### MCP Tool

Tool name: `prospects` (registered in `full` mode — 43 tools, `custom`, and `discover` — 2 tools).

**Input Schema:**

```json
{
  "name": "prospects",
  "arguments": {
    "query": "AI developer tools",
    "mode": "b2b",
    "limit": 15
  }
}
```

Optional properties: `sources` (`string[]`), `ats_slugs` (`string[]`), `app_id` (`string`), `country` (`string`, default `"us"`), `limit` (`number`, default `25`, max `100`). Annotated `readOnlyHint: true`, `openWorldHint: true`.

### `--json` Output Fields & Error Handling

`ProspectsReport` contains:
- `signals[]`: deduplicated and ranked `ProspectSignal` records (`source`, `entity_name`, `signal_title`, `evidence_url`).
- `warnings[]`: non-fatal per-source warnings (e.g., upstream timeouts or HTTP 429).
- `safety_policy`: embedded ethical policy string printed to `stderr` in plain-text mode.

Invalid `--mode` or `--source` values return a descriptive error before issuing network requests.

### Module Reference

Implemented in `crates/bs-social/src/prospects.rs` (`#![forbid(unsafe_code)]`, `AGPL-3.0-only`).
