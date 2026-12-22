---
name: sponsors
description: "Zero-key sponsor discovery via OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD, ProPublica."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/sponsors` (`bs sponsors`)

## 1. Scope
- **Use when:** Finding public sponsors, backers, event funders, or IRS Form 990 foundation grants via OpenCollective GraphQL v2, GitHub Sponsors HTML, event JSON-LD, and ProPublica Nonprofit Explorer v2.
- **Do NOT use when:** Looking for private sponsorship pricing sheets or commercial marketplace contact dumps.

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Broad sponsor & 990 lookup | `bs sponsors "<query>" --json` | `sponsors(query, limit?)` |
| OpenCollective / GitHub handle | `bs sponsors "<query>" --handle <slug> --json` | `sponsors(query, handle?)` |
| Parse event/podcast JSON-LD | `bs sponsors "<query>" --url <https://...> --json` | `sponsors(query, url?)` |
| Startup-mode delegation | `bs startups "<query>" --mode sponsors --json` | `startups(query, mode: "sponsors")` |

## 3. Canonical `--json` Commands

```bash
bs sponsors "rust foundation" --limit 10 --json
bs sponsors "babel" --handle babel --limit 10 --json
bs sponsors "kubecon" --url https://events.linuxfoundation.org/ --limit 10 --json
bs startups "open source devtools" --mode sponsors --limit 5 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Zero direct sponsor hits | Inspect `press_queries[]` in JSON output and run them via `bs search` |
| GitHub Sponsors empty | Pass exact handle via `--handle <owner>` (uses public HTML, not GraphQL) |
| Event URL blocked by SSRF | Provide a public `https://` event page URL |
| Too many results | Pass `--limit <N>` (`1..=100`) |
