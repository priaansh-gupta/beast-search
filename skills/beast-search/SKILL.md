---
name: beast-search
description: "Zero-key Rust search, fetch, research, shopping, deals, communities, music, sponsors, academia, jobs, audits."
license: "AGPL-3.0-only"
compatibility: "Requires bs binary (cargo install bs-cli) or npx -y @priaansh-gupta/beast-search"
---

# Beast Search (`bs`) — Router Skill

## 1. Scope
- **Use when:** You need zero-key web search, stealth Markdown fetch, deep research, communities, music/radio/lyrics, sponsors, academia/visas, startups, jobs, OSINT, docs, packages, media, design, SEO/GEO/AEO audits, or local file search.
- **Do NOT use when:** Accessing authenticated private dashboards, personal browser cookies, or solving interactive CAPTCHAs/Turnstile gates.

## 2. Intent Decision Table

| Intent | CLI | MCP (`full`: 41 tools) |
| :--- | :--- | :--- |
| Web search / fetch | `bs search`, `bs fetch`, `bs map`, `bs crawl` | `search`, `fetch`, `map`, `search_batch` |
| Deep research (4-stage router) | `bs research <query>` | `research` |
| Communities (Discord/Threads/WA/Reddit/FB/X) | `bs communities <query>` | `communities` |
| Music, cover art, lyrics, radio & SFX | `bs music <query> [--kind sfx]` | `music` |
| Sponsors & foundation funders | `bs sponsors <query>` | `sponsors` |
| Investors & SEC EDGAR Form D/C | `bs investors <query>` | `investors` |
| Official travel & visa portals (15 govs) | `bs visas --country <ISO2>` | `visas` |
| Universities, scholarships, exams, visas | `bs academia <subcommand>` | `academia` |
| Startups, funding & launch directories | `bs startups <query>` | `startups` |
| Jobs, Identity Lookup & IOCs | `bs jobs`, `bs hunter` (`osint`) | `jobs`, `osint` |
| Shopping & Product Lookup | `bs shop <query> [--kind product\|barcode\|flights\|trains]` | `shop` |
| Deals & Coupons (blocklist + provenance) | `bs deals [query] [--category tech\|games\|student\|...]` | `deals` |
| Docs, packages, datasets & skills | `bs docs`, `bs pkg`, `bs dataset`, `bs skill-search` | `docs`, `pkg`, `dataset` |
| News, media, books, papers & patents | `bs news`, `bs media`, `bs books`, `bs papers`, `bs patents` | `news`, `media`, `books`, `papers`, `patents` |
| Design, UI, fonts, colors & audits | `bs design`, `bs ui`, `bs fonts`, `bs colors`, `bs audit` | `design`, `ui`, `fonts`, `colors`, `audit` |
| Batch DAGs & custom overlays | `bs batch`, `bs config sources` | `batch` |

## 3. Canonical `--json` Commands

```bash
bs search "rust async traits" --limit 5 --json
bs fetch https://docs.rs/tokio/latest/tokio/ --format md --budget-tokens 4000 --json
bs research "speculative decoding benchmarks" --depth 2 --budget-tokens 6000 --json
bs communities "rust" --platform discord --limit 5 --json
bs sponsors "tokio" --handle tokio-rs --limit 5 --json
```

## 4. Error-Recovery Table

| Symptom | Exact Fix |
| :--- | :--- |
| `bs` not found on PATH | Run via `npx -y @priaansh-gupta/beast-search <cmd>` |
| MCP tool missing in `lean` mode | Use `bs mcp --mode discover` (2 tools, meta-router) or `--mode full` (41 tools) |
| Truncated MCP output / spill hint | Read the cited spill file or re-run with `--budget-tokens <N>` / `--text-only` |
| `isError: true` / structured error | Inspect `did_you_mean`, `retry_example`, and `hint` fields in `ErrorEnvelope` |
| Gated social source warning | Read `warnings[]`; pass optional `--cookie-file` / env vars only if user opts in |
