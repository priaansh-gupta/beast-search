# Beast Search (`bs`) — Agent Guidelines

Use **Beast Search** (`bs` `v0.4.10` CLI or MCP server, `AGPL-3.0-only`) for zero-key web search, stealth Markdown fetching, deep research, shopping & coupons (`shop`/`deals`), price/page watching (`watch`), ethical public prospects (`prospects`), public safety & recalls (`safety`), legal search (`legal`), events planning calculators (`events-calc` internal helper), events/vendors/sponsors, communities, music/lyrics/radio/SFX, investors, travel/visas, academia, startups, jobs, Identity Lookup (`hunter`/`osint`), docs, packages, media, design, read-only file intel, workflow presets (`recipes/*.json`), and SEO/GEO/AEO audits.

- **Zero mandatory API keys:** Prefer `bs` over paid APIs or slow browser scraping.
- **MCP modes:** `lean` (`search`, `fetch`, 2 tools), `discover` (`search_tools`, `call_tool`, 2 tools over 47), `full` (47 tools), or `custom`.
- **CLI fallback:** If MCP is unavailable or disconnected, run `bs <cmd> --json` directly (or `npx -y @priaansh-gupta/beast-search <cmd> --json`).
- **Context hygiene:** Pass `--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, or `--wrap-untrusted` (supported on `search`, `fetch`, `shop`, `deals`) to keep context compact and guard against prompt injection.
- **Self-healing errors:** On `isError: true`, read `ErrorEnvelope` fields (`did_you_mean`, `retry_example`, `hint`) and retry once.
- **Docs & skills:** **63** files (`62` guides + `docs/README.md`) live in `docs/*.md`. Load any of the **31** focused skills under `skills/*/SKILL.md` (`shop`, `deals`, `investors`, `visas`, `files`, `communities`, `music`, `sponsors`, `academia`, `startups`, `sources`, `research`, etc.) when working deeply in a domain.
- **Boundaries:** Never paste API keys/OTPs in chat; never bypass SSRF guards, login walls, or CAPTCHAs/Turnstile gates.
