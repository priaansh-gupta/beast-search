---
name: jobs
description: "Zero-key job search across 10 ATS APIs, live feeds, and 109 boards."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/jobs` (`bs jobs`)

3-tier zero-key job search spanning 533 verified global employers across 10 ATS platforms (Greenhouse, Lever, Ashby, Workday, SmartRecruiters, Workable, Recruitee, Personio, Teamtailor, Breezy), 7+ free live feeds (RemoteOK, Remotive, Arbeitnow, Jobicy, Himalayas, WeWorkRemotely RSS, HN "Who's Hiring", LinkedIn guest), and 109 regional/global job boards. Deduplicates with RRF preferring ATS > Feed > Dork.

## When to Use

- Finding open roles by keyword, remote status, country, or region
- Checking a specific company's live ATS careers board (`--company`)
- Pulling salary-normalized, deduplicated listings as JSON

## CLI Usage

```bash
# Remote role search across all tiers
bs jobs "rust engineer" --remote --limit 15 --json

# Direct Tier 1 ATS lookup for a company
bs jobs --company stripe --query "backend" --json

# Filter by country/region or tier
bs jobs "frontend" --country IN --limit 10 --json
bs jobs "platform" --region europe --feeds-only --json
```

## MCP Usage

- **Full / custom mode:** `jobs(query?, company?, country?, region?, remote?, ats_only?, feeds_only?, limit?)`

## Notes

- Zero API keys or cookies required.
- Valid `--region` values: `global`, `india`, `europe`, `apac`, `americas`, `mena`, `africa`.
- Pair with `/hunter` to research company domains or `/news` for recent announcements.
