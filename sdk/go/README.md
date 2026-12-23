# beast-search Go SDK

Idiomatic zero-dependency Go module wrapping the Beast Search (`bs`) CLI (`v0.3.0` feature set).

- Module: `github.com/priaansh-gupta/beast-search/sdk/go`
- Go version: `1.22+`
- License: `AGPL-3.0-only` (commercial dual license available; see root [`CLA.md`](../../CLA.md))
- Runtime dependencies: **none** (stdlib only)

## Quick Start

```go
package main

import (
	"context"
	"errors"
	"fmt"
	"time"

	beastsearch "github.com/priaansh-gupta/beast-search/sdk/go"
)

func main() {
	client := beastsearch.New(
		beastsearch.WithTimeout(30*time.Second),
		beastsearch.WithHook(beastsearch.FuncHook{
			Before: func(ctx context.Context, e beastsearch.HookEvent) {
				fmt.Println("->", e.Command, e.Args)
			},
			Error: func(ctx context.Context, e beastsearch.HookEvent) {
				fmt.Println("!!", e.Command, e.Err)
			},
		}),
	)

	res, err := client.Search(context.Background(), "rust async", beastsearch.SearchOptions{Limit: 5})
	if err != nil {
		var bErr *beastsearch.BeastSearchError
		if errors.As(err, &bErr) {
			// Self-healing ErrorEnvelope fields:
			fmt.Println(bErr.Envelope.Error, bErr.Envelope.Suggestion, bErr.Envelope.Example, bErr.Envelope.DidYouMean)
		}
		return
	}
	fmt.Println(string(res))
}
```

## Binary Resolution

Checks, in order:
1. `WithBinary(path)`
2. `BS_BIN` environment variable
3. `exec.LookPath` (`bs.exe` on Windows, `bs` on Linux/macOS)
4. Standard local bin directories (`~/.local/bin`, `~/.cargo/bin`)

## Commands

Typed methods wrapping `--json` calls via `exec.CommandContext` (never shell-interpolated):
- **Core search, fetch & docs**: `Search`, `Fetch`, `Extract`, `Docs`, `Research`, `Git`, `Pkg`, `Papers`
- **Discovery, funding & travel**: `Jobs`, `Startups` (supports `Mode: "investors"`), `Investors`, `Sponsors`, `Visas`, `Communities`, `Music` (supports `Kind: "sfx"`), `Shop`, `Deals`, `AcademiaUni`, `AcademiaScholarships`, `AcademiaTests`, `AcademiaVisa`, `AcademiaExchanges`
- **Lead finder, legal, consumer safety & watch (`v0.3.0`)**: `Prospects` (`Mode: "b2b" | "b2c"`), `Legal`, `Safety` (recalls, drug labels/pricing, CFPB complaints, food scores), `WatchStatus`, `WatchPrice`, `WatchPage`
- **Audits, recon, design & local intel**: `Audit`, `Hunter` (Identity Lookup), `Colors`, `Local` (strictly read-only local file intel)
- **Config & source overlays**: `ConfigGet`, `ConfigSet`, `ConfigList`, `ConfigReset`, `ConfigSourcesList`, `ConfigSourcesInit`, `ConfigSourcesValidate`, `ConfigSourcesImportOPML`, `ConfigSourcesExportOPML`
- **Optional local AI**: `LocalAIStatus`, `LocalAISetTier` (`off | low | medium | high`)

## Optional Local AI Sidecar Config

Local AI is **off by default**, ships with **zero bundled weights**, and uses **zero C FFI** inside `bs`. Optionally configure external sidecar model paths via `ConfigSet`:

```go
_, _ = client.ConfigSet(ctx, "extract_model_path", "/path/to/local/extract-model")
_, _ = client.ConfigSet(ctx, "vision_model_path", "/path/to/local/vision-model")
status, _ := client.LocalAIStatus(ctx)
```

## Tests

```sh
go test ./...
```

## Documentation

- [Beast Search README](../../README.md)
- [SDK Guide](../../docs/sdk.md)
- [FAQ](../../FAQ.md)
- [Benchmarks](../../BENCHMARKS.md)
