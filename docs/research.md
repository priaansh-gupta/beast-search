# Beast Search `research`: Zero-LLM Multi-Angle Deep Research

`bs research` runs recursive multi-angle research across web search and academic paper APIs, ranks sources with domain-diversity Reciprocal Rank Fusion (RRF), compresses context with BM25, and outputs `[1]..[N]` inline citations without calling any LLM API.

## Part 1 — Marketing Overview

Deep-research products typically lock you into monthly subscriptions or burn large LLM token budgets just to gather and deduplicate sources. Most of the time, you already have a capable assistant or your own judgment; what you actually need is a ranked, citation-ready evidence pack pulled from diverse domains.

`bs research` is an open-source deep research CLI with citations and zero API keys. It expands your question across multiple search angles, optionally fans out to free academic indexes (arXiv, Europe PMC, and OpenAlex), fuses results with Reciprocal Rank Fusion (RRF), caps how many pages any single domain can contribute, and compresses passages with BM25 to fit your token budget. Every excerpt carries a `[1]..[N]` inline citation.

Engineers, analysts, students, and AI agents use `bs research` when they want reproducible, verifiable briefs locally in a single Rust binary—separating source gathering from synthesis without black-box subscription lock-in.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    Q["Research query (depth 1..=3)"] --> ROUTER["Zero-LLM query expansion & intent/window filter"]
    ROUTER --> WEB["Meta-search (bs-search)"]
    ROUTER --> ACAD["Academic fan-out (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["Domain-diversity RRF (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["BM25 passage compression (--budget-tokens)"]
    BM25 --> OUT["Evidence pack with [1]..[N] citations"]
```

### CLI Syntax & Flags

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<QUERY>` | required | Research question or topic. |
| `--depth <N>` | `1` | Recursive expansion depth (`1..=3`). |
| `--per-domain <N>` | `2` | Maximum cited sources retained per domain. |
| `--no-academic` | `false` | Disable academic paper fan-out (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | Global compaction flag controlling the research compression token budget. |
| `--json` | `false` | Emit structured JSON instead of formatted Markdown. |

### MCP Tool & JSON Example

`research` is available in `full`, `discover`, and `custom` MCP modes.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

Additional MCP date and source filters: `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`), and `sources`.

Sample output (abbreviated):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### `config.toml` Toggles

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### Caching, Rate Limits & Self-Healing Errors

- Recursion depth is strictly clamped to `1..=3` to prevent runaway fan-out.
- `--per-domain` (default `2`) prevents a single SEO farm or wiki from monopolizing the bibliography.
- `--budget-tokens` (default `8000`) bounds the compressed output size before it enters an LLM context window.

Example self-healing error envelope (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### Honest Zero-Key Boundaries

`bs research` uses zero LLMs and zero paid search APIs. It produces ranked, cited excerpts rather than a prose essay written by a generative model. Pair its output with your local assistant or AI model to synthesize final conclusions, and verify critical facts directly against the linked `[1]..[N]` primary URLs.

### FAQs

**Does `bs research` require an OpenAI or Anthropic key?**
No. It performs zero-LLM query expansion, RRF ranking, and BM25 compression locally.

**Which academic sources does it query by default?**
arXiv, Europe PMC, and OpenAlex. Pass `--no-academic` (or `"academic": false` in MCP) to disable academic fan-out.

**How do I limit how many results come from the same website?**
Use `--per-domain 2` (or `1` for maximum domain diversity).

Back to [Docs Index](README.md).
