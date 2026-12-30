# Global Markets & Macro Sources (`bs markets`)

Beast Search (`bs markets`) provides a **zero-key, read-only source router** covering **109 curated HTTPS public market, central bank, filings, crypto, DeFi, prediction market, trade, commodities, sanctions, and macro endpoints** across **70 country/jurisdiction codes** (plus `GLOBAL`) and all **6 regions** (`global`, `americas`, `europe`, `asia-pacific`, `middle-east`, `africa`).

Back to [Docs Index](README.md) · [Datasets](dataset.md) · [News & Feeds](news.md) · [Investors](investors.md) · [Legal](legal.md)

## Overview

Global financial and trade data lives behind inconsistent endpoints, some require custom `Accept` headers, others return legacy `windows-1251` bytes, serve JSON with `Content-Type: text/html`, or send HTTP `200` payloads containing soft-429 rate-limit errors.

`bs markets` resolves those endpoints deterministically with **zero mandatory API keys** and surfaces operational caveats (required headers, character-encoding hints, and rate limits) right alongside each result. Every response embeds the mandatory non-financial, non-legal, non-sanctions-compliance disclaimer.

**Who uses `bs markets`:**
- **Analysts & researchers** locating official central bank, filings, macro, and trade feeds without signing up for paid aggregators.
- **Crypto & DeFi builders** inspecting public spot tickers, derivatives summaries, TVL APIs, and prediction market endpoints.
- **AI agents & MCP clients** routing structured market lookups via `bs_run` (`action: "markets"`) with predictable JSON and offline/stub support.

---

## Architecture

```mermaid
flowchart LR
    CLI["CLI: bs markets / MCP: bs_run (markets)"] --> Norm["Normalize country & category aliases"]
    Norm --> Router["MARKET_SOURCES Registry (109 HTTPS specs, 70 countries + GLOBAL)"]
    Router --> Mode{"--offline?"}
    Mode -->|"Yes"| Stub["execute_markets_offline_or_stub()"]
    Mode -->|"No"| Route["route_markets()"]
    Stub --> Out["JSON or Text + Warnings + MARKETS_DISCLAIMER"]
    Route --> Out
```

---

## CLI Syntax & Flags

```bash
bs markets [QUERY] [OPTIONS]
```

| Argument / Flag | Default | Description |
| :--- | :--- | :--- |
| `[QUERY]` | *(all)* | Optional free-text query matched against source `id`, `name`, `country`, `region`, `category`, `endpoint_url`, `accept_header`, and `rate_note`. |
| `--country <ISO>` | *(all)* | Optional ISO 3166-1 alpha-2 country/jurisdiction filter (e.g. `US`, `MY`, `GB`, `GLOBAL`). Common aliases normalize automatically: `UK`/`GBR` → `GB`, `USA` → `US`, `UAE` → `AE`, `INT`/`INTL`/`WORLD` → `GLOBAL`. |
| `--category <CAT>` | *(all)* | Filter by one of the 10 canonical categories (see table below). |
| `--limit <N>` | `25` | Maximum sources returned (`0` short-circuits immediately with empty `sources` and the disclaimer; capped at `100`). |
| `--offline` | `false` | Force offline/stub routing mode without network requests (`offline: true` + offline warning). |
| `--json` | `false` | Emit structured JSON output. |

Global compaction flags (`--text-only`, `--max-chars <N>`, `--budget-tokens <N>`, `--quiet`, `--no-color`) apply to text output.

### Supported Categories (10)

