---
name: visas
description: "Official government travel, nomad, startup, investor, work, student, and transit visa portals."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/visas` (`bs visas`)

## 1. Scope
- **Use when:** Looking up official government visa portals across 15 jurisdictions (`US`, `GB`, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`, `AE`, `MY`, `JP`, `SG`, `IN`) for `tourist`, `business`, `digital-nomad`, `startup`, `investor`, `work`, `student`, or `transit` pathways.
- **Do NOT use when:** Seeking legal immigration advice, third-party visa agents, or guaranteed fee quotes (fees change frequently and are never hardcoded).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| All pathways for a country | `bs visas --country <ISO2> --json` | `visas(country)` |
| Filter by visa type | `bs visas --country <ISO2> --type <type> --json` | `visas(country, type?)` |
| Live GOV.UK JSON summary | `bs visas --country GB --type startup --live --json` | `visas(country: "GB", type: "startup", live: true)` |
| Digital nomad check | `bs visas --country ES --type digital-nomad --json` | `visas(country: "ES", type: "digital-nomad")` |
| Student visa quick path | `bs academia visa --country <ISO2> --json` | `academia(action: "visa", country)` |

## 3. Canonical `--json` Commands

```bash
bs visas --country GB --type startup --live --json
bs visas --country ES --type digital-nomad --json
bs visas --country CA --type startup --json
bs visas --country JP --type tourist --json
bs visas --country US --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Unknown country or ISO2 | Use one of `US`, `GB`, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`, `AE`, `MY`, `JP`, `SG`, `IN` |
| `has_pathway: false` | Honest signal: no standalone pathway exists or the program is closed |
| `captcha_blocked` on live check | Expected when a portal gates automation; open `official_url` directly |
| Non-official URL rejected | Strict anti-spoofing guard blocks lookalikes; trust only `official_url` |
