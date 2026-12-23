# Open Dataset Search (`bs dataset`)

Beast Search (`bs dataset`) queries six zero-key open data repositories in parallel: Hugging Face, Zenodo, OpenML, World Bank, Our World in Data (OWID), and Data.gov. It returns structured dataset metadata, descriptions, and direct links ready for ML pipelines or analysis.

Back to [Docs Index](README.md) · [Papers](papers.md) · [Books](books.md)

## Part 1 — Marketing Overview

Before any model gets trained or any chart gets drawn, someone has to find clean, licensed data. That usually means searching machine-learning hubs, jumping to scientific archives, checking global macro indicators, and digging through open government portals one by one.

Beast Search collapses six major open data portals into a single search. Ask for a topic once and receive normalized results across every repository at once, or narrow your search down to the exact catalog you need—with zero account tokens or data-broker subscriptions.

Who it's for:

- **Data scientists & ML engineers** discovering licensed datasets across multiple repositories in seconds.
- **Journalists & policy researchers** locating authoritative public statistics and government archives quickly.
- **Analysts & students** replacing repetitive portal browsing with one unified zero-key lookup.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs dataset / MCP: dataset"] --> FanOut["Concurrent Repository Fan-Out"]
    FanOut --> HF["Hugging Face Hub"]
    FanOut --> ZN["Zenodo"]
    FanOut --> OM["OpenML"]
    FanOut --> WB["World Bank"]
    FanOut --> OW["Our World in Data"]
    FanOut --> DG["Data.gov"]
    HF --> Out["Plain Text or --json Output"]
    ZN --> Out
    OM --> Out
    WB --> Out
    OW --> Out
    DG --> Out
```

### CLI Syntax & Flags

```bash
bs dataset <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Dataset search query. |
| `--source <LIST>` | all sources | Filter dataset sources (`huggingface`, `zenodo`, `openml`, `worldbank`, `owid`, `datagov`). Repeatable or comma-separated. |
| `--limit <N>` | `5` | Maximum results per source. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`) also apply.

### Examples

```bash
bs dataset "climate temperature" --limit 5
bs dataset "instruction tuning" --source huggingface --json
bs dataset "gdp per capita" --source worldbank,owid
```

### MCP Tool

Tool name: `dataset` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "dataset",
  "arguments": {
    "query": "solar energy generation",
    "source": "owid",
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Electricity generation from solar",
    "source": "owid",
    "url": "https://ourworldindata.org/grapher/solar-energy-consumption",
    "description": "Annual solar electricity generation by country."
  }
]
```

### `config.toml` Toggles

```toml
[features.research]
enabled = true
dataset = true
```

Update from the CLI:

```bash
bs config set features.research.dataset false
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP calls are bounded by `WorkLimiter` (4 concurrent executions). Any dataset landing pages read afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Each public repository enforces its own anonymous rate limits. If one source times out or throttles, the remaining sources still return their matches.
- **Self-Healing Errors:** Running `bs datasets "housing"` returns an `ErrorEnvelope`:

```json
{
  "error": "unrecognized subcommand 'datasets'",
  "did_you_mean": "dataset",
  "retry_example": "bs dataset \"housing\" --limit 5",
  "hint": "Use bs dataset for open dataset search."
}
```

### Honest Zero-Key Boundaries

- Only public, unauthenticated dataset metadata is returned.
- Gated Hugging Face datasets (requiring license acceptance or a user token) and private enterprise data warehouses are not accessible without external credentials.
- `bs dataset` locates and describes datasets; it does not bulk-download multi-gigabyte archives automatically.

### FAQs

**Can I search only Hugging Face or World Bank?**
Yes. Pass `--source huggingface` or `--source worldbank,owid` on the CLI, or `source` in MCP.

**Do I need a Hugging Face or Data.gov token?**
No. All six repositories are queried via zero-key public endpoints.

[Docs Index](README.md)
