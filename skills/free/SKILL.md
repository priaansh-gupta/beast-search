---
name: free
description: "Find free tiers and credits for devs, students, startups, OSS, and designers."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/free` (`bs free`)

Search an embedded directory of verified free tiers, credits, and creator resources across 5 categories: `dev` (developer free tiers), `students` (education packs and IDE/cloud credits), `startups` (cloud/infra startup credits), `opensource` (CI, hosting, docs, and security for OSS), and `designers` (free design tools and assets).

## When to Use

- Choosing free-tier hosting, databases, CI, auth, or monitoring for a project
- Checking student packs, open-source grants, or startup cloud credit programs
- Discovering free design and creator software

## CLI Usage

```bash
# Search across all free-tier categories
bs free "postgres" --json

# Filter by category (dev, students, startups, opensource, designers)
bs free --category students --json
bs free "ci" --category opensource --json
bs free "credits" --category startups --json
```

## MCP Usage

- **Full / custom mode:** `free` (when registered) — filter by query and category.

## Notes

- Zero API keys and works offline from the embedded directory.
- Verify vendor eligibility and current quota terms on the provider site before committing.
- Pair with `/apis` for public no-auth APIs and `/ui` for open-source UI libraries.
