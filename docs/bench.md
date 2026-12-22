# Benchmarks & Live Smoke Matrix (`bs bench`)

`bs bench` runs live bot-detection fetch benchmarks (`61` sites in `v0.2.0` reference run), authoritative-domain search benchmarks (`30` queries), and a CLI smoke matrix (`--smoke`) with Peak RSS reporting and JSON output. It lets maintainers and power users measure real-world pass rates, median and p95 latency, and memory footprint directly from the binary.

## Part 1 — Marketing Overview

Scrapers and search wrappers often look fast on a single demo URL and quietly regress across real sites protected by bot filters, rate limits, or shifting HTML layouts. Without a repeatable check, drops in latency, memory, or exit reliability slip into releases unnoticed.

`bs bench` gives you transparent, empirical numbers in one command. In the verified `v0.2.0` release run (`26.647 MiB` stripped Fat-LTO binary, `54.16 ms` warm startup, `688` workspace tests passing with `0` `unsafe` blocks and `0` CVEs):

- **Live search (`--search`):** **`29 / 30` (`96.67%`)**, `0.7565 s` median, `1.3159 s` p95, `20.57 MiB` RSS.
- **Bot-protected fetch (`--bots`):** **`44 / 61` (`72.13%`)**, `1.4579 s` median, `5.1848 s` p95, `41.42 MiB` RSS.
- **HTML parse (`bs_5000`):** `1.0099 ms` avg (`0.5272 ms` parse, `0.1564 ms` CSS).

It replaces brittle one-off shell scripts and external load-testing runners when validating a local build or comparing upgrades.

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    A["bs bench (CLI)"] --> B{"Suite Selection"}
    B -- "--smoke" --> C["run_smoke (CLI subprocess matrix)"]
    C --> D["PASS / WARN / FAIL Report"]
    B -- "--bots" --> E["bots_sites.json (61 sites in v0.2.0 run)"]
    E --> F["Semaphore (concurrency)"]
    F --> G["BeastFetcher::fetch"]
    B -- "--search" --> H["SEARCH_QUERIES (30 queries)"]
    H --> I["Serialized Rate-Limit Queue (1)"]
    I --> J["MetaSearchEngine::search"]
    G --> K["collect_suite (median / p95)"]
    J --> K
    K --> L["query_peak_rss_bytes"]
    L --> M["Text or JSON BenchReport"]
```

### Exact CLI Syntax & Flags

```text
bs bench [OPTIONS]
```

| Flag | Default | Description |
| --- | --- | --- |
| `--bots` | `true` if neither `--bots` nor `--search` is set | Run the bot-detection benchmark (`testdata/bots_sites.json`, 61 sites in `v0.2.0`). |
| `--search` | `true` if neither `--bots` nor `--search` is set | Run the 30-query authoritative-domain search benchmark. |
| `--smoke` | `false` | Run the live-trial CLI smoke matrix across commands (`PASS` / `WARN` / `FAIL`). |
| `--bots-file <PATH>` | embedded `testdata/bots_sites.json` | Custom path to a `bots_sites.json` fixture file. |
| `--limit <N>` | none | Cap the number of sites, queries, or smoke cases executed. |
| `--concurrency <N>` | `6` | Maximum concurrent benchmark tasks (clamped to `1` for `--search` to avoid rate-limit trips). |
| `--json` | `false` | Emit structured JSON report. |

Common examples:

```bash
# Quick CLI smoke test (first 5 commands)
bs bench --smoke --limit 5

# Full bot-detection benchmark as JSON
bs bench --bots --concurrency 6 --json

# Search accuracy & latency benchmark (capped at 10 queries)
bs bench --search --limit 10

# Custom bot fixture file
bs bench --bots --bots-file ./my_sites.json --json
```

### Example JSON Output

```json
{
  "bots": {
    "total": 61,
    "passed": 44,
    "pass_rate_pct": 72.13,
    "median_secs": 1.4579,
    "p95_secs": 5.1848,
    "failures": []
  },
  "search": {
    "total": 30,
    "passed": 29,
    "pass_rate_pct": 96.67,
    "median_secs": 0.7565,
    "p95_secs": 1.3159,
    "failures": []
  },
  "peak_rss_bytes": 43429888
}
```

### `config.toml` Toggles

`bs bench` uses the standard runtime stack (`build_services(true)` with offline QuickJS challenge solving enabled) and does not require any special `config.toml` section.

### Rate Limits, Memory & Error Handling

- **Search serialization:** `run_search_suite` clamps concurrency to `1` so all 30 queries share one rate-limit budget instead of tripping concurrent CAPTCHA or `429` cooldowns.
- **Peak RSS reporting:** Queries `PeakWorkingSet64` on Windows and `VmHWM` from `/proc/self/status` on Linux (omitted on other platforms).
- **Smoke statuses:** `PASS` means exit 0 with non-empty stdout and no fatal errors; `WARN` means exit 0 with an explicit warning diagnostic (e.g., gated social auth wall or fallback); `FAIL` means non-zero exit code or silent empty stdout.
- **Self-healing error example:** Passing an invalid JSON file to `--bots-file` fails cleanly with `invalid bots JSON: ...` before issuing any network requests.

### Honest Zero-Key Boundaries

- Benchmarks hit live public websites and free search engines using zero API keys.
- Pass rates fluctuate with network conditions, ISP IP reputation, and upstream rate limits; gated social commands in `--smoke` may report `WARN` when no session cookie or CDP endpoint is configured.

### FAQ

**What happens if I run `bs bench` with no flags?**
It runs both `--bots` and `--search` suites and prints pass rates, median/p95 latencies, and Peak RSS.

**Why does `--search` ignore `--concurrency 6`?**
To avoid tripping concurrent per-engine `429` or CAPTCHA cooldowns across free search providers, the search suite serializes queries while keeping `--bots` concurrent.

**How do I run a quick health check after installing or updating?**
Run `bs bench --smoke --limit 8` to verify core commands return real output with exit code `0`.

[Docs Index](README.md)
