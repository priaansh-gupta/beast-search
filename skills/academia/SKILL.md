---
name: academia
description: "Global universities, scholarships, entrance exams, exchange programs, and official student visa portals."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/academia` (`bs academia`)

## 1. Scope
- **Use when:** Looking up global universities, public/private status, scholarships (with `.ics` calendar export), entrance exams, exchange programs, regional registries, or 10 official student visa portals.
- **Do NOT use when:** Searching research papers (`bs papers`) or open-access textbooks (`bs books`).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Search or compare universities | `bs academia uni "<query>" [--compare] --json` | `academia(action: "uni", query, compare?)` |
| Search scholarships (+ `.ics`) | `bs academia scholarships [query] --ics-out file.ics` | `academia(action: "scholarships", query?, level?)` |
| Entrance exams & live dates | `bs academia tests [query] --live-dates --json` | `academia(action: "tests", query?, country?)` |
| Official student visa portals | `bs academia visa --country <ISO2> --json` | `academia(action: "visa", country?)` |
| Travel, nomad, startup & work visas | `bs visas --country <ISO2> --type <type> --json` | `visas(country, type?)` |
| Exchanges & regional registries | `bs academia exchanges [query] [--registries] --json` | `academia(action: "exchanges", query?, region?)` |

## 3. Canonical `--json` Commands

```bash
bs academia uni "ETH Zurich" --country CH --json
bs academia uni "MIT,Stanford" --compare --json
bs academia scholarships --country DE --level masters --json
bs academia visa --country GB --json
bs academia exchanges --region europe --registries --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Unknown ISO2 visa country | Omit `--country` to list all 10 supported official student visa portals |
| Missing live exam dates | Omit `--live-dates` or check official exam body URL in `spec.official_url` |
| Empty exchange filter | Broaden `--region` or drop `--level` constraint |
| Need non-student visas (15 govs) | Use `bs visas --country <ISO2> --type <type> --json` |
