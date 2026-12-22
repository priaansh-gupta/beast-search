---
name: research
description: "Zero-LLM deep research with 4-stage routing, freshness decay, corroboration, and citations."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/research` (`bs research`)

## 1. Scope
- **Use when:** Building a cited, token-budgeted dossier with automatic intent routing (`CodeSdkError`, `Scientific`, `ProductSentiment`, `EntityThreat`, `FundingSponsorsAcademia`, `General`), freshness decay (`24h`..`5y`), cross-backend corroboration, and conflict checks.
- **Do NOT use when:** You only need one quick web search (`bs search`) or one known page (`bs fetch`).

## 2. Intent Decision Table

| Intent | CLI | MCP |
| :--- | :--- | :--- |
| Cited technical/market dossier | `bs research "<query>" --depth 2 --json` | `research(query, depth?, budget_tokens?)` |
| Fast single-pass brief | `bs research "<query>" --depth 1 --json` | `research(query, depth: 1)` |
| Skip academic paper fan-out | `bs research "<query>" --no-academic --json` | `research(query, no_academic: true)` |
| Tight diversity cap per site | `bs research "<query>" --per-domain 2 --json` | `research(query, per_domain: 2)` |

## 3. Canonical `--json` Commands

```bash
bs research "speculative decoding benchmarks" --depth 2 --budget-tokens 6000 --json
bs research "postgres vs sqlite concurrency" --per-domain 2 --no-academic --json
bs research "open source rust funding sponsors" --depth 1 --budget-tokens 4000 --json
bs research "CVE-2026 example remediation" --depth 2 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| Empty or low-confidence results | Check `warnings[]`, `gaps[]`, and `broadening_suggestions[]` in JSON output |
| Context budget exceeded | Lower `--budget-tokens 3000` or pass `--depth 1` |
| Too many results from one host | Pass `--per-domain 1` or `--per-domain 2` |
| Slow academic fan-out | Pass `--no-academic` for web-only speed |
