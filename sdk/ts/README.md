# @priaansh-gupta/beast-search-sdk (TypeScript / ESM)

Zero-runtime-dependency ESM TypeScript SDK wrapping the Beast Search (`bs`) CLI.

- Version: `0.5.0` (`v0.5.0` CLI feature set)
- License: `AGPL-3.0-only` (commercial dual license available; see root [`CLA.md`](../../CLA.md))
- Runtime dependencies: **none** (Node `>=22`, Bun, Deno compatible)

## Quick Start

```ts
import { BeastClient, BeastSearchError } from "./src/index.ts";

const client = new BeastClient({
  timeoutMs: 30_000,
  hooks: [
    {
      beforeCall: (e) => console.log(`-> ${e.command}`, e.args),
      afterCall: (e) => console.log(`<- ${e.command} (${e.durationMs}ms)`),
      onError: (e) => console.error(`!! ${e.command}`, e.error?.message),
    },
  ],
});

try {
  const results = await client.search("rust async", { limit: 5 });
  const investors = await client.investors("developer tools", { limit: 5 });
  const sfx = await client.music("rain", { kind: "sfx", limit: 5 });
  const status = await client.runtimeAssetsStatus();
  console.log({ results, investors, sfx, status });
} catch (err) {
  if (err instanceof BeastSearchError) {
    // Self-healing v0.5.0 ErrorEnvelope fields:
    console.error(err.code, err.messageText, err.hint, err.expectedSchema, err.retryExample);
  }
}
```

## Binary Resolution

`resolveBinary()` checks, in order:
1. Explicit `binary` option
2. `BS_BIN` environment variable
3. `BS_BINARY_PATH` environment variable (when it exists)
4. `PATH` native executable entries (`.exe` on Windows, never `.cmd`/`.bat` directly)
5. `~/.cache/beast-search/v<version>/bs.exe` sorted newest-first
6. Standard local bin dirs (`~/.local/bin`, `~/.cargo/bin`, `<cwd>/target/release`)
7. On Windows, npm `bin/bs.js` discovered next to a `bs.cmd`/`bs.bat` shim on `PATH`

## Timeouts & Error Recovery

- **Subprocess grace window**: `CLI_TIMEOUT_GRACE_MS` (`+5_000 ms`) is added to the runner timeout so `bs` can exit cleanly with structured JSON before the parent kills the process.
- **ErrorEnvelope**: Parses nested `v0.5.0` envelopes (including `expected_schema`, `field`, `hint`, `retryable`, `did_you_mean`, `retry_example`) and flat legacy envelopes, with trailing-JSON-line recovery when logs are mixed with JSON.

## Commands

Wraps `--json` calls with argument arrays (never shell-interpolated):
- **Core search, fetch & docs**: `search`, `searchBatch`, `fetch`, `extract` (supports `--json-body` without `--json`), `crawl`, `map`, `batch`, `docs`, `research`, `git`, `pkg`, `papers`, `dataset`
- **Discovery, funding, markets & travel**: `jobs`, `startups` (supports `mode: "investors"`), `investors`, `sponsors`, `visas`, `communities`, `music` (supports `kind: "sfx"`), `shop`, `deals`, `markets`, `academiaUni`, `academiaScholarships`, `academiaTests`, `academiaVisa`, `academiaExchanges`
- **Lead finder, legal, consumer safety & watch**: `prospects` (`mode: "b2b" | "b2c"`), `legal`, `safety`, `watchStatus`, `watchPrice`, `watchPage`
- **Audits, recon, design, skills & local intel**: `audit`, `vuln`, `siteCheck`, `hunter`, `ui`, `fonts`, `apis`, `free`, `colors`, `design`, `skillSearch`, `mcpSearch`, `local`
- **Social & trends**: `media`, `news`, `maps`, `intent`, `patents`, `books`, `reddit`, `x`, `youtube`, `insta`, `facebook`, `linkedin`, `tiktok`, `doomscroll`
- **Auth, analytics & IDE hooks**: `authStatus`, `authSet`, `authRemove`, `authVerify`, `analyticsRecord`, `analyticsQuery`, `analyticsSummary`, `analyticsPrune`, `hook`
- **Config & source overlays**: `configGet`, `configSet`, `configList`, `configReset`, `configSourcesList`, `configSourcesInit`, `configSourcesValidate`, `configSourcesImportOpml`, `configSourcesExportOpml`
- **Read-only runtime status**: `runtimeAssetsStatus` (`bs status --json`, matching the 7-field `schema/runtime_assets_status_v050.json` schema)

> **CLI parity note**: `fetch_batch` is an MCP `bs_run` action with `cli_subcommand: null` in `tests/parity_matrix.json` and is intentionally not exposed as a standalone CLI wrapper. Use `batch` or parallel `fetch` calls instead.

## Tests

```sh
node --test tests/client.test.mjs
```

## Documentation

- [Beast Search README](../../README.md)
- [SDK Guide](../../docs/sdk.md)
- [FAQ](../../FAQ.md)
- [Benchmarks](../../BENCHMARKS.md)
