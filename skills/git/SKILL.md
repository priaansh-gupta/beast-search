---
name: git
description: "Ingest Git repos into LLM digests, Mermaid diagrams, wikis, and registry search."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/git` (`bs git`)

Turn any GitHub repo, Git URL, or local repository into a compact LLM-ready digest, Mermaid architecture diagram, module wiki with `llms.txt`, or search code registries (`github`, `crates`, `npm`, `pypi`) and curated `awesome-*` lists.

## When to Use

- Understanding an unfamiliar codebase quickly without cloning manually
- Generating Mermaid module/import diagrams (`--diagram`) or wikis (`--wiki`)
- Searching open-source repositories, packages, or `awesome-*` lists

## CLI Usage

```bash
# Ingest a repo with diagram and wiki generation
bs git owner/repo ingest --diagram --wiki --json

# Compress digest by stripping comments/blank lines
bs git https://github.com/owner/repo --ingest --compress --subpath src --json

# Search repositories or curated awesome-* lists
bs git search "rust mcp" --limit 10 --json
bs git --awesome "rust" --limit 10 --json
```

## MCP Usage

- **Full / custom mode:** `git(target, ingest?, compress?, diagram?, wiki?, search?, awesome?, branch?, subpath?, limit?)`

## Notes

- Zero API keys required for public repositories.
- Positional aliases supported: `ingest`, `diagram`, `wiki`, `search`.
- Pair with `/docs` for live API docs or `/pkg` for dependency advisories.
