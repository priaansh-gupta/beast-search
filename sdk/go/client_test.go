package beastsearch

import (
	"context"
	"encoding/json"
	"errors"
	"reflect"
	"strings"
	"testing"
	"time"
)

func TestResolveBinary(t *testing.T) {
	if got := BinaryNameForOS("windows"); got != "bs.exe" {
		t.Fatalf("expected bs.exe, got %q", got)
	}
	if got := BinaryNameForOS("linux"); got != "bs" {
		t.Fatalf("expected bs, got %q", got)
	}
	if got := ResolveBinary("/custom/bs", "/env/bs", "linux", nil, nil); got != "/custom/bs" {
		t.Fatalf("expected explicit override, got %q", got)
	}
	if got := ResolveBinary("", "C:\\bin\\bs.exe", "windows", nil, nil); got != "C:\\bin\\bs.exe" {
		t.Fatalf("expected BS_BIN, got %q", got)
	}
	got := ResolveBinary("", "", "linux", func(name string) (string, error) {
		return "/usr/local/bin/" + name, nil
	}, nil)
	if got != "/usr/local/bin/bs" {
		t.Fatalf("expected LookPath result, got %q", got)
	}
}

func TestParseErrorEnvelope(t *testing.T) {
	raw := `{"error":"unknown config key","why":"no such key 'foo'","suggestion":"Use mode.","example":"bs config set mode lean"}`
	env := ParseErrorEnvelope(raw, "", 1)
	if env.Error != "unknown config key" || env.Code != "unknown config key" || env.Why != "no such key 'foo'" || env.Suggestion != "Use mode." || env.Example != "bs config set mode lean" {
		t.Fatalf("unexpected envelope: %+v", env)
	}
	fallback := ParseErrorEnvelope("plain stderr failure", "", 2)
	if fallback.Error != "command failed" || fallback.Why != "plain stderr failure" {
		t.Fatalf("unexpected fallback: %+v", fallback)
	}
}

func TestWindowsShimAvoidanceAndMetachars(t *testing.T) {
	jsPath := `C:\npm\node_modules\@priaansh-gupta\beast-search\bin\bs.js`
	bin, prefix, err := resolveInvocation(
		"",
		"",
		"",
		"windows",
		`C:\npm;C:\node`,
		func(name string) (string, error) {
			if name == "bs.exe" {
				return `C:\npm\bs.CMD`, nil
			}
			if name == "node.exe" {
				return `C:\node\node.exe`, nil
			}
			return "", errors.New("not found")
		},
		func(path string) bool {
			return path == `C:\npm\bs.CMD` || path == jsPath || path == `C:\node\node.exe`
		},
		func(dir string) []string { return nil },
	)
	if err != nil {
		t.Fatalf("unexpected error: %v", err)
	}
	if bin != `C:\node\node.exe` || !reflect.DeepEqual(prefix, []string{jsPath}) {
		t.Fatalf("expected node + bs.js, got bin=%q prefix=%v", bin, prefix)
	}

	// Explicit .cmd without sibling bs.js must return an error instead of spawning cmd.exe.
	_, _, err = resolveInvocation(
		`C:\tools\bs.cmd`,
		"",
		"",
		"windows",
		"",
		nil,
		func(path string) bool { return path == `C:\tools\bs.cmd` },
		func(dir string) []string { return nil },
	)
	if err == nil {
		t.Fatalf("expected error for unwrappable Windows .cmd shim")
	}

	// BS_BINARY_PATH takes precedence when valid.
	bin, prefix, err = resolveInvocation(
		"",
		"",
		`C:\custom\bs.exe`,
		"windows",
		`C:\npm`,
		nil,
		func(path string) bool { return path == `C:\custom\bs.exe` },
		func(dir string) []string { return nil },
	)
	if err != nil || bin != `C:\custom\bs.exe` || len(prefix) != 0 {
		t.Fatalf("expected BS_BINARY_PATH native exe, got bin=%q prefix=%v err=%v", bin, prefix, err)
	}

	// Metacharacters and explicit limit 0.
	var calls [][]string
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
			calls = append(calls, args)
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	nasty := "a & b | c ^ d %PATH%"
	_, _ = client.Search(context.Background(), nasty, SearchOptions{Limit: 0, HasLimit: true})
	_, _ = client.Search(context.Background(), "default", SearchOptions{})
	want := [][]string{
		{"search", nasty, "--limit", "0", "--json"},
		{"search", "default", "--json"},
	}
	if !reflect.DeepEqual(calls, want) {
		t.Fatalf("args mismatch:\ngot:  %#v\nwant: %#v", calls, want)
	}
}

