---
name: beast-search
description: "Zero-key Rust web search, stealth fetch, research, and 53 read-only bs_run actions. Route domain details to references/*.md."
license: "AGPL-3.0-only"
compatibility: "Requires bs CLI (cargo install bs-cli or npx -y @priaansh-gupta/beast-search) or MCP bs_run."
---

# Beast Search (`bs`) — Unified Skill Router

Use **Beast Search** (`bs_run` MCP tool — 53 read-only actions, `readOnlyHint: true` — or CLI `bs <cmd> --json`) for zero-key search, stealth Markdown fetch, research, audits, and local read-only inspection.

## Calling Conventions
- **MCP (`bs_run`)**: Call `{"action":"help"}` for the 53-action index or `{"action":"help","query":"<action>"}` for params and examples. Pass common fields (`query`, `url`, `urls`, `limit`, `format`, `text_only`, `budget_tokens`, `max_chars`, `wrap_untrusted`) directly and action-specific options in `params_json`.
- **Context hygiene**: Default to `text_only: true`, explicit `budget_tokens` (`64..=32000`), and `wrap_untrusted: true` on external content.
- **Batching**: Combine independent lookups in one `action: "batch"` DAG (up to 32 steps, 52 leaf actions; recursive `batch` disallowed).
- **CLI fallback**: Run `bs <cmd> --json` (or `npx -y @priaansh-gupta/beast-search <cmd> --json`).
- **Self-healing**: On `isError: true`, read `ErrorEnvelope` (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`, `expected_schema`, `field`) and adjust once. Stop blind retries when `retryable: false`.
- **Boundaries**: Never request/paste API keys or OTPs; never bypass SSRF guards, login walls, or CAPTCHAs/Turnstile gates.

## Lazy Reference Routing

Load only the reference guide matching your current task:

| Domain | Reference Guide | Actions / Topics |
| :--- | :--- | :--- |
| Web & research | [research-web.md](references/research-web.md) | `search`, `search_batch`, `fetch`, `fetch_batch`, `extract`, `map`, `research`, `batch`, `crawl` (CLI) |
| Dev, design & audits | [dev-design-audit.md](references/dev-design-audit.md) | `git`, `docs`, `pkg`, `dataset`, `apis`, `free`, `ui`, `fonts`, `colors`, `design`, `audit` |
| Social, news & media | [social-media-news.md](references/social-media-news.md) | `news`, `reddit`, `youtube`, `social`, `doomscroll`, `intent`, `communities`, `media`, `music` |
| Academia & security | [academia-security.md](references/academia-security.md) | `papers`, `patents`, `books`, `academia`, `osint`/`hunter`, `vuln`, `site_check`, `skill_search` |
| Business & life | [business-life.md](references/business-life.md) | `jobs`, `startups`, `investors`, `sponsors`, `maps`, `visas`, `shop`, `deals`, `watch`, `prospects`, `safety`, `legal`, `markets` |
| Local files & analytics | [local-analytics.md](references/local-analytics.md) | `local` (fail-closed `allow_local_roots = []`), `analytics` (read-only over MCP) |
| Auth, quotas & overlays | [auth-safety.md](references/auth-safety.md) | Burner-account setup, `bs auth`, quota ledger, `sources/*.toml` overlays, policy & SSRF |
