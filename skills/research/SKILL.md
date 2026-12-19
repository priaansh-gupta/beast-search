---
name: research
description: "Zero-LLM multi-hop deep research with RRF diversity, BM25 compression, and citations."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/research` (`bs research`)

Deterministic, zero-LLM deep research pipeline: 5-angle query decomposition (`overview`, `benchmarks`, `critiques`, `papers`, `recency`), recursive depth expansion (`1..=3`), RRF fusion with per-domain diversity caps, code-fence-safe Okapi BM25 passage compression, `[1]..[N]` inline citations, staleness flags, and numeric/year conflict detection.

## When to Use

- Building a cited research dossier on a technical, scientific, or market topic
- Gathering balanced viewpoints (benchmarks, critiques, academic papers, recent updates)
- Staying strictly within a token budget for downstream LLM synthesis

## CLI Usage

```bash
# Multi-hop research with token budget and JSON output
bs research "speculative decoding benchmarks" --depth 2 --budget-tokens 6000 --json

# Limit sources per domain and skip academic fan-out
bs research "postgres vs sqlite concurrency" --per-domain 2 --no-academic --json
```

## MCP Usage

- **Full / custom mode:** `research(query, depth?, budget_tokens?, per_domain?, no_academic?)`

## Notes

- Zero API keys and zero external LLM calls required.
- Use `--depth 1` for fast dossiers or `--depth 2`/`3` for broader recursive exploration.
- Academic fan-out queries arXiv, Europe PMC, and OpenAlex automatically unless `--no-academic` is passed.
- Cross-reference: `/search`, `/papers`, `/fetch`, `/news`.