func TestClientTypedArgBuilding(t *testing.T) {
	var calls [][]string
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
			calls = append(calls, args)
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()

	advisories := true
	_, _ = client.Search(ctx, "rust async", SearchOptions{Limit: 5})
	_, _ = client.Fetch(ctx, "https://example.com", FetchOptions{Format: "md", Raw: true, Outline: true, NoLinks: true})
	_, _ = client.Docs(ctx, "tokio", DocsOptions{Query: "select", Version: "1.40", Ecosystem: "docsrs", Limit: 4})
	_, _ = client.Research(ctx, "zero trust", ResearchOptions{Depth: 2, PerDomain: 3, NoAcademic: true})
	_, _ = client.Jobs(ctx, JobsOptions{Query: "rust", Company: "acme", Remote: true, Limit: 10})
	_, _ = client.Papers(ctx, "rag", PapersOptions{Sources: []string{"arxiv", "openalex"}, Limit: 3})
	_, _ = client.Audit(ctx, "https://example.com", AuditOptions{Keywords: true, CRO: true, MaxGraphPages: 2})
	_, _ = client.Hunter(ctx, "octocat", HunterOptions{Handle: true, Limit: 20})
	_, _ = client.Local(ctx, "todo", LocalOptions{Sessions: true, AllowLocalRoots: []string{"/repo"}, Mode: "hybrid"})
	_, _ = client.Colors(ctx, "contrast", ColorsOptions{A: "#000000", B: "#ffffff"})
	_, _ = client.Pkg(ctx, "serde", PkgOptions{Ecosystem: "crates", Advisories: &advisories})
	_, _ = client.Git(ctx, "owner/repo", GitOptions{Diagram: true, Limit: 5})
	_, _ = client.Git(ctx, "owner/repo", GitOptions{Reverse: true, HistoryFile: "src/main.rs", Limit: 5})

	expected := [][]string{
		{"search", "rust async", "--limit", "5", "--json"},
		{"fetch", "https://example.com", "--format", "md", "--raw", "--outline", "--no-links", "--json"},
		{"docs", "tokio", "--query", "select", "--version", "1.40", "--ecosystem", "docsrs", "--limit", "4", "--json"},
		{"research", "zero trust", "--depth", "2", "--per-domain", "3", "--no-academic", "--json"},
		{"jobs", "rust", "--company", "acme", "--remote", "--limit", "10", "--json"},
		{"papers", "rag", "--source", "arxiv,openalex", "--limit", "3", "--json"},
		{"audit", "https://example.com", "--keywords", "--cro", "--max-graph-pages", "2", "--json"},
		{"hunter", "octocat", "--handle", "--limit", "20", "--json"},
		{"local", "todo", "--sessions", "--allow-local-root", "/repo", "--mode", "hybrid", "--json"},
		{"colors", "contrast", "#000000", "#ffffff", "--json"},
		{"pkg", "serde", "--ecosystem", "crates", "--advisories", "true", "--json"},
		{"git", "owner/repo", "--diagram", "--limit", "5", "--json"},
		{"git", "owner/repo", "--reverse", "--history", "src/main.rs", "--limit", "5", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}
}

func TestWave5ConfigAndRuntimeAssetsStatus(t *testing.T) {
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
			switch args[0] {
			case "status":
				return RunResult{
					Stdout:   `{"ready":true,"version":"2026.12","bytes":1024,"cache_dir":"/cache/bs","compact_extract_ready":true,"static_embed_ready":true,"last_error":null}`,
					ExitCode: 0,
				}, nil
			default:
				switch args[1] {
				case "get":
					return RunResult{Stdout: "lean\n", ExitCode: 0}, nil
				case "set":
					return RunResult{Stdout: "updated\n", ExitCode: 0}, nil
				case "list":
					return RunResult{Stdout: "mode = lean\n", ExitCode: 0}, nil
				default:
					return RunResult{Stdout: "reset /tmp/config.toml\n", ExitCode: 0}, nil
				}
			}
		}),
	)
	ctx := context.Background()

	val, err := client.ConfigGet(ctx, "mode")
	if err != nil || val != "lean" {
		t.Fatalf("ConfigGet failed: val=%q err=%v", val, err)
	}
	out, err := client.ConfigSet(ctx, "mode", "full")
	if err != nil || out != "updated" {
		t.Fatalf("ConfigSet failed: out=%q err=%v", out, err)
	}
	entries, err := client.ConfigList(ctx)
	if err != nil || entries["mode"] != "lean" {
		t.Fatalf("ConfigList failed: entries=%v err=%v", entries, err)
	}
	reset, err := client.ConfigReset(ctx)
	if err != nil || !reset.Reset {
		t.Fatalf("ConfigReset failed: reset=%+v err=%v", reset, err)
	}
	status, err := client.RuntimeAssetsStatus(ctx)
	if err != nil {
		t.Fatalf("RuntimeAssetsStatus failed: %v", err)
	}
	if !status.Ready || status.Version != "2026.12" || status.Bytes != 1024 || status.CacheDir != "/cache/bs" || !status.CompactExtractReady || !status.StaticEmbedReady || status.LastError != nil {
		t.Fatalf("unexpected RuntimeAssetsStatus: %+v", status)
	}
}