| Category | Accepted Aliases | Scope |
| :--- | :--- | :--- |
| `central-banks` | `central-bank`, `cb`, `fx`, `rates` | Central bank policy rates, exchange rates, and SDMX feeds. |
| `equities` | `equity`, `stocks` | Equity identifiers, symbol directories, and exchange statistics. |
| `filings` | `filing`, `edgar`, `lei` | Corporate filings (e.g. SEC EDGAR) and entity identifier registries (GLEIF LEI). |
| `crypto` | `cex`, `dex` | Public spot, derivatives, and orderbook tickers for digital assets. |
| `defi` | `tvl`, `stablecoins` | Decentralized finance TVL, stablecoin, and yield aggregators. |
| `prediction` | `predictions`, `polymarket`, `kalshi` | Public prediction market metadata and orderbooks. |
| `trade` | `maritime`, `supply-chain`, `chokepoints` | Merchandise trade, maritime chokepoints, and supply-chain pressure. |
| `commodities` | `commodity` | Commodity spot benchmarks and positioning reports. |
| `sanctions` | `ofac`, `sdn` | Official public sanctions lists (UN SC, OFAC SDN, UK FCDO). |
| `macro` | `macroeconomics`, `fiscal` | Sovereign fiscal, inflation, FX, and macro indicators. |

### Supported Regions (6)

`global`, `americas`, `europe`, `asia-pacific`, `middle-east`, `africa`

---

## Examples

```bash
# Route Malaysian central bank FX feeds as JSON
bs markets bnm --country MY --category central-banks --json

# List US filings and sanctions sources
bs markets --country US --category filings --json
bs markets ofac --country US --category sanctions --json

# Inspect crypto & DeFi endpoints with a compact limit
bs markets --category defi --limit 5 --json

# Run deterministic offline/stub routing
bs markets portwatch --offline --json

# Short-circuit with limit 0 (returns disclaimer and empty sources)
bs markets --limit 0 --json
```

---

## JSON Output Shape

```json
{
  "action": "markets",
  "query": "bnm",
  "country": "MY",
  "category": "central-banks",
  "sources": [
    {
      "id": "bnm-exchange-rate",
      "name": "...",
      "country": "MY",
      "region": "asia-pacific",
      "category": "central-banks",
      "endpoint_url": "https://...",
      "accept_header": "application/vnd.BNM.API.v1+json",
      "encoding_hint": "utf-8",
      "rate_note": "...",
      "zero_key": true
    }
  ],
  "disclaimer": "Informational public market and trade data only. Not financial, investment, legal, or sanctions-compliance advice.",
  "supported_countries_count": 70,
  "offline": false,
  "warnings": [
    "BNM Open API requires header Accept: application/vnd.BNM.API.v1+json."
  ]
}
```

---

## MCP Usage (`bs_run`)

`markets` is canonical read-only action **`#53`** on the unified `bs_run` MCP tool (`readOnlyHint: true`).

```json
{
  "name": "bs_run",
  "arguments": {
    "action": "markets",
    "query": "edgar",
    "country": "US",
    "category": "filings",
    "limit": 5
  }
}
```

---

## Endpoint Quirks, Warnings & Helpers

When matched sources carry known protocol quirks, `bs markets` emits explicit `warnings` entries and `bs-social::markets` provides pure-Rust helpers:

| Source | Quirk | Built-in Helper / Guidance |
| :--- | :--- | :--- |
| `imf-portwatch-chokepoints` | ArcGIS can return HTTP `200` with embedded soft-429/rate-limit JSON. | `detect_portwatch_soft_429(body)` checks structured `error`/`message` fields without false positives on numeric data. |
| `cbr-ru-fx-xml` | Bank of Russia XML serves `windows-1251` bytes. | `decode_windows_1251(bytes)` converts raw bytes to UTF-8 before XML parsing. |
| `bnm-exchange-rate` | Requires `Accept: application/vnd.BNM.API.v1+json`. | Surfaced in `accept_header` and `warnings`. |
| `bcrp-data-api` | May serve JSON with `Content-Type: text/html`. | Parse the response body directly as JSON. |
| `sec-edgar-submissions` / `sec-edgar-tickers` | Requires a descriptive `User-Agent` header and enforces `<= 10 req/s`. | `parse_sec_edgar_submissions_count(json)` sums recent and archived filings. |
| `defillama-protocol` / `defillama-protocols` | Multiple payload shapes (summary, series array, `currentChainTvls`). | `parse_defillama_protocol_tvl(json)` extracts `(name, tvl_usd)` while excluding synthetic chain keys. |

---

## Mandatory Disclaimer

> Informational public market and trade data only. Not financial, investment, legal, or sanctions-compliance advice.

[Docs Index](README.md)
