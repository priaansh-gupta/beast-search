<p align="center">
  <img src="assets/bs-banner.svg" alt="Beast Search (bs) - Zero-key Rust web search, stealth fetch, deep research, skill security, and 1-tool MCP server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20(53%20actions)-c7964d.svg" alt="1-tool MCP (53 actions)" />
  <a href="https://github.com/priaansh-gupta/beast-search/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

Single-binary pure safe-Rust (`14` crates, Rust `1.101.0`) web search, stealth Markdown fetch, deep research, shopping & coupons (`bs shop`/`bs deals`), global markets (`bs markets`), lead finder (`bs prospects`), legal (`bs legal`), consumer safety (`bs safety`), price/page watch (`bs watch`), static skill security scanner, media/music/SFX/news/jobs/investors/visas/communities/sponsors/academia/Identity Lookup intelligence, design & SEO/GEO/AEO/a11y audits, read-only local file intel, and **1-tool MCP server (`bs_run`, `53` canonical actions)**. **Zero mandatory API keys.**

```bash
# Run immediately via npx & open the interactive `bs install` wizard
npx @priaansh-gupta/beast-search

# Or install globally
npm install -g @priaansh-gupta/beast-search
bs install

# Or run the 1-tool MCP server directly in your IDE config
npx -y @priaansh-gupta/beast-search mcp
```

## Highlights (`v0.5.0`)

- **Zero-Key Core:** Meta-search, stealth TLS fetch, deep research, structured extraction (`JSON-LD`, hydration blobs, HTML tables, DOM density), shopping & coupons (`bs shop`/`bs deals`), global markets (`bs markets`), Lead Finder (`bs prospects`), official legal & regulatory (`bs legal`), consumer safety (`bs safety`), price/page watch (`bs watch`), jobs (`120` ATS parsers + `399` multi-board specs), investors, visas, communities, music/SFX, events/vendors/sponsors, academia, Identity Lookup (`bs hunter`/`bs osint`), `bs git`, `bs extract`, docs, packages, news feeds, design, and SEO/GEO/AEO/`--a11y` audits.
- **1-Tool MCP (`bs_run`):** Exposes all **`53` canonical actions** (`52` leaf `batch` actions, `markets` #53) behind a single read-only tool (`readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`) to keep prompt context ultra-lean.
- **On-Device Local Runtime:** Auto-fetched, integrity-verified (SHA-256) `static-embed` semantic indexing (`~29 MiB` cached on disk, `~3.7 MiB` packed in memory, zero cloud calls) paired with fast deterministic structured extraction and graceful offline fallback (`--offline` / `BS_OFFLINE=1`).
- **Self-Healing `ErrorEnvelope`:** Structured CLI and MCP errors return `code`/`error`, `message`/`why`, `did_you_mean`, `retry_example`/`example`, and `hint`/`suggestion` so agents recover on the first retry.
- **Skill Security & Unified Skill:** Ships **1 unified skill + 7 lazy references** (`skills/beast-search/`); `bs skill-search` scans agent skills and `mcp.json` statically with zero code execution and SHA-256 pinning.
- **Memory-Safe & Audited:** `#![forbid(unsafe_code)]` across all `14` library crates and `bs-cli` (`15/15` crate roots). Optional non-YouTube social auth uses OS-keyring-backed `bs auth` (`AEAD` encrypted, fail-closed by default).

## Documentation

Full docs, SDKs, FAQ, benchmarks, and release notes live in the repository:

- [README](https://github.com/priaansh-gupta/beast-search#readme)
- [Docs Index](https://github.com/priaansh-gupta/beast-search/blob/main/docs/README.md)
- [Local Runtime (`bs status --json`)](https://github.com/priaansh-gupta/beast-search/blob/main/docs/runtime.md)
- [Unified Skill Guide](https://github.com/priaansh-gupta/beast-search/blob/main/docs/skills.md)
- [SDK Guide (Rust, Python, TypeScript, Go)](https://github.com/priaansh-gupta/beast-search/blob/main/docs/sdk.md)
- [FAQ](https://github.com/priaansh-gupta/beast-search/blob/main/FAQ.md)
- [Features](https://github.com/priaansh-gupta/beast-search/blob/main/FEATURES.md)
- [Benchmarks](https://github.com/priaansh-gupta/beast-search/blob/main/BENCHMARKS.md)

## License

Licensed under **AGPL-3.0-only** ([`LICENSE`](https://github.com/priaansh-gupta/beast-search/blob/main/LICENSE)). Commercial dual license available; see [`CLA.md`](https://github.com/priaansh-gupta/beast-search/blob/main/CLA.md).
