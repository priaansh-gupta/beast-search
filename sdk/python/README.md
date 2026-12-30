# Beast Search Python SDK (`beast-search`)

Zero-runtime-dependency Python 3.10+ SDK wrapping the standalone `bs` (`bs.exe` on Windows) CLI (`v0.5.0` feature set) with typed methods, lifecycle hooks, timeout and output-size bounds, and self-healing `ErrorEnvelope` handling.

## Features

- **Zero dependencies**: Uses only the Python standard library.
- **Cross-platform binary resolution**: Resolves `bs` / `bs.exe` via explicit `binary` argument, `BS_BIN`, `PATH` (`shutil.which`), and standard local install directories.
- **No shell injection**: Always executes `subprocess.run([...], shell=False)`.
- **Bounded execution**: Configurable `timeout` and `max_output_bytes`.
- **Self-healing errors (`ErrorEnvelope`)**: Parses structured JSON error envelopes (`error` / `code`, `why` / `message`, `did_you_mean`, `suggestion` / `hint`, `example` / `retry_example`) into `BeastSearchError`, with a safe fallback for non-JSON stderr.
- **Lifecycle hooks**: `before_call`, `after_call`, and `on_error` receiving a `HookEvent` dataclass.
- **Config & runtime assets status**: `config_get`, `config_set`, `config_list`, `config_reset`, `config_sources_list`, `config_sources_init`, `config_sources_validate`, `config_sources_import_opml`, `config_sources_export_opml`, `sources`, and `runtime_assets_status` (`bs status --json`).

## Commands

Typed methods wrapping `--json` calls with argument arrays:

- **Core search, fetch & docs**: `search`, `search_batch`, `fetch`, `extract`, `crawl`, `map`, `batch`, `docs`, `research`, `dataset`, `git`, `pkg`, `papers`
- **Discovery, funding & travel**: `jobs`, `startups` (supports `mode="investors"`), `investors`, `sponsors`, `visas`, `communities`, `music` (supports `kind="sfx"`), `shop`, `deals`, `markets`, `academia_uni`, `academia_scholarships`, `academia_tests`, `academia_visa`, `academia_exchanges`
- **Social, media & news**: `media`, `news`, `maps`, `intent`, `patents`, `books`, `reddit`, `x`, `linkedin`, `youtube`, `insta`, `tiktok`, `facebook`, `doomscroll`
- **Lead finder, legal, consumer safety & watch**: `prospects` (`mode="b2b" | "b2c"`), `legal`, `safety`, `watch`, `watch_status`, `watch_price`, `watch_page`
- **Audits, recon, design, skills & local intel**: `audit`, `vuln`, `site_check`, `hunter`, `design`, `ui`, `fonts`, `colors`, `apis`, `free`, `skill_search`, `mcp_search`, `local`
- **Config, source overlays, analytics & runtime status**: `config_get`, `config_set`, `config_list`, `config_reset`, `config_sources_list`, `config_sources_init`, `config_sources_validate`, `config_sources_import_opml`, `config_sources_export_opml`, `sources`, `analytics`, `runtime_assets_status`
- **Thin CLI pass-through wrappers (pending CLI subcommand wire)**: `auth`, `hook`

> **CLI Omission (`fetch_batch`):** `fetch_batch` exists as an MCP `bs_run` action (`cli_subcommand: null` in `tests/parity_matrix.json`), not as a standalone `bs` CLI subcommand. The Python SDK therefore omits a `fetch_batch()` method; use `batch()` with multiple `fetch` steps or MCP `bs_run(action="fetch_batch")` instead.

## Runtime Assets Status

`runtime_assets_status()` returns a typed `RuntimeAssetsStatus` dataclass matching `schema/runtime_assets_status_v050.json` (`bs status --json`). In `v0.5.0`, `compact_extract_ready` is always `false` (retained for schema compatibility while structured extraction runs deterministically); `static_embed_ready` tracks the on-device semantic index:

```python
status = client.runtime_assets_status()
print(status.ready, status.version, status.compact_extract_ready, status.static_embed_ready)
```

## Quick Start

```python
from beast_search import BeastClient, BeastSearchError, CallbackHook

hook = CallbackHook(
    before_call=lambda ev: print(f"-> bs {ev.command}"),
    after_call=lambda ev: print(f"<- {ev.exit_code} ({ev.duration_ms:.1f}ms)"),
    on_error=lambda ev: print(f"!! {ev.error}"),
)

client = BeastClient(timeout=30.0, hooks=[hook])

try:
    results = client.search("rust async runtime", limit=5)
    page = client.fetch("https://example.com", format="md")
    investors = client.investors("developer tools", limit=5)
    sfx = client.music("rain", kind="sfx", limit=5)
    tier_info = client.runtime_assets_status()
except BeastSearchError as err:
    print(err.error, err.why, err.suggestion, err.example)
```

## Running Tests

```powershell
python -m unittest discover -s sdk/python/tests -t sdk/python -v
# or with pytest:
pytest sdk/python/tests
```

## Documentation

- [Beast Search README](../../README.md)
- [SDK Guide](../../docs/sdk.md)
- [FAQ](../../FAQ.md)
- [Benchmarks](../../BENCHMARKS.md)

## License

Licensed under `AGPL-3.0-only` (commercial dual license available; see root [`CLA.md`](../../CLA.md)).
