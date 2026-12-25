# Price, Restock & Page-Diff Watch (`bs watch`)

Back to [Docs Index](README.md) · [Shopping](shop.md) · [Deals](deals.md) · [Local Files](local.md)

## Part 1 — Marketing Overview

Waiting for an item to hit its lowest price, waiting for a sold-out product to come back in stock, or checking whether a terms page quietly changed usually means refreshing browser tabs or signing up for ad-heavy tracker apps that harvest your shopping history.

`bs watch` tracks those changes **locally and privately**. Record price and stock observations to catch all-time lows and restock flips immediately, or snapshot web pages to detect content changes over time—all stored in a simple local state file on your own machine.

**Who uses `bs watch`:**
- **Smart shoppers** catching genuine all-time price lows and instant out-of-stock to in-stock restock flips.
- **Developers & compliance watchers** detecting silent edits on changelogs, status pages, pricing pages, or policies.
- **Automation & AI workflows** persisting local watch state across scheduled runs without external databases or accounts.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["bs watch price | page | status"] --> Store["WatchStateStore<br/>(atomic JSON + SHA-256)"]
    Store --> State["watch_state.json<br/>(TrackedItemState map)"]
    State --> ATL["AllTimeLow Alert"]
    State --> RF["RestockFlip Alert<br/>(OutOfStock -> InStock)"]
    State --> PD["PageDiff Alert<br/>(SHA-256 snapshot diff)"]
    ATL --> Out["format_watch_alert / --json"]
    RF --> Out
    PD --> Out
```

### CLI Subcommands & Flags

#### 1. `bs watch price`

Record a price and stock observation for a tracked item key. Emits an `AllTimeLow` alert when `price_cents` beats the stored minimum, and a `RestockFlip` alert on an `OutOfStock -> InStock` transition.

```bash
bs watch price --key <KEY> --price-cents <CENTS> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--key <KEY>` | required | Unique identifier for the watched item. |
| `--price-cents <CENTS>` | required | Observed price in integer minor units (e.g., `1999` for `$19.99`). |
| `--currency <CODE>` | `USD` | Currency code (uppercased automatically). |
| `--stock <STATUS>` | `unknown` | Stock state: `in` / `in_stock` / `in-stock` / `available`, `out` / `out_of_stock` / `out-of-stock` / `sold_out`, or `unknown`. |
| `--url <URL>` | none | Optional source URL attached to the snapshot. |
| `--state-file <PATH>` | OS cache path | Override the local JSON state file location. |
| `--json` | `false` | Emit structured JSON (`Vec<WatchAlert>`). |

#### 2. `bs watch page`

Snapshot a web page (fetched via `--url`) or inline content (`--body`), hash it with SHA-256, and emit a `PageDiff` alert if the snapshot changed since the previous run.

```bash
bs watch page --key <KEY> (--url <URL> | --body <TEXT>) [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--key <KEY>` | required | Unique identifier for the watched page. |
| `--url <URL>` | none | Public HTTP(S) URL to fetch and snapshot. |
| `--body <TEXT>` | none | Inline text body to snapshot directly (offline / script use). |
| `--state-file <PATH>` | OS cache path | Override the local JSON state file location. |
| `--json` | `false` | Emit structured JSON (`Option<WatchAlert>`). |

#### 3. `bs watch status`

Inspect all currently tracked items, their last recorded prices, and stock states.

```bash
bs watch status [--state-file <PATH>] [--json]
```

### JSONPath & CSS Watch Expressions (`v0.4.0`)

In `v0.4.0`, `bs watch` supports **JSONPath** and **CSS selector** watch expressions (inspired by `changedetection.io`) so page diffs can target specific fields, prices, or DOM regions instead of hashing noisy full-page HTML.

### State Persistence

By default, `bs watch` persists state atomically to:
- `$XDG_CACHE_HOME/beast-search/watch_state.json` (Linux / XDG)
- `%LOCALAPPDATA%\beast-search\watch_state.json` (Windows)
- `$HOME/.cache/beast-search/watch_state.json` (fallback)

Writes are atomic JSON via `WatchStateStore` (`serde_json` + `sha2`), avoiding partial-write corruption and requiring zero external database binaries.

### Examples

```bash
# Record an initial out-of-stock observation
bs watch price --key "sony-wh1000xm5" --price-cents 29900 --currency USD --stock out

# Detect a restock flip + new all-time low (ATL)
bs watch price --key "sony-wh1000xm5" --price-cents 24900 --currency USD --stock in --json

# Watch a public pricing or changelog page for diffs
bs watch page --key "example-pricing" --url https://example.com/pricing --json

# Inspect all watched items
bs watch status --json
```

### Error Handling & Safety Notes

- `bs watch page` requires either `--url` or `--body`; omitting both returns a configuration error.
- Remote `--url` fetches flow through Beast Search's SSRF-guarded fetcher.
- All state lives strictly on local disk; nothing is uploaded or synced to any cloud service.

### Module Reference

Implemented in `crates/bs-local/src/watch.rs` (`WatchStateStore`, `StockStatus`, `PriceSnapshot`, `PageSnapshot`, `WatchAlertKind`, `WatchAlert`, `TrackedItemState`, `WatchState`, `format_watch_alert`) and wired in `crates/bs-cli/src/wire_v21.rs`.
