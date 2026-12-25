# Benchmarks & Live Smoke Matrix (`bs bench`)

`bs bench` runs live bot-detection fetch benchmarks (`61` sites in `v0.4.0` reference run), authoritative-domain search benchmarks (`30` queries), and a CLI smoke matrix (`--smoke`) with Peak RSS reporting and JSON output. It lets maintainers and power users measure real-world pass rates, median and p95 latency, and memory footprint directly from the binary.

## Part 1 — Marketing Overview

Scrapers and search wrappers often look fast on a single demo link and quietly regress across real websites protected by bot filters, rate limits, or shifting page layouts. Without a repeatable, polite benchmark, drops in reliability, latency, or memory slip into releases unnoticed.

Beast Search gives you transparent, repeatable performance numbers—and lets you record live responses once and replay them offline with zero network calls so testing never hammers your home IP.

Who it's for:

- **Maintainers & contributors** verifying search reliability, fetch pass rates, and memory usage before cutting a release.
- **Self-hosters & power users** running polite, cooldown-aware checks against their own network without tripping rate limits.
- **CI pipelines** replaying saved snapshots completely offline for fast, deterministic regression testing.

---

## Part 2 — Technical Reference

In the verified `v0.4.0` reference run (`27.774 MiB` / `29,123,072` B stripped Fat-LTO binary, `93.57 ms` median warm startup, `15` pure-safe-Rust crates, `918` passed / `0` failed / `0` ignored tests):

- **Live search (`--search`):** **`30 / 30` (`100.0%`)**, `0.6729 s` median, `0.9598 s` p95, `20.28 MiB` RSS.
- **Bot-protected fetch (`--bots`):** **`43 / 61` (`70.49%`)** batch run (`1.1136 s` median, `3.2257 s` p95, `36.47 MiB` RSS); `www.manomano.it/` verified **PASS** (`fai da te`) on single clean paced fetch → **`44 / 61` (`72.13%`)**.
- **HTML parse (`bs_5000`):** `1.1084 ms` avg (`0.7468 ms` parse, `0.2188 ms` `css_texts(.item)`), **`34.0×` faster** than Python `BeautifulSoup4 + html5lib` (`37.70 ms` baseline).

### Architecture Diagram

```mermaid
flowchart LR
    A["bs bench (CLI)"] --> B{"Suite Selection"}
    B -- "--smoke" --> C["run_smoke (CLI subprocess matrix)"]
    C --> D["PASS / WARN / FAIL Report"]
    B -- "--bots" --> E["bots_sites.json (61 sites in v0.4.0 run)"]
    E --> F["Semaphore (concurrency)"]
    F --> G["BeastFetcher::fetch"]
    B -- "--search" --> H["SEARCH_QUERIES (30 queries)"]
    H --> R{"--replay-dir / --record-dir?"}
    R -- "Replay hit" --> K["collect_suite (median / p95)"]
    R -- "Live" --> CB["EngineHealth (engine_health.json)"]
    CB --> I["Serialized Delay (1200ms + 0-400ms jitter)"]
    I --> J["MetaSearchEngine::search"]
    G --> K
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
| `--bots` | `true` if neither `--bots` nor `--search` is set | Run the bot-detection benchmark (`testdata/bots_sites.json`, 61 sites in `v0.4.0`). |
| `--search` | `true` if neither `--bots` nor `--search` is set | Run the 30-query authoritative-domain search benchmark. |
| `--smoke` | `false` | Run the live-trial CLI smoke matrix across commands (`PASS` / `WARN` / `FAIL`). |
| `--bots-file <PATH>` | embedded `testdata/bots_sites.json` | Custom path to a `bots_sites.json` fixture file. |
| `--limit <N>` | none | Cap the number of sites, queries, or smoke cases executed. |
| `--concurrency <N>` | `6` | Maximum concurrent benchmark tasks (clamped to `1` for `--search` to avoid rate-limit trips). |
| `--delay-ms <MS>` | `1200` | Polite delay in milliseconds between consecutive live search queries, plus deterministic `0–400 ms` SHA-256 jitter (never applied on replayed queries). |
| `--cooldown-aware <BOOL>` | `true` | Honor disk-persisted circuit-breaker cooldowns (`engine_health.json`) and skip querying when all allowlisted engines are in active cooldown. |
| `--max-queries <N>` | none | Explicit upper cap on search queries executed. |
| `--engines <CSV>` | all engines | Optional comma-separated allowlist of engines to evaluate (e.g. `--engines ddg,brave`). |
| `--record-dir <DIR>` | none | Save live search responses once to disk and reuse existing files on subsequent runs. |
| `--replay-dir <DIR>` | none | Replay saved search responses strictly offline (zero network requests; skips `build_services` when `--bots` is false). |
| `--json` | `false` | Emit structured JSON report. |

Common examples:

```bash
# Quick CLI smoke test (first 5 commands)
bs bench --smoke --limit 5

# Full bot-detection benchmark as JSON
bs bench --bots --concurrency 6 --json

# Polite live search benchmark capped at 5 queries, recording snapshots
bs bench --search --max-queries 5 --delay-ms 1200 --record-dir ./bench-cache

# Pure offline replay (zero outbound requests)
bs bench --search --replay-dir ./bench-cache --json

# Evaluate a specific engine allowlist while honoring cooldowns
bs bench --search --engines duckduckgo,mojeek --cooldown-aware true --limit 10

# Custom bot fixture file
bs bench --bots --bots-file ./my_sites.json --json
```

### Example JSON Output

```json
{
  "bots": {
    "total": 61,
    "passed": 43,
    "pass_rate_pct": 70.49,
    "median_secs": 1.1136,
    "p95_secs": 3.2257,
    "failures": []
  },
  "search": {
    "total": 30,
    "passed": 30,
    "pass_rate_pct": 100.0,
    "median_secs": 0.6729,
    "p95_secs": 0.9598,
    "replayed_queries": 0,
    "recorded_queries": 30,
    "failures": []
  },
  "peak_rss_bytes": 38241280
}
```

### IP-Safe Circuit Breaker & `Retry-After`

- **Disk-persisted health cache:** `EngineHealth::with_default_persistence(...)` stores circuit-breaker state at `<cache_dir>/beast-search/engine_health.json` (`version: 1`, `{ until_epoch_ms, reason, streak }` per engine) using atomic sibling temp-file + `rename` writes, with safe fallback on unwritable paths or corrupt JSON.
- **`Retry-After` parsing:** `parse_retry_after` / `parse_retry_after_header` accepts both delta-seconds and RFC 9110 IMF-fixdate headers, clamped to `MAX_RETRY_AFTER` (1 hour), via `trip_breaker_with_retry_after(...)`.
- **Polite jitter:** Consecutive live queries sleep `delay_ms` plus deterministic `0..=400 ms` jitter; offline replayed queries never sleep.
- **No bypasses:** Zero Tor rotation, zero proxy hopping, and zero CAPTCHA bypasses.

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