func TestHooksAndErrorDecoding(t *testing.T) {
	var events []string
	var sawDeadline bool
	client := New(
		WithBinary("/mock/bs"),
		WithTimeout(5*time.Second),
		WithHook(FuncHook{
			Before: func(ctx context.Context, e HookEvent) {
				events = append(events, "before:"+e.Command)
			},
			After: func(ctx context.Context, e HookEvent) {
				events = append(events, "after:"+e.Command)
			},
			Error: func(ctx context.Context, e HookEvent) {
				var bErr *BeastSearchError
				if errors.As(e.Err, &bErr) {
					events = append(events, "error:"+e.Command+":"+bErr.Envelope.Error)
				}
			},
		}),
		WithRunner(func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
			_, sawDeadline = ctx.Deadline()
			if args[1] == "ok" {
				return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
			}
			return RunResult{
				Stderr:   `{"error":"request timed out","why":"slow host","suggestion":"Increase --timeout.","example":"bs fetch https://example.com --timeout 60000"}`,
				ExitCode: 1,
			}, nil
		}),
	)

	if _, err := client.Search(context.Background(), "ok", SearchOptions{}); err != nil {
		t.Fatalf("unexpected error: %v", err)
	}
	if !sawDeadline {
		t.Fatalf("expected context deadline to be applied")
	}
	_, err := client.Search(context.Background(), "slow", SearchOptions{})
	var bErr *BeastSearchError
	if !errors.As(err, &bErr) {
		t.Fatalf("expected BeastSearchError, got %T (%v)", err, err)
	}
	if bErr.Envelope.Error != "request timed out" || bErr.ExitCode != 1 {
		t.Fatalf("unexpected error payload: %+v", bErr)
	}
	wantEvents := []string{"before:search", "after:search", "before:search", "error:search:request timed out"}
	if !reflect.DeepEqual(events, wantEvents) {
		t.Fatalf("hook order mismatch: got %v want %v", events, wantEvents)
	}
}

