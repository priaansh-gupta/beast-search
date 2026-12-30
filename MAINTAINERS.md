# Maintainers

This file lists the active maintainers of **Beast Search (`bs`)**. See [`GOVERNANCE.md`](GOVERNANCE.md) for project governance and decision-making rules.

## Lead Maintainer

| Name | GitHub | Scope |
| :--- | :--- | :--- |
| **Priaansh Gupta** | [@priaansh-gupta](https://github.com/priaansh-gupta) | Project stewardship, architecture, releases, security triage |

## Workspace Ownership

All **14 workspace crates** (Rust `1.101.0`, MSRV `1.101`, Edition `2024`, `#![forbid(unsafe_code)]`) are maintained under the repository listed above:

- `bs-core` — shared primitives, SSRF/DNS-pinning guards, `ruzstd` Tier-A packs (`10` packs, `636,640 B`), config, fail-closed `bs auth` keyring, and pure safe-Rust `local_runtime` (`static-embed` on-device semantic indexing + deterministic extraction fallback)
- `bs-extract` — HTML/document extraction, DOM density pruning, `jaq` JSON filter, PDF/markup extractors, and Markdown conversion
- `bs-challenge` — sandboxed QuickJS-NG challenge runner and native SHA-256 Anubis PoW solver
- `bs-search` — zero-key multi-engine search and RRF fusion
- `bs-crawl` — bounded site crawler and `redb` frontier
- `bs-mcp` — single-tool MCP server (`bs_run`, `readOnlyHint: true`, `53` canonical read-only actions, `markets` #53)
- `bs-cli` — CLI binary (`bs`, including `bs status --json`, `bs hook`, `bs analytics`)
- `bs-social` — social discovery and news (`bs-social::news`, consolidated from legacy `bs-news`)
- `bs-dev` — developer, package, security, and git intelligence
- `bs-local` — read-only local search with fail-closed `allow_local_roots = []`, streaming `grep-searcher`, and AI session search
- `bs-jobs` — job boards and ATS parsers
- `bs-research` — academic, legal, financial, and cited research workflows
- `bs-osint` — passive web, domain, and identity lookups (`site_check`, `vuln`, SARIF export)
- `bs-sdk` — multi-language SDK surfaces and bindings

## Contact

- **Bugs & feature requests:** [GitHub Issues](https://github.com/priaansh-gupta/beast-search/issues)
- **Security vulnerabilities:** [Private Security Advisories](https://github.com/priaansh-gupta/beast-search/security/advisories/new) (see [`SECURITY.md`](SECURITY.md))
- **Commercial licensing inquiries:** Open an inquiry via [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) (see [`CLA.md`](CLA.md))

---

License: `AGPL-3.0-only` · Source: [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search)
