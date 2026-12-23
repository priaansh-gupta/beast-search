# Academic Paper Search (`bs papers`)

Beast Search (`bs papers`) is a free academic paper search CLI for arXiv, OpenAlex, Semantic Scholar, and Europe PMC with zero API keys. It returns structured titles, authors, abstracts, DOIs, and legal open-access `--extract` and `--download` workflows straight from your terminal or MCP client.

Back to [Docs Index](README.md) · [Books](books.md) · [Universities & Scholarships](academia.md) · [Datasets](dataset.md)

## Part 1 — Marketing Overview

Literature reviews often force researchers and engineers into a loop of opening four different academic search tabs, clicking past cookie banners, and manually deduplicating the same preprint. Paid research aggregators bundle those lookups behind enterprise licenses that independent developers, students, and small teams rarely need.

`bs papers` runs all four major open scholarly indexes in parallel from one command. Query broadly across every source, focus on a single database, or read and save openly licensed papers straight to disk without juggling browser tabs.

**Who uses `bs papers`:**
- **Machine learning engineers** checking recent preprints and verifying citations before summarizing a paper.
- **Biomedical & academic researchers** pulling open-access articles across multiple scholarly indexes at once.
- **AI coding agents** gathering structured titles, authors, abstracts, and DOIs in a single fast call.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs papers / MCP: papers"] --> FanOut["Concurrent Source Fan-Out"]
    FanOut --> A["arXiv API"]
    FanOut --> B["OpenAlex API (OA PDFs)"]
    FanOut --> C["Semantic Scholar API"]
    FanOut --> D["Europe PMC API"]
    A --> Merge["Merge, Deduplicate & Normalize"]
    B --> Merge
    C --> Merge
    D --> Merge
    Merge --> OA{"--extract / --download?"}
    OA -->|"Yes (legal OA only)"| DL["SSRF-Safe Fetch / Download"]
    OA -->|"No"| Out["Plain Text or --json Output"]
    DL --> Out
```

### CLI Syntax & Flags

```bash
bs papers <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Research topic, title, or author query. |
| `--source <LIST>` | all sources | Filter sources (`arxiv`, `openalex`, `semanticscholar`, `europepmc`). Repeatable or comma-separated. |
| `--extract` | `false` | Extract readable text from legal open-access paper pages/PDFs. |
| `--download <DIR>` | none | Download strictly legal open-access PDFs (arXiv, Europe PMC, OpenAlex OA) to `<DIR>`. |
| `--limit <N>` | `10` | Maximum results per source. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`) also apply.

### Examples

```bash
bs papers "retrieval augmented generation" --limit 5
bs papers "attention is all you need" --source arxiv,openalex --json
bs papers "attention is all you need" --extract
bs papers "mRNA vaccine efficacy" --source europepmc --limit 8
```

### MCP Tool

Tool name: `papers` (available in `full`, `custom`, and `discover` modes; part of the **43-tool** `full` catalog).

**Request:**

```json
{
  "name": "papers",
  "arguments": {
    "query": "retrieval augmented generation",
    "limit": 8
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Retrieval-Augmented Generation for Knowledge-Intensive NLP Tasks",
    "authors": ["Patrick Lewis", "Ethan Perez"],
    "year": 2020,
    "source": "arxiv",
    "url": "https://arxiv.org/abs/2005.11401"
  }
]
```

### `config.toml` Toggles

```toml
[features.research]
enabled = true
papers = true
```

Update from the CLI:

```bash
bs config set features.research.papers false
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP calls are bounded by `WorkLimiter` (4 concurrent executions). Fetched landing pages use `PageCache` (16 entries, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Public APIs such as Semantic Scholar enforce strict anonymous rate limits. If one source returns HTTP 429 or times out, the remaining sources still return results cleanly.
- **Self-Healing Errors:** Running `bs paper "transformers"` returns a structured `ErrorEnvelope`:

```json
{
  "error": "unrecognized subcommand 'paper'",
  "did_you_mean": "papers",
  "retry_example": "bs papers \"transformers\" --limit 5",
  "hint": "Use bs papers for academic paper search."
}
```

### Legal Open-Access & Safety Guarantees

- `--extract` and `--download` operate strictly on **legal, open-access, and public-domain** sources (arXiv, Europe PMC, OpenAlex OA PDFs).
- Paywalled publisher PDFs, DRM-protected editions, and unauthorized shadow libraries are never accessed or bypassed.
- Every download URL passes through SSRF validation, DNS pinning, redirect re-validation, and bounded response limits.

### FAQs

**Can I search multiple sources at once?**
Yes. Omit `--source` to query all four, or pass a comma-separated list like `--source arxiv,europepmc`.

**Why did one source return fewer results?**
Upstream rate limits or niche topic coverage can reduce a single provider's hit count while other sources still populate the response.

[Docs Index](README.md)
