# @beast-search/sdk (TypeScript / ESM)

Zero-runtime-dependency ESM TypeScript SDK wrapping the Beast Search (`bs`) CLI.

- Version: `0.3.0` (`v0.3.0` CLI feature set)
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
  const tier = await client.localAiStatus();
  console.log({ results, investors, sfx, tier });
} catch (err) {
  if (err instanceof BeastSearchError) {
    // Self-healing ErrorEnvelope fields:
    console.error(err.code, err.why, err.suggestion, err.example);
  }
}
```

## Binary Resolution

`resolveBinary()` checks, in order:
1. Explicit `binary` option
2. `BS_BIN` environment variable
3. `PATH` (`bs.exe` on Windows, `bs` on Linux/macOS)
4. Standard local bin dirs (`~/.local/bin`, `~/.cargo/bin`, `<cwd>/target/release`)

## Commands

Wraps `--json` calls with argument arrays (never shell-interpolated):
- **Core search, fetch & docs**: `search`, `fetch`, `extract`, `docs`, `research`, `git`, `pkg`, `papers`
- **Discovery, funding & travel**: `jobs`, `startups` (supports `mode: "investors"`), `investors`, `sponsors`, `visas`, `communities`, `music` (supports `kind: "sfx"`), `shop`, `deals`, `academiaUni`, `academiaScholarships`, `academiaTests`, `academiaVisa`, `academiaExchanges`
- **Lead finder, legal, consumer safety & watch (`v0.3.0`)**: `prospects` (`mode: "b2b" | "b2c"`), `legal`, `safety` (recalls, drug labels/pricing, CFPB complaints, food scores), `watchStatus`, `watchPrice`, `watchPage`
- **Audits, recon, design & local intel**: `audit`, `hunter` (Identity Lookup), `colors`, `local` (strictly read-only local file intel)
- **Config & source overlays**: `configGet`, `configSet`, `configList`, `configReset`, `configSourcesList`, `configSourcesInit`, `configSourcesValidate`, `configSourcesImportOpml`, `configSourcesExportOpml`
- **Optional local AI**: `localAiStatus`, `localAiSetTier("off" | "low" | "medium" | "high")`

## Optional Local AI Sidecar Config

Local AI is **off by default**, ships with **zero bundled weights**, and uses **zero C FFI** inside `bs`. Optionally point `bs` at external sidecar model paths via `configSet`:

```ts
await client.configSet("extract_model_path", "/path/to/local/extract-model");
await client.configSet("vision_model_path", "/path/to/local/vision-model");
const status = await client.localAiStatus();
```

## Tests

```sh
node --test tests/client.test.mjs
```

## Documentation

- [Beast Search README](../../README.md)
- [SDK Guide](../../docs/sdk.md)
- [FAQ](../../FAQ.md)
- [Benchmarks](../../BENCHMARKS.md)
