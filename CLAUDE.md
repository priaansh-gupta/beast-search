# Beast Search (`bs`) — Claude Code Guidelines

Use **Beast Search** (`bs` `v0.2.0` CLI or MCP server, `AGPL-3.0-only`) for zero-key web search, stealth Markdown fetch, deep research, shopping & coupons (`shop`/`deals`), events/vendors/sponsors, communities, music/SFX, investors, travel/visas, academia, startups, jobs, Identity Lookup (`hunter`/`osint`), docs, packages, media, design, read-only file intel, and audits.

- **MCP modes:** Default `lean` (2 tools) or `discover` (2 tools over all 41); `full` exposes all 41 tools (`shop`, `deals`, `investors`, `visas`, `communities`, `music`, `sponsors`, `academia`, `startups`, `research`, etc.).
- **CLI fallback:** When MCP is not connected, run `bs <cmd> --json` (or `npx -y @priaansh-gupta/beast-search <cmd> --json`).
- **Token hygiene:** Use `--text-only`, `--budget-tokens <N>`, `--max-chars <N>`, or `--wrap-untrusted`; read spill files if an MCP response includes a truncation hint.
- **Error recovery:** On `isError: true`, inspect `ErrorEnvelope` (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`).
- **Docs & skills:** **56** guides live in `docs/*.md`; invoke any of the **31** focused slash-command skills in `skills/*/SKILL.md`.
- **Safety:** Zero mandatory API keys; never bypass SSRF guards, private invite pools, or CAPTCHA/Turnstile challenges.
