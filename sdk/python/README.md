# Beast Search Python SDK (`beast-search`)

Zero-runtime-dependency Python 3.10+ SDK wrapping the standalone `bs` (`bs.exe` on Windows) CLI (`v0.4.0` feature set) with typed methods, lifecycle hooks, timeout and output-size bounds, and self-healing `ErrorEnvelope` handling.

## Features

- **Zero dependencies**: Uses only the Python standard library.
- **Cross-platform binary resolution**: Resolves `bs` / `bs.exe` via explicit `binary` argument, `BS_BIN`, `PATH` (`shutil.which`), and standard local install directories.
- **No shell injection**: Always executes `subprocess.run([...], shell=False)`.
- **Bounded execution**: Configurable `timeout` and `max_output_bytes`.
- **Self-healing errors (`ErrorEnvelope`)**: Parses structured JSON error envelopes (`error` / `code`, `why` / `message`, `did_you_mean`, `suggestion` / `hint`, `example` / `retry_example`) into `BeastSearchError`, with a safe fallback for non-JSON stderr.
- **Lifecycle hooks**: `before_call`, `after_call`, and `on_error` receiving a `HookEvent` dataclass.
- **Config & local AI helpers**: `config_get`, `config_set`, `config_list`, `config_reset`, `config_sources_list`, `config_sources_init`, `config_sources_validate`, `config_sources_import_opml`, `config_sources_export_opml`, `local_ai_status`, and `local_ai_set_tier("off" | "low" | "medium" | "high")`.

## Commands

Typed methods wrapping `--json` calls with argument arrays:

- **Core search, fetch & docs**: `search`, `fetch`, `extract`, `docs`, `research`, `git`, `pkg`, `papers`
- **Discovery, funding & travel**: `jobs`, `startups` (supports `mode="investors"`), `investors`, `sponsors`, `visas`, `communities`, `music` (supports `kind="sfx"`), `shop`, `deals`, `academia_uni`, `academia_scholarships`, `academia_tests`, `academia_visa`, `academia_exchanges`
- **Lead finder, legal, consumer safety & watch (`v0.4.0`)**: `prospects` (`mode="b2b" | "b2c"`), `legal`, `safety` (recalls, drug labels/pricing, CFPB complaints, food scores), `watch_status`, `watch_price`, `watch_page`
- **Audits, recon, design & local intel**: `audit`, `hunter` (Identity Lookup), `colors`, `local` (strictly read-only local file intel)
- **Config & source overlays**: `config_get`, `config_set`, `config_list`, `config_reset`, `config_sources_list`, `config_sources_init`, `config_sources_validate`, `config_sources_import_opml`, `config_sources_export_opml`
- **Optional local AI**: `local_ai_status`, `local_ai_set_tier`

## Optional Local AI Sidecar Config

Local AI is **off by default**, ships with **zero bundled weights**, and uses **zero C FFI** inside `bs`. You can optionally configure external sidecar model paths via `config_set`:

```python
client.config_set("extract_model_path", "/path/to/local/extract-model")
client.config_set("vision_model_path", "/path/to/local/vision-model")
status = client.local_ai_status()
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
    tier_info = client.local_ai_status()
except BeastSearchError as err:
    print(err.error, err.why, err.suggestion, err.example)
```

## Running Tests

```powershell
python -m unittest discover -s sdk/python/tests -t sdk/python -v
```

## Documentation

- [Beast Search README](../../README.md)
- [SDK Guide](../../docs/sdk.md)
- [FAQ](../../FAQ.md)
- [Benchmarks](../../BENCHMARKS.md)

## License

Licensed under `AGPL-3.0-only` (commercial dual license available; see root [`CLA.md`](../../CLA.md)).
