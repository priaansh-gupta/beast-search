---
name: startups
description: "Zero-key startup launches, funding rounds, funded companies, launch directories, and sponsors."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/startups` (`bs startups`)

## 1. Scope
- **Use when:** Discovering startups via YC, Show HN, Product Hunt, funding announcements, funded companies, curated launch directories (`CC BY 4.0`), or sponsor signals.
- **Do NOT use when:** Seeking private cap tables, confidential investor decks, or paid database exports.

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Recent product launches | `bs startups "<query>" --mode launches --json` | `startups(query, mode: "launches")` |
| Filter YC cohort batch | `bs startups "<query>" --batch W24 --json` | `startups(query, batch: "W24")` |
| Funding & grant announcements | `bs startups "<query>" --mode funding --json` | `startups(query, mode: "funding")` |
| Funded company discovery | `bs startups "<query>" --mode funded --json` | `startups(query, mode: "funded")` |
| Curated launch directories | `bs startups "<query>" --mode launch --json` | `startups(query, mode: "launch")` |
| Delegate to sponsor discovery | `bs startups "<query>" --mode sponsors --json` | `startups(query, mode: "sponsors")` |
| Delegate to investor discovery | `bs startups "<query>" --mode investors --json` | `startups(query, mode: "investors")` |

## 3. Canonical `--json` Commands

```bash
bs startups "developer tools" --mode launches --limit 5 --json
bs startups "ai agent" --batch W24 --json
bs startups "seed round rust" --mode funding --limit 8 --json
bs startups "saas" --mode launch --limit 10 --json
bs startups "open source" --mode sponsors --limit 5 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Invalid `--mode` value | Use `launches`, `funding`, `funded`, `launch`, `sponsors`, or `investors` |
| Unrecognized subcommand `startup` | Use plural `bs startups` |
| Sparse YC results with `--batch` | Verify batch format (e.g. `W24`, `S24`, `F24`) or omit `--batch` |
| One directory throttled | Other directories still return; inspect `warnings[]` |