func TestWaveDAndEParity(t *testing.T) {
	var calls [][]string
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, binary string, args []string, workDir string, env []string) (RunResult, error) {
			calls = append(calls, args)
			if args[0] == "config" {
				return RunResult{Stdout: "ok\n", ExitCode: 0}, nil
			}
			return RunResult{Stdout: `{"items":[],"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()

	_, _ = client.AcademiaUni(ctx, "MIT,ETH", AcademiaUniOptions{Country: "US", Compare: true, Limit: 5})
	_, _ = client.AcademiaScholarships(ctx, AcademiaScholarshipsOptions{Query: "CS", Country: "DE", Level: "masters", ICS: "s.ics", Limit: 8})
	_, _ = client.AcademiaTests(ctx, AcademiaTestsOptions{Query: "GRE", Country: "US", LiveDates: true, Limit: 3})
	_, _ = client.AcademiaVisa(ctx, AcademiaVisaOptions{Country: "GB"})
	_, _ = client.AcademiaExchanges(ctx, AcademiaExchangesOptions{Query: "erasmus", Region: "EU", Level: "ug", Registries: true})
	_, _ = client.Startups(ctx, "ai", StartupsOptions{
		Mode:        "sponsors",
		Batch:       "W24",
		Country:     "US",
		ProgramType: "grant",
		OpenOnly:    true,
		EquityFree:  true,
		ICS:         "g.ics",
		Limit:       6,
	})
	if out, err := client.ConfigSourcesList(ctx); err != nil || out != "ok" {
		t.Fatalf("ConfigSourcesList failed: out=%q err=%v", out, err)
	}
	_, _ = client.ConfigSourcesInit(ctx, "news")
	_, _ = client.ConfigSourcesValidate(ctx, "jobs")
	_, _ = client.ConfigSourcesImportOPML(ctx, "in.opml")
	_, _ = client.ConfigSourcesExportOPML(ctx, "out.opml")
	_, _ = client.Communities(ctx, "rust", CommunitiesOptions{Platforms: []string{"discord", "reddit"}, Persona: "developer", Limit: 15})
	_, _ = client.Music(ctx, "ambient", MusicOptions{Kind: "lyrics", Source: "lrclib", Artist: "eno", Limit: 4})
	_, _ = client.Sponsors(ctx, "tokio", SponsorsOptions{Handle: "tokio-rs", URL: "https://tokio.rs", Limit: 12})

	expected := [][]string{
		{"academia", "uni", "MIT,ETH", "--country", "US", "--compare", "--limit", "5", "--json"},
		{"academia", "scholarships", "CS", "--country", "DE", "--level", "masters", "--ics", "s.ics", "--limit", "8", "--json"},
		{"academia", "tests", "GRE", "--country", "US", "--live-dates", "--limit", "3", "--json"},
		{"academia", "visa", "--country", "GB", "--json"},
		{"academia", "exchanges", "erasmus", "--region", "EU", "--level", "ug", "--registries", "--json"},
		{"startups", "ai", "--mode", "sponsors", "--batch", "W24", "--country", "US", "--type", "grant", "--open-only", "--equity-free", "--ics", "g.ics", "--limit", "6", "--json"},
		{"config", "sources", "list"},
		{"config", "sources", "init", "news"},
		{"config", "sources", "validate", "jobs"},
		{"config", "sources", "import-opml", "in.opml"},
		{"config", "sources", "export-opml", "out.opml"},
		{"communities", "rust", "--platform", "discord,reddit", "--persona", "developer", "--limit", "15", "--json"},
		{"music", "ambient", "--kind", "lyrics", "--source", "lrclib", "--artist", "eno", "--limit", "4", "--json"},
		{"sponsors", "tokio", "--handle", "tokio-rs", "--url", "https://tokio.rs", "--limit", "12", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}

	nested := `{"error":{"code":"INVALID_FLAG","message":"unknown flag: --limt","retryable":false,"did_you_mean":["--limit"],"retry_example":"bs communities rust --limit 5","hint":"Did you mean '--limit'?"}}`
	env := ParseErrorEnvelope(nested, "", 2)
	if env.Code != "INVALID_FLAG" || env.Message != "unknown flag: --limt" || env.Retryable == nil || *env.Retryable {
		t.Fatalf("unexpected nested envelope: %+v", env)
	}
	if !reflect.DeepEqual(env.DidYouMean, []string{"--limit"}) || env.RetryExample != "bs communities rust --limit 5" || env.Hint != "Did you mean '--limit'?" {
		t.Fatalf("unexpected nested suggestions: %+v", env)
	}
}

func TestWaveFParity(t *testing.T) {
	var calls [][]string
	client := New(
		WithBinary("bs"),
		WithRunner(func(_ context.Context, _ string, args []string, _ string, _ []string) (RunResult, error) {
			calls = append(calls, append([]string(nil), args...))
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()
	_, _ = client.Investors(ctx, "climate", InvestorsOptions{Stage: "seed", Sector: "energy", Geo: "US", Limit: 10})
	_, _ = client.Visas(ctx, "GB", VisasOptions{Type: "startup", Live: true})
	_, _ = client.Shop(ctx, "3017620422003", ShopOptions{Kind: "barcode", Country: "FR", Currency: "EUR", Limit: 5})
	_, _ = client.Deals(ctx, "laptop", DealsOptions{Category: "tech", Region: "US", Limit: 8})
	_, _ = client.Deals(ctx, "", DealsOptions{Category: "games", Limit: 5})
	_, _ = client.Music(ctx, "thunder", MusicOptions{Kind: "sfx", Source: "openverse", LicenseType: "commercial", AudioSource: "freesound", Limit: 5})
	_, _ = client.Local(ctx, "", LocalOptions{Props: "a.bin", AllDrives: true, ListArchive: "a.zip", Duplicates: true, Scan: "a.bin", CheckScanners: true, GitStatus: "."})

	expected := [][]string{
		{"investors", "climate", "--stage", "seed", "--sector", "energy", "--geo", "US", "--limit", "10", "--json"},
		{"visas", "--country", "GB", "--type", "startup", "--live", "--json"},
		{"shop", "3017620422003", "--kind", "barcode", "--country", "FR", "--currency", "EUR", "--limit", "5", "--json"},
		{"deals", "laptop", "--category", "tech", "--region", "US", "--limit", "8", "--json"},
		{"deals", "--category", "games", "--limit", "5", "--json"},
		{"music", "thunder", "--kind", "sfx", "--source", "openverse", "--license-type", "commercial", "--audio-source", "freesound", "--limit", "5", "--json"},
		{"local", "--props", "a.bin", "--all-drives", "--list-archive", "a.zip", "--duplicates", "--scan", "a.bin", "--check-scanners", "--git-status", ".", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("Wave F args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}
}

func TestV030Parity(t *testing.T) {
	var calls [][]string
	client := New(
		WithBinary("bs"),
		WithRunner(func(_ context.Context, _ string, args []string, _ string, _ []string) (RunResult, error) {
			calls = append(calls, append([]string(nil), args...))
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()

	_, _ = client.Prospects(ctx, "devtools", ProspectsOptions{
		Mode:     "b2b",
		Sources:  []string{"hn", "github"},
		ATSSlugs: []string{"stripe"},
		AppID:    "12345",
		Country:  "us",
		Limit:    15,
	})
	_, _ = client.Legal(ctx, "privacy", LegalOptions{Country: "eu", Kind: "regulation", Limit: 10})
	_, _ = client.Legal(ctx, "", LegalOptions{Country: "us", ListSources: true})
	_, _ = client.Safety(ctx, "honda civic", SafetyOptions{Category: "vehicle-recall", Year: 2022, Limit: 8})
	_, _ = client.WatchStatus(ctx, WatchStatusOptions{StateFile: "watch.json"})
	_, _ = client.WatchPrice(ctx, "sku-1", WatchPriceOptions{
		PriceCents: 1999,
		Currency:   "USD",
		Stock:      "in_stock",
		URL:        "https://example.com/p",
		StateFile:  "watch.json",
	})
	_, _ = client.WatchPage(ctx, "changelog", WatchPageOptions{
		URL:       "https://example.com/changelog",
		StateFile: "watch.json",
	})

	expected := [][]string{
		{"prospects", "devtools", "--mode", "b2b", "--source", "hn,github", "--ats", "stripe", "--app-id", "12345", "--country", "us", "--limit", "15", "--json"},
		{"legal", "privacy", "--country", "eu", "--kind", "regulation", "--limit", "10", "--json"},
		{"legal", "--country", "us", "--list-sources", "--json"},
		{"safety", "honda civic", "--category", "vehicle-recall", "--year", "2022", "--limit", "8", "--json"},
		{"watch", "status", "--state-file", "watch.json", "--json"},
		{"watch", "price", "sku-1", "--price-cents", "1999", "--currency", "USD", "--stock", "in_stock", "--url", "https://example.com/p", "--state-file", "watch.json", "--json"},
		{"watch", "page", "changelog", "--url", "https://example.com/changelog", "--state-file", "watch.json", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("prospects/legal/safety/watch args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}
}

func TestB16AndB44Parity(t *testing.T) {
	var calls [][]string
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(_ context.Context, _ string, args []string, _ string, _ []string) (RunResult, error) {
			calls = append(calls, append([]string(nil), args...))
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()

	// B16: Extract uses --json-body instead of --json.
	_, _ = client.Extract(ctx, "POST", "https://example.com/api", "out.json", ExtractOptions{
		JSONBody: `{"k":"v"}`,
	})

	// B44 Tier 1: flag parity.
	_, _ = client.Search(ctx, "q", SearchOptions{MaxChars: 500, BudgetTokens: 200, TextOnly: true})
	_, _ = client.Fetch(ctx, "https://example.com", FetchOptions{MaxChars: 1000, BudgetTokens: 300, TextOnly: true})
	_, _ = client.Hunter(ctx, "alice", HunterOptions{Site: "github.com"})
	_, _ = client.Jobs(ctx, JobsOptions{Query: "go", Analyze: true})
	_, _ = client.AcademiaScholarships(ctx, AcademiaScholarshipsOptions{
		Query:         "ai",
		HostCountry:   "DE",
		OriginCountry: "IN",
		Field:         "cs",
	})

	// B44 Tier 2: wrapper parity.
	_, _ = client.Media(ctx, "cat", MediaOptions{Kind: "image", Limit: 5})
	_, _ = client.News(ctx, "rust", NewsOptions{Country: "US", Limit: 6})
	_, _ = client.Maps(ctx, "coffee", MapsOptions{Limit: 4})
	_, _ = client.Intent(ctx, "buy laptop", IntentOptions{Limit: 3})
	_, _ = client.Patents(ctx, "battery", PatentsOptions{Limit: 5})
	_, _ = client.Books(ctx, "sicp", BooksOptions{Limit: 2})
	_, _ = client.Reddit(ctx, "golang", RedditOptions{Limit: 7})
	_, _ = client.X(ctx, "llm", XOptions{Limit: 8})
	_, _ = client.YouTube(ctx, "tutorials", YouTubeOptions{Limit: 9})
	_, _ = client.Insta(ctx, "design", InstaOptions{Limit: 3})
	_, _ = client.Facebook(ctx, "events", FacebookOptions{Limit: 2})
	_, _ = client.Doomscroll(ctx, "tech", DoomscrollOptions{Limit: 10})

	// Windows safe-spawn injection vectors passed verbatim as single argv elements.
	vectors := []string{
		`a & echo pwned`,
		`b | calc.exe`,
		`c ^ %PATH%`,
		`d $(whoami)`,
		"e `id` \"quoted\"",
	}
	for _, v := range vectors {
		_, _ = client.News(ctx, v, NewsOptions{})
	}

	expected := [][]string{
		{"extract", "post", "https://example.com/api", "out.json", "--json-body", `{"k":"v"}`},
		{"search", "q", "--max-chars", "500", "--budget-tokens", "200", "--text-only", "--json"},
		{"fetch", "https://example.com", "--max-chars", "1000", "--budget-tokens", "300", "--text-only", "--json"},
		{"hunter", "alice", "--site", "github.com", "--json"},
		{"jobs", "go", "--analyze", "--json"},
		{"academia", "scholarships", "ai", "--host-country", "DE", "--origin-country", "IN", "--field", "cs", "--json"},
		{"media", "cat", "--kind", "image", "--limit", "5", "--json"},
		{"news", "rust", "--country", "US", "--limit", "6", "--json"},
		{"maps", "coffee", "--limit", "4", "--json"},
		{"intent", "buy laptop", "--limit", "3", "--json"},
		{"patents", "battery", "--limit", "5", "--json"},
		{"books", "sicp", "--limit", "2", "--json"},
		{"reddit", "golang", "--limit", "7", "--json"},
		{"x", "llm", "--limit", "8", "--json"},
		{"youtube", "tutorials", "--limit", "9", "--json"},
		{"insta", "design", "--limit", "3", "--json"},
		{"facebook", "events", "--limit", "2", "--json"},
		{"doomscroll", "tech", "--limit", "10", "--json"},
		{"news", `a & echo pwned`, "--json"},
		{"news", `b | calc.exe`, "--json"},
		{"news", `c ^ %PATH%`, "--json"},
		{"news", `d $(whoami)`, "--json"},
		{"news", "e `id` \"quoted\"", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("B16/B44 args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}
}

func TestV050ContractsAndParity(t *testing.T) {
	// S1: Unsafe Windows batch shim error references v0.5.2 (not stale v0.5.0/v0.4.10/v0.4.9).
	_, _, shimErr := resolveInvocation(
		`C:\tools\bs.cmd`, "", "", "windows", "", nil,
		func(path string) bool { return path == `C:\tools\bs.cmd` },
		func(dir string) []string { return nil },
	)
	var bsShimErr *BeastSearchError
	if !errors.As(shimErr, &bsShimErr) || !strings.Contains(bsShimErr.Envelope.Example, "v0.5.2") || strings.Contains(bsShimErr.Envelope.Example, "v0.5.0") || strings.Contains(bsShimErr.Envelope.Example, "v0.4.10") || strings.Contains(bsShimErr.Envelope.Example, "v0.4.9") {
		t.Fatalf("expected v0.5.2 example in shim error, got: %+v", bsShimErr)
	}

	// S4: Nested envelope with expected_schema, field, hint propagation, and retryability.
	nested := "WARN connecting to upstream\n" +
		`{"error":{"code":"INVALID_VALUE","message":"bad topic","retryable":false,"did_you_mean":["technology"],"retry_example":"bs news --topic technology","hint":"Use a valid topic.","expected_schema":{"type":"object","required":["topic"]},"field":"topic"}}`
	env := ParseErrorEnvelope(nested, "", 2)
	if env.Code != "INVALID_VALUE" || env.Field != "topic" || env.Suggestion != "Use a valid topic." || env.Hint != "Use a valid topic." {
		t.Fatalf("unexpected S4 nested envelope: %+v", env)
	}
	if !json.Valid(env.ExpectedSchema) || !strings.Contains(string(env.ExpectedSchema), `"topic"`) {
		t.Fatalf("expected expected_schema preserved, got: %s", string(env.ExpectedSchema))
	}
	if env.IsRetryable() {
		t.Fatalf("expected non-retryable for retryable:false")
	}
	if !strings.Contains((&BeastSearchError{Envelope: env}).Error(), "field: topic") {
		t.Fatalf("expected Error() to include field")
	}

	// S4: Legacy flat fallback with hint propagation and transient code retryability.
	legacy := `{"error":"RATE_LIMITED","why":"429 from upstream","hint":"Back off and retry."}`
	legacyEnv := ParseErrorEnvelope(legacy, "", 1)
	if legacyEnv.Code != "RATE_LIMITED" || legacyEnv.Message != "429 from upstream" || legacyEnv.Suggestion != "Back off and retry." {
		t.Fatalf("unexpected legacy flat envelope: %+v", legacyEnv)
	}
	if !legacyEnv.IsRetryable() {
		t.Fatalf("expected RATE_LIMITED to be retryable")
	}
	if (ErrorEnvelope{Error: "INVALID_QUERY"}).IsRetryable() {
		t.Fatalf("expected INVALID_QUERY to be non-retryable")
	}
	if !(ErrorEnvelope{Code: "UPSTREAM_TIMEOUT"}).IsRetryable() {
		t.Fatalf("expected UPSTREAM_TIMEOUT to be retryable")
	}
	if !(ErrorEnvelope{Code: "SNAPSHOT_STALE"}).IsRetryable() {
		t.Fatalf("expected SNAPSHOT_STALE to be retryable")
	}

	// Trailing-JSON recovery in RunJSON (single-line and multi-line after log lines).
	stdoutIdx := 0
	stdouts := []string{
		"[resolved] engine=ddg\n{\"ok\":true,\"recovered\":1}\n",
		"INFO starting\n{\n  \"ok\": true,\n  \"multiline\": true\n}\n",
	}
	recClient := New(
		WithBinary("/mock/bs"),
		WithRunner(func(_ context.Context, _ string, _ []string, _ string, _ []string) (RunResult, error) {
			out := stdouts[stdoutIdx]
			stdoutIdx++
			return RunResult{Stdout: out, ExitCode: 0}, nil
		}),
	)
	if raw, err := recClient.Search(context.Background(), "a", SearchOptions{}); err != nil || !strings.Contains(string(raw), `"recovered":1`) {
		t.Fatalf("single-line trailing JSON recovery failed: raw=%s err=%v", string(raw), err)
	}
	if raw, err := recClient.Search(context.Background(), "b", SearchOptions{}); err != nil || !strings.Contains(string(raw), `"multiline": true`) {
		t.Fatalf("multi-line trailing JSON recovery failed: raw=%s err=%v", string(raw), err)
	}

	// S2, S3, S5, and all new v0.5.0 command wrappers.
	var calls [][]string
	client := New(
		WithBinary("/mock/bs"),
		WithRunner(func(_ context.Context, _ string, args []string, _ string, _ []string) (RunResult, error) {
			calls = append(calls, append([]string(nil), args...))
			return RunResult{Stdout: `{"ok":true}`, ExitCode: 0}, nil
		}),
	)
	ctx := context.Background()

	// S2: Empty/whitespace doomscroll query rejected client-side; padded query trimmed.
	if _, err := client.Doomscroll(ctx, "   \t  ", DoomscrollOptions{}); err == nil {
		t.Fatalf("expected error for whitespace doomscroll query")
	} else {
		var bErr *BeastSearchError
		if !errors.As(err, &bErr) || bErr.Envelope.Code != "INVALID_QUERY" || bErr.IsRetryable() {
			t.Fatalf("unexpected doomscroll error: %+v", err)
		}
	}
	_, _ = client.Doomscroll(ctx, "  tech  ", DoomscrollOptions{Limit: 5})

	// S3: Extract lowercases and trims method.
	_, _ = client.Extract(ctx, "  GET ", "https://example.com", "-", ExtractOptions{})

	// S5: News supports --topic and omits empty query.
	_, _ = client.News(ctx, "", NewsOptions{Topic: "technology", Country: "US", Limit: 5})
	_, _ = client.News(ctx, "ai", NewsOptions{Topic: "science"})

	// New wrappers.
	_, _ = client.SearchBatch(ctx, []string{"rust", "go"}, SearchBatchOptions{Limit: 4})
	_, _ = client.Crawl(ctx, "https://example.com", CrawlOptions{Depth: 2, MaxPages: 50, Concurrency: 4, Robots: true, AllowedDomains: []string{"example.com"}})
	_, _ = client.Map(ctx, "https://example.com", MapOptions{MaxURLs: 100, NoLinks: true})
	_, _ = client.Batch(ctx, "@steps.json", BatchOptions{Compact: true, NoFallbacks: true})
	_, _ = client.Dataset(ctx, "climate", DatasetOptions{Sources: []string{"zenodo", "openml"}, Limit: 3, Preview: true})
	_, _ = client.Vuln(ctx, "openssl", VulnOptions{Format: "sarif", Limit: 5})
	_, _ = client.SiteCheck(ctx, "https://example.com", SiteCheckOptions{Checks: []string{"headers", "tls"}})
	_, _ = client.UI(ctx, "button", UIOptions{Framework: "react", Theme: "neutral", CRO: true, Limit: 5})
	_, _ = client.Fonts(ctx, "inter", FontsOptions{Category: "sans-serif", Scale: true, Limit: 5})
	_, _ = client.APIs(ctx, "weather", APIsOptions{NoAuth: true, HTTPS: true, Check: true, Limit: 5})
	_, _ = client.Free(ctx, "hosting", FreeOptions{Category: "dev", Stack: true, Limit: 5})
	_, _ = client.SkillSearch(ctx, "owner/repo", SkillSearchOptions{Kind: "skill", Limit: 5})
	_, _ = client.Design(ctx, "https://example.com", DesignOptions{Width: 1440, Height: 900, Export: "dtcg", Breakpoints: true})
	_, _ = client.LinkedIn(ctx, "rust", LinkedInOptions{Limit: 5, CDPURL: "http://127.0.0.1:9222"})
	_, _ = client.TikTok(ctx, "cooking", TikTokOptions{Limit: 5, CookieFile: "cookies.txt"})
	_, _ = client.MCPSearch(ctx, "search", MCPSearchOptions{Kind: "mcp", Limit: 5})
	_, _ = client.Markets(ctx, "AAPL", MarketsOptions{})
	_, _ = client.Hook(ctx, "session-start", HookOptions{IDE: "codex"})
	_, _ = client.AuthStatus(ctx, "x")
	_, _ = client.AuthSet(ctx, "x", AuthSetOptions{AcceptTOS: true, AllowPlaintextAuthFile: true, FromEnv: "BS_X_TOKEN"})
	_, _ = client.AuthRemove(ctx, "x")
	_, _ = client.AuthVerify(ctx, "x")
	_, _ = client.AnalyticsRecord(ctx, "search", AnalyticsRecordOptions{Domain: "web", Detail: "rust", Spool: "events.ndjson"})
	_, _ = client.AnalyticsQuery(ctx, AnalyticsQueryOptions{Event: "search", Domain: "web", Since: 100, Limit: 25, Spool: "events.ndjson"})
	_, _ = client.AnalyticsSummary(ctx, AnalyticsSummaryOptions{Since: 100, Spool: "events.ndjson"})
	_, _ = client.AnalyticsPrune(ctx, AnalyticsPruneOptions{OlderThanSecs: 3600, Spool: "events.ndjson"})

	expected := [][]string{
		{"doomscroll", "tech", "--limit", "5", "--json"},
		{"extract", "get", "https://example.com", "-"},
		{"news", "--country", "US", "--topic", "technology", "--limit", "5", "--json"},
		{"news", "ai", "--topic", "science", "--json"},
		{"search-batch", "rust", "go", "--limit", "4", "--json"},
		{"crawl", "https://example.com", "--depth", "2", "--max-pages", "50", "--concurrency", "4", "--robots", "--allowed-domain", "example.com", "--json"},
		{"map", "https://example.com", "--max-urls", "100", "--no-links", "--json"},
		{"batch", "@steps.json", "--compact", "--no-fallbacks", "--json"},
		{"dataset", "climate", "--source", "zenodo,openml", "--limit", "3", "--preview", "--json"},
		{"vuln", "openssl", "--format", "sarif", "--limit", "5", "--json"},
		{"site-check", "https://example.com", "--checks", "headers,tls", "--json"},
		{"ui", "button", "--framework", "react", "--theme", "neutral", "--cro", "--limit", "5", "--json"},
		{"fonts", "inter", "--category", "sans-serif", "--scale", "--limit", "5", "--json"},
		{"apis", "weather", "--no-auth", "--https", "--check", "--limit", "5", "--json"},
		{"free", "hosting", "--category", "dev", "--stack", "--limit", "5", "--json"},
		{"skill-search", "owner/repo", "--kind", "skill", "--limit", "5", "--json"},
		{"design", "https://example.com", "--width", "1440", "--height", "900", "--export", "dtcg", "--breakpoints", "--json"},
		{"linkedin", "rust", "--limit", "5", "--cdp-url", "http://127.0.0.1:9222", "--json"},
		{"tiktok", "cooking", "--limit", "5", "--cookie-file", "cookies.txt", "--json"},
		{"mcp-search", "search", "--kind", "mcp", "--limit", "5", "--json"},
		{"markets", "AAPL", "--json"},
		{"hook", "session-start", "--ide", "codex"},
		{"auth", "status", "x", "--json"},
		{"auth", "set", "x", "--accept-tos", "--allow-plaintext-auth-file", "--from-env", "BS_X_TOKEN", "--json"},
		{"auth", "remove", "x", "--json"},
		{"auth", "verify", "x", "--json"},
		{"analytics", "record", "search", "--domain", "web", "--detail", "rust", "--spool", "events.ndjson", "--json"},
		{"analytics", "query", "--event", "search", "--domain", "web", "--since", "100", "--limit", "25", "--spool", "events.ndjson", "--json"},
		{"analytics", "summary", "--since", "100", "--spool", "events.ndjson", "--json"},
		{"analytics", "prune", "--older-than-secs", "3600", "--spool", "events.ndjson", "--json"},
	}
	if !reflect.DeepEqual(calls, expected) {
		t.Fatalf("v0.5.0 args mismatch:\ngot:  %#v\nwant: %#v", calls, expected)
	}
}

func TestContextTimeoutAndCancelErrors(t *testing.T) {
	deadlineClient := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, _ string, _ []string, _ string, _ []string) (RunResult, error) {
			return RunResult{}, context.DeadlineExceeded
		}),
	)
	_, err := deadlineClient.Search(context.Background(), "slow", SearchOptions{})
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("expected errors.Is(err, context.DeadlineExceeded), got %v", err)
	}
	var bErr *BeastSearchError
	if !errors.As(err, &bErr) || bErr.Envelope.Code != "TIMEOUT" {
		t.Fatalf("expected TIMEOUT BeastSearchError, got %+v", err)
	}

	cancelClient := New(
		WithBinary("/mock/bs"),
		WithRunner(func(ctx context.Context, _ string, _ []string, _ string, _ []string) (RunResult, error) {
			return RunResult{}, context.Canceled
		}),
	)
	_, err = cancelClient.Search(context.Background(), "canceled", SearchOptions{})
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("expected errors.Is(err, context.Canceled), got %v", err)
	}
	if !errors.As(err, &bErr) || bErr.Envelope.Code != "CANCELED" {
		t.Fatalf("expected CANCELED BeastSearchError, got %+v", err)
	}

	// Verify defaultExecRunner surfaces context.DeadlineExceeded on real subprocess kill.
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer cancel()
	_, err = defaultExecRunner(ctx, "powershell", []string{"-NoProfile", "-Command", "Start-Sleep -Seconds 5"}, "", nil)
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("expected defaultExecRunner to return context.DeadlineExceeded on timeout kill, got %v", err)
	}
}

func TestDefaultTimeoutAndMaxOutputBuffer(t *testing.T) {
	if defaultTimeout != 30*time.Second {
		t.Fatalf("expected defaultTimeout=30s, got %v", defaultTimeout)
	}
	if defaultMaxOutputBytes != 16*1024*1024 {
		t.Fatalf("expected defaultMaxOutputBytes=16MiB, got %d", defaultMaxOutputBytes)
	}
	lb := &limitedBuffer{maxBytes: 8}
	n, err := lb.Write([]byte("12345"))
	if err != nil || n != 5 || lb.overflow {
		t.Fatalf("expected small write to succeed, got n=%d err=%v overflow=%v", n, err, lb.overflow)
	}
	_, err = lb.Write([]byte("67890"))
	if err == nil || !lb.overflow {
		t.Fatalf("expected overflow error when exceeding maxBytes, got err=%v overflow=%v", err, lb.overflow)
	}
	if lb.String() != "12345678" {
		t.Fatalf("expected capped buffer content '12345678', got %q", lb.String())
	}
}
