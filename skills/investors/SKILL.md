---
name: investors
description: "Zero-key investor discovery: SEC EDGAR Form D/C, Form ADV links, and open directories."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/investors` (`bs investors`)

## 1. Scope
- **Use when:** Discovering active investors, exempt private placements (`Form D`), crowdfunding filings (`Form C`), IARD/SEC `Form ADV` adviser links, and open directories (`OpenVC`, `Colaeb`, `FindFunding.vc`, `FishTank`, `NFX Signal`).
- **Do NOT use when:** Seeking private cap tables, confidential LP lists, or paid investor CRM exports.

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Search investors by sector/stage | `bs investors "<query>" [--stage seed] --json` | `investors(query, stage?, sector?, geo?)` |
| Filter SEC EDGAR `Form D` / `Form C` | `bs investors "<query>" --source sec_form_d --json` | `investors(query, source: "sec_form_d")` |
| Alias via startups command | `bs startups "<query>" --mode investors --json` | `startups(query, mode: "investors")` |
| Include IARD `Form ADV` link | `bs investors "<firm>" --json` | `investors(query)` |
| Filter by geography | `bs investors "<query>" --geo US --limit 10 --json` | `investors(query, geo: "US", limit: 10)` |

## 3. Canonical `--json` Commands

```bash
bs investors "ai developer tools" --stage seed --limit 10 --json
bs investors "climate tech" --sector climate --geo US --json
bs investors "robotics" --source sec_form_d --limit 5 --json
bs investors "hardware" --source sec_form_c --limit 5 --json
bs startups "fintech" --mode investors --limit 10 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Slow SEC EDGAR response | Expected `110ms` rate governor (`<= 10 req/s` SEC fair-access policy) |
| Form ADV not in EDGAR results | Inspect `directory_links[]`; `Form ADV` routes to IARD/SEC AdviserInfo |
| Missing optional overlay file | Safe no-op; SEC EDGAR and open directory links still return |
| Partial directory failure | Check `warnings[]`; healthy sources continue returning ranked hits |
