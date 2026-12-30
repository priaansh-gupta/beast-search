# beast-search Go SDK

Zero-key, zero-dependency Go SDK for Beast Search (`bs`) — web search, research, markets, OSINT, stealth page fetching, and unified MCP (`bs_run`) tooling (`v0.5.0` feature set).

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
- **Core search, fetch & docs**: `Search`, `SearchBatch`, `Fetch`, `Extract`, `Crawl`, `Map`, `Batch`, `Docs`, `Research`, `Dataset`, `Git`, `Pkg`, `Papers`, `Vuln`, `SiteCheck`
- **Discovery, funding & travel**: `Jobs`, `Startups` (supports `Mode: "investors"`), `Investors`, `Sponsors`, `Visas`, `Communities`, `Music` (supports `Kind: "sfx"`), `Shop`, `Deals`, `Markets`, `AcademiaUni`, `AcademiaScholarships`, `AcademiaTests`, `AcademiaVisa`, `AcademiaExchanges`
- **Lead finder, legal, consumer safety & watch**: `Prospects` (`Mode: "b2b" | "b2c"`), `Legal`, `Safety` (recalls, drug labels/pricing, CFPB complaints, food scores), `WatchStatus`, `WatchPrice`, `WatchPage`
- **Audits, recon, design, skills & local intel**: `Audit`, `Hunter` (Identity Lookup), `UI`, `Fonts`, `Colors`, `Design`, `APIs`, `Free`, `SkillSearch`, `MCPSearch`, `Local` (strictly read-only local file intel), `Media`, `News` (supports `Topic`), `Maps`, `Intent`, `Patents`, `Books`, `Reddit`, `X`, `LinkedIn`, `YouTube`, `Insta`, `TikTok`, `Facebook`, `Doomscroll`
- **Config, source overlays, auth, analytics, hooks & runtime assets**: `ConfigGet`, `ConfigSet`, `ConfigList`, `ConfigReset`, `ConfigSourcesList`, `ConfigSourcesInit`, `ConfigSourcesValidate`, `ConfigSourcesImportOPML`, `ConfigSourcesExportOPML`, `AuthStatus`, `AuthSet`, `AuthRemove`, `AuthVerify`, `AnalyticsRecord`, `AnalyticsQuery`, `AnalyticsSummary`, `AnalyticsPrune`, `Hook`, `RuntimeAssetsStatus`

> Note: `fetch_batch` is an MCP-only (`bs_run`) batch action with no dedicated CLI subcommand (`cli_subcommand: null` in `tests/parity_matrix.json`).

## Runtime Assets Status

Query read-only local runtime asset status (`bs status --json`, zero disk writes):

```go
status, err := client.RuntimeAssetsStatus(ctx)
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
