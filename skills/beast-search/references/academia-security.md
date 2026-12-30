# Academia & Security Reference

Actions: `papers`, `patents`, `books`, `academia`, `osint` (alias `hunter`), `vuln` (aliases `cve`, `sec`), `site_check`, `skill_search` (aliases `mcp_search`, `skill`).

## 1. Scholarly & Open Library Research
- **`papers`**: Concurrent search across `arxiv`, `openalex`, `semanticscholar`, and `europepmc` with DOI/title canonical deduplication and recency + citation ranking.
  ```bash
  bs papers "speculative decoding" --limit 10 --json
  bs papers "protein folding" --source arxiv,europepmc --limit 5 --json
  ```
- **`patents`**: Zero-key Google Patents search by keyword, assignee, or inventor with domain-validated fallback. Informational only, not legal advice.
  ```bash
  bs patents "solid state battery electrolyte" --limit 10 --json
  ```
- **`books`**: Strictly legal open-access, public-domain, and bibliographic metadata records (Open Library, Project Gutenberg, Standard Ebooks, Internet Archive open collections, DOAB).
  ```bash
  bs books "distributed systems" --limit 10 --json
  ```
- **`academia`**: Subcommands for universities (`uni [--compare]`), scholarships (`scholarships [--ics-out file.ics]`), entrance exams (`tests [--live-dates]`), 10 official student visa portals (`visa --country <ISO2>`), and exchanges/regional registries (`exchanges [--registries]`). For non-student visas across 15 governments, use `visas` in [business-life.md](business-life.md).
  ```bash
  bs academia uni "ETH Zurich" --country CH --json
  bs academia uni "MIT,Stanford" --compare --json
  bs academia scholarships --country DE --level masters --json
  bs academia visa --country GB --json
  bs academia exchanges --region europe --registries --json
  ```

## 2. Passive Security & Identity Lookup
- **`osint` / `hunter`**: Primary CLI `bs hunter` (backwards-compatible alias `bs osint`). Strictly passive, non-destructive, zero-key reconnaissance:
  - `--handle`: username lookup across 480+ declarative site signatures
  - `--rdap`: IANA RDAP domain registration records
  - `--subdomains`: passive Certificate Transparency enumeration (`crt.sh`, CertSpotter, HackerTarget fallbacks)
  - `--tech`: Wappalyzer-compatible technology stack fingerprinting
  ```bash
  bs hunter octocat --handle --limit 50 --json
  bs hunter example.com --rdap --json
  bs hunter example.com --subdomains --json
  bs hunter https://example.com --tech --json
  ```
  Respect privacy, terms of service, and authorized-scope boundaries.
- **`vuln`** (aliases `cve`, `sec`): Public vulnerability/advisory lookup. Pair with `bs pkg --manifest <lockfile>` for dependency CVE scanning.
- **`site_check`**: Site health/security/metadata inspection. Hyphens normalize automatically (`site-check` -> `site_check`).
- **`skill_search`** (aliases `mcp_search`, `skill`): Search public agent skills and MCP servers.
