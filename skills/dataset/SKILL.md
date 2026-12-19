---
name: dataset
description: "Search open datasets across Hugging Face, Zenodo, OpenML, World Bank, OWID, and Data.gov."
license: "MIT OR Apache-2.0"
compatibility: "Requires bs binary or npx -y @priaansh-gupta/beast-search"
---

# Beast Search — `/dataset` (`bs dataset`)

Search 6 zero-key open dataset catalogs concurrently: Hugging Face, Zenodo, OpenML, World Bank, Our World in Data (OWID), and Data.gov (Catalog API v4).

## When to Use

- Finding ML training/evaluation datasets on Hugging Face or OpenML
- Pulling scientific archives from Zenodo
- Locating public economic, health, climate, or civic datasets from World Bank, OWID, or Data.gov

## CLI Usage

```bash
# Search across all 6 dataset sources
bs dataset "climate time series" --limit 5 --json

# Filter to specific sources
bs dataset "speech" --source huggingface,zenodo --limit 5 --json
```

## MCP Usage

- **Full / custom mode:** `dataset(query, sources?, limit?)`

## Notes

- Zero API keys required (Data.gov uses `DEMO_KEY` with rate-limit header tracking).
- Supported `--source` values: `huggingface`, `zenodo`, `openml`, `worldbank`, `owid`, `datagov`.
- Pair with `/papers` to find accompanying benchmarks and research papers.
